//! `analyze --song` (`docs/specs/song-measure.md`): the shape of a song, for the Trend Suite stages 0, 2 and 4.
//! Stage 0 measures tempo, intro, first vocal, chorus position and count, build and lift, off-beat share. Stage 2 is a
//! gate over those numbers (hook early, chorus 3 or more times, one lift). Stage 4 picks a 15 s loop on a chorus.
//! All local: FFmpeg decodes, the beat grid comes from `beats`, the rest is here. No model, so no model licence.
//! Off by default: nothing calls this unless `--song` is given, and no stage changes a take by itself.
use crate::beats::{self, Beats, HOP_S, RATE, STEADY};
use serde::Serialize;

/// Samples of one spectrum frame at `RATE` (186 ms): long enough for the pitch class of a low oud note (80 Hz).
const N: usize = 2048;
/// A chorus is found as a block of this many beats (4 bars of 4) that comes back.
pub const BLOCK: usize = 16;
/// Two blocks are "the same part" when their mean beat similarity (centred chroma) is in the top quarter of the
/// song's best matches, and at least this. Measured 21 Nov 2026: synthetic repeats 0.97, other parts 0.45 to 0.53;
/// on 4 recorded Emirati songs the best match of a block has a median of 0.42 to 0.54 and a top of 0.60 to 0.83,
/// so one fixed threshold does not fit both. ponytail: a quantile; calibrate on the 30 hand-labelled Gulf songs.
pub const SAME_FLOOR: f64 = 0.45;
pub const SAME_QUANTILE: f64 = 0.75;
/// A song made of exact copies (a loop-built take) has its quarter near 1.0: a repeat that is played louder must still count.
pub const SAME_CEIL: f64 = 0.9;
/// The loop for short video (Reels, TikTok, Shorts).
pub const LOOP_S: f64 = 15.0;

/// Stage 2 targets (`docs/plan/TREND-SUITE.md`). Each is a rule of the gate.
pub const MAX_INTRO_S: f64 = 10.0;
pub const MAX_FIRST_CHORUS_S: f64 = 30.0;
pub const MIN_CHORUSES: usize = 3;
/// A pre-chorus build: the 4 beats before a chorus are this much louder than the 4 before them.
pub const MIN_BUILD_DB: f64 = 0.5;
/// The lift before the last chorus: it is this much louder than the earlier ones, or a break comes before it.
pub const MIN_LIFT_DB: f64 = 1.0;
/// A break: the quietest of the 4 beats before the last chorus is this far under the song's median beat.
pub const BREAK_DB: f64 = 6.0;
/// Medium syncopation band. Not a rule yet: no Gulf listener data calibrates it, so it is reported only.
pub const OFFBEAT_BAND: (f64, f64) = (0.25, 0.45);

#[derive(Debug, Clone, Serialize)]
pub struct Measure {
    pub bpm: f64,
    pub beat_confidence: f64,
    pub duration_s: f64,
    /// Seconds before the song starts for real: the first vocal when a vocal stem is given, else the first beat
    /// within 3 dB of the median beat.
    pub intro_s: f64,
    pub intro_from: &'static str,
    /// Seconds to the first sung sound, from the vocal stem. None with no stem.
    pub first_vocal_s: Option<f64>,
    /// Start of each chorus, in seconds, to about one bar. Empty: no block comes back.
    pub chorus_starts: Vec<f64>,
    pub chorus_count: usize,
    pub first_chorus_s: Option<f64>,
    /// Per chorus after the first 8 beats: dB rise over the 8 beats before it.
    pub build_db: Vec<f64>,
    /// Last chorus against the mean of the earlier ones, dB.
    pub lift_db: Option<f64>,
    pub break_before_last: bool,
    /// Rise on the half beats over all rise on the grid: 0 is all on the beat.
    pub offbeat_share: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Rule {
    pub rule: &'static str,
    pub pass: bool,
    pub value: serde_json::Value,
    pub target: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Loop {
    pub start_s: f64,
    pub end_s: f64,
    pub beats: usize,
    /// Similarity of the beat after the loop with its first beat: how clean the wrap is (1 is the same).
    pub seam: f64,
    pub loudness_db: f64,
}

/// In-place radix-2 FFT of (re, im); `re.len()` is a power of two.
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin());
                let (a, b) = (s + k, s + k + len / 2);
                let (xr, xi) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - xr;
                im[b] = im[a] - xi;
                re[a] += xr;
                im[a] += xi;
            }
        }
        len <<= 1;
    }
}

/// The 12 pitch-class weights of the frame centred at sample `c` (Hann window, 80 Hz to 2 kHz).
fn chroma_at(pcm: &[f32], c: usize) -> [f64; 12] {
    let mut re = vec![0.0; N];
    let mut im = vec![0.0; N];
    let start = c.saturating_sub(N / 2);
    for (i, x) in re.iter_mut().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / N as f64).cos();
        *x = pcm.get(start + i).copied().unwrap_or(0.0) as f64 * w;
    }
    fft(&mut re, &mut im);
    let mut ch = [0.0; 12];
    for k in 1..N / 2 {
        let f = k as f64 * RATE as f64 / N as f64;
        if !(80.0..=2000.0).contains(&f) {
            continue;
        }
        let pc = ((12.0 * (f / 440.0).log2()).round() as i64 + 9).rem_euclid(12) as usize;
        ch[pc] += (re[k] * re[k] + im[k] * im[k]).sqrt();
    }
    ch
}

fn db(x: f64) -> f64 {
    10.0 * (x + 1e-12).log10()
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s.get(s.len() / 2).copied().unwrap_or(0.0)
}

fn cos(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let d: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let n = (a.iter().map(|x| x * x).sum::<f64>() * b.iter().map(|x| x * x).sum::<f64>()).sqrt();
    if n < 1e-12 {
        0.0
    } else {
        d / n
    }
}

/// Per beat: loudness (dB of the mean power) and centred chroma (each bin minus its song mean), so a drone that
/// sounds through the whole song does not make every part look the same.
fn per_beat(pcm: &[f32], times: &[f64]) -> (Vec<f64>, Vec<[f64; 12]>) {
    let at = |t: f64| ((t * RATE as f64) as usize).min(pcm.len());
    let mut loud = vec![];
    let mut ch = vec![];
    for w in times.windows(2) {
        let (a, b) = (at(w[0]), at(w[1]));
        let seg = &pcm[a..b.max(a)];
        loud.push(db(
            seg.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / seg.len().max(1) as f64
        ));
        let q = (b - a) / 4;
        let (x, y) = (chroma_at(pcm, a + q), chroma_at(pcm, b - q));
        let mut c = [0.0; 12];
        for i in 0..12 {
            c[i] = x[i] + y[i];
        }
        let n = c.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        ch.push(c.map(|v| v / n));
    }
    let mut m = [0.0; 12];
    for c in &ch {
        for i in 0..12 {
            m[i] += c[i] / ch.len() as f64;
        }
    }
    for c in ch.iter_mut() {
        for i in 0..12 {
            c[i] -= m[i];
        }
    }
    (loud, ch)
}

fn block_sim(ch: &[[f64; 12]], i: usize, j: usize) -> f64 {
    (0..BLOCK).map(|k| cos(&ch[i + k], &ch[j + k])).sum::<f64>() / BLOCK as f64
}

/// 1 minus the similarity of the mean chroma of the 8 beats before `i` and the 8 from `i`: high at a section change.
fn novelty(ch: &[[f64; 12]], i: usize) -> f64 {
    let avg = |a: usize, b: usize| {
        let mut m = [0.0; 12];
        for c in &ch[a..b] {
            for k in 0..12 {
                m[k] += c[k];
            }
        }
        m
    };
    if i < 8 || i + 8 > ch.len() {
        return 1.0;
    }
    1.0 - cos(&avg(i - 8, i), &avg(i, i + 8))
}

/// The chorus: the block that comes back most often, louder blocks first on a tie. Returns its start beats, sorted.
/// ponytail: O(beats² × BLOCK), about 1.5 M small dot products for a 4 min song; fine on a CPU.
pub fn chorus_beats(loud: &[f64], ch: &[[f64; 12]]) -> Vec<usize> {
    let n = ch.len();
    if n < 2 * BLOCK {
        return vec![];
    }
    let (mu, sd) = {
        let m = mean(loud);
        (
            m,
            (loud.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n as f64)
                .sqrt()
                .max(0.5),
        )
    };
    let m = n - BLOCK + 1;
    // ponytail: the full matrix, each pair twice; half of it if long songs get slow.
    let sim: Vec<Vec<f64>> = (0..m)
        .map(|i| {
            (0..m)
                .map(|j| if i == j { 1.0 } else { block_sim(ch, i, j) })
                .collect()
        })
        .collect();
    let mut top: Vec<f64> = (0..m)
        .map(|i| {
            (0..m)
                .filter(|j| j.abs_diff(i) >= BLOCK)
                .map(|j| sim[i][j])
                .fold(-1.0, f64::max)
        })
        .collect();
    top.sort_by(f64::total_cmp);
    let same = top[((m - 1) as f64 * SAME_QUANTILE) as usize].clamp(SAME_FLOOR, SAME_CEIL);
    let mut best: (f64, Vec<usize>) = (0.0, vec![]);
    for i in 0..m {
        let mut cand: Vec<(f64, usize)> = (0..m).map(|j| (sim[i][j], j)).collect();
        cand.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut occ: Vec<usize> = vec![];
        for (s, j) in cand {
            if s < same {
                break;
            }
            if occ.iter().all(|o| o.abs_diff(j) >= BLOCK) {
                occ.push(j);
            }
        }
        if occ.len() < 2 {
            continue;
        }
        let z = (mean(&loud[i..i + BLOCK]) - mu) / sd;
        // A chorus is not a quiet part: a soft intro that loops is not a chorus.
        // ponytail: loudness only; a song whose chorus is softer than its verse needs the vocal stem to decide.
        if z < 0.0 {
            continue;
        }
        let score = occ.len() as f64 + z;
        if score > best.0 {
            occ.sort();
            best = (score, occ);
        }
    }
    // A block shifted by a beat or two repeats as well: move each start to the sharpest change of sound near it.
    let mut occ = best.1;
    for o in occ.iter_mut() {
        let (a, b) = (o.saturating_sub(4), (*o + 4).min(n - BLOCK));
        *o = (a..=b)
            .max_by(|x, y| novelty(ch, *x).total_cmp(&novelty(ch, *y)))
            .unwrap_or(*o);
    }
    occ
}

/// Seconds to the first sung sound in a vocal stem: the first 0.5 s that stays within 20 dB of the stem's loud
/// parts (90th percentile of 100 ms windows) and over -50 dBFS. None: no voice.
pub fn first_vocal(stem: &[f32]) -> Option<f64> {
    let w = RATE as usize / 10;
    let l: Vec<f64> = stem
        .chunks(w)
        .map(|c| db(c.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / c.len() as f64))
        .collect();
    let mut s = l.clone();
    s.sort_by(f64::total_cmp);
    let p90 = *s.get(s.len() * 9 / 10)?;
    let th = (p90 - 20.0).max(-50.0);
    (0..l.len().saturating_sub(4))
        .find(|&i| l[i..i + 5].iter().all(|v| *v >= th))
        .map(|i| i as f64 * 0.1)
}

fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Stage 0 on a mono mix at `RATE` (and its vocal stem, when there is one). Err: no steady beat to measure on.
pub fn measure(mix: &[f32], vocals: Option<&[f32]>) -> Result<Measure, String> {
    let Beats {
        bpm,
        confidence,
        times,
    } = beats::of(mix).ok_or("under 4 s of sound, or silence")?;
    if confidence < STEADY {
        return Err(format!(
            "no steady beat (confidence {confidence}): a free-tempo song has no grid to measure on"
        ));
    }
    let (loud, ch) = per_beat(mix, &times);
    let med = median(&loud);
    let occ = chorus_beats(&loud, &ch);
    let starts: Vec<f64> = occ.iter().map(|b| times[*b]).collect();
    let build_db = occ
        .iter()
        .filter(|c| **c >= 8)
        .map(|c| r2(mean(&loud[c - 4..*c]) - mean(&loud[c - 8..c - 4])))
        .collect();
    let block_loud = |c: usize| mean(&loud[c..(c + BLOCK).min(loud.len())]);
    let (lift_db, brk) = match occ.split_last() {
        Some((last, rest)) if !rest.is_empty() => (
            Some(r2(block_loud(*last)
                - mean(
                    &rest.iter().map(|c| block_loud(*c)).collect::<Vec<_>>(),
                ))),
            *last >= 4
                && loud[last - 4..*last]
                    .iter()
                    .cloned()
                    .fold(f64::MAX, f64::min)
                    < med - BREAK_DB,
        ),
        _ => (None, false),
    };
    // Off-beat share: the onset rise found on the half beats against all of it on the 8th-note grid.
    let r = beats::rise(mix);
    let peak = |t: f64| {
        let c = (t / HOP_S) as usize;
        r[c.saturating_sub(3).min(r.len())..(c + 4).min(r.len())]
            .iter()
            .cloned()
            .fold(0.0, f64::max)
    };
    let half = 30.0 / bpm;
    let (on, off): (f64, f64) = times
        .iter()
        .map(|t| (peak(*t), peak(t + half)))
        .fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    let first_vocal_s = vocals.and_then(first_vocal).map(r2);
    let (intro_s, intro_from) = match first_vocal_s {
        Some(v) => (v, "vocals"),
        None => (
            loud.iter()
                .position(|l| *l >= med - 3.0)
                .map(|b| r2(times[b]))
                .unwrap_or(0.0),
            "loudness",
        ),
    };
    Ok(Measure {
        bpm,
        beat_confidence: confidence,
        duration_s: r2(mix.len() as f64 / RATE as f64),
        intro_s,
        intro_from,
        first_vocal_s,
        chorus_count: starts.len(),
        first_chorus_s: starts.first().map(|t| r2(*t)),
        chorus_starts: starts.iter().map(|t| r2(*t)).collect(),
        build_db,
        lift_db,
        break_before_last: brk,
        offbeat_share: r2(if on + off > 0.0 {
            off / (on + off)
        } else {
            0.0
        }),
    })
}

/// Stage 2: the hook rules over a measure. All must pass for `pass`; syncopation is reported, not a rule yet.
pub fn hook_gate(m: &Measure) -> (bool, Vec<Rule>) {
    use serde_json::json;
    let rules = vec![
        Rule {
            rule: "intro_short",
            pass: m.intro_s <= MAX_INTRO_S,
            value: json!(m.intro_s),
            target: "intro at most 10 s",
        },
        Rule {
            rule: "hook_early",
            pass: m.first_chorus_s.is_some_and(|t| t <= MAX_FIRST_CHORUS_S),
            value: json!(m.first_chorus_s),
            target: "first chorus in the first 30 s (15 to 30 s is best)",
        },
        Rule {
            rule: "chorus_repeats",
            pass: m.chorus_count >= MIN_CHORUSES,
            value: json!(m.chorus_count),
            target: "chorus 3 or more times",
        },
        Rule {
            rule: "pre_chorus_build",
            pass: m.build_db.iter().any(|b| *b >= MIN_BUILD_DB),
            value: json!(m.build_db),
            target: "at least one chorus has a build of 0.5 dB or more in the 8 beats before it",
        },
    ];
    let pass = rules.iter().all(|r| r.pass);
    // Reported, not a rule yet: on 5 recorded songs the last chorus was 0.01 to 0.18 dB over the others (a master
    // flattens it), so loudness does not show the lift. ponytail: measure takes before the master; a rule then.
    let mut rules = rules;
    rules.push(Rule {
        rule: "lift_before_last",
        pass: m.break_before_last || m.lift_db.is_some_and(|l| l >= MIN_LIFT_DB),
        value: json!({"lift_db": m.lift_db, "break": m.break_before_last, "report_only": true}),
        target:
            "last chorus 1 dB louder than the others, or a break before it (reported, not a rule)",
    });
    (pass, rules)
}

/// Stage 4: the best loop of about 15 s, on whole beats, that starts on a chorus. Score: loudness plus 3 dB for each
/// 0.1 of seam similarity. None: no chorus, or no chorus with 15 s after it.
pub fn pick_loop(mix: &[f32], m: &Measure) -> Option<Loop> {
    let b = beats::of(mix)?;
    let (loud, ch) = per_beat(mix, &b.times);
    let len = (LOOP_S * m.bpm / 60.0).round().max(1.0) as usize;
    m.chorus_starts
        .iter()
        .filter_map(|t| b.times.iter().position(|x| (x - t).abs() < 0.02))
        .filter(|c| c + len <= ch.len())
        .map(|c| {
            let seam = cos(&ch[(c + len).min(ch.len() - 1)], &ch[c]);
            let l = mean(&loud[c..c + len]);
            (
                l + 30.0 * seam,
                Loop {
                    start_s: r2(b.times[c]),
                    end_s: r2(b.times[c + len]),
                    beats: len,
                    seam: r2(seam),
                    loudness_db: r2(l),
                },
            )
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
}

/// What `analyze --song` was asked for.
pub struct Ask {
    pub vocals: Option<std::path::PathBuf>,
    pub loop_out: Option<std::path::PathBuf>,
    /// Stage 3: the JSON a style scorer printed for this take (`emirati`, `copy`, `copy_limit`, `singer`, `singer_limit`).
    pub score: Option<std::path::PathBuf>,
}

/// Pitched share of the vocal stem under which a take does not sing (pyin, 70 to 1000 Hz), when the scorer gives none.
pub const MIN_VOICED: f64 = 0.25;

/// Stage 3 over a scorer's JSON: a take that is near one training song (`copy`) or one known singer (`singer`) fails;
/// the style number only ranks takes. Its threshold is not validated, so it is never a pass or fail here.
/// The limits come from the JSON: the scorer computes them from its own references.
pub fn style_gate(v: &serde_json::Value) -> Result<(bool, Vec<Rule>, f64), String> {
    use serde_json::json;
    let num = |k: &str| {
        v[k].as_f64()
            .ok_or(format!("the score file has no number `{k}`"))
    };
    let (copy, copy_limit, singer, singer_limit) = (
        num("copy")?,
        num("copy_limit")?,
        num("singer")?,
        num("singer_limit")?,
    );
    let style = num("emirati")?;
    let mut rules = vec![
        Rule {
            rule: "not_a_copy",
            pass: copy < copy_limit,
            value: json!(copy),
            target: "nearest training song under the copy limit",
        },
        Rule {
            rule: "not_a_known_singer",
            pass: singer < singer_limit,
            value: json!(singer),
            target: "nearest known singer under the singer limit",
        },
    ];
    // A take that barely sings scores high on style (21 Nov 2026: top V4g takes voiced 0.05 to 0.17, base 0.36), so
    // a scorer that gives `voiced` (pitched share of the vocal stem) also gates it. Its limit comes from the file
    // when it gives one.
    if let Some(voiced) = v["voiced"].as_f64() {
        let lim = v["voiced_min"].as_f64().unwrap_or(MIN_VOICED);
        rules.push(Rule {
            rule: "sung_voice",
            pass: voiced >= lim,
            value: json!(voiced),
            target: "pitched voice share of the vocal stem at the voiced limit or more",
        });
    }
    Ok((rules.iter().all(|r| r.pass), rules, style))
}

type Fail = (crate::exit::Exit, String, &'static str);

/// The `song` part of `analyze`, a warn finding per failed hook rule, and the loop file when one was written.
pub fn report(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    input: &std::path::Path,
    ask: &Ask,
) -> Result<
    (
        serde_json::Value,
        Vec<serde_json::Value>,
        Option<std::path::PathBuf>,
    ),
    Fail,
> {
    use crate::exit::Exit;
    use serde_json::json;
    if let Some(p) = ask.loop_out.as_ref().filter(|p| p.exists()) {
        return Err((
            Exit::Usage,
            format!("{} exists", p.display()),
            "Give a new file name: --loop does not write over a file.",
        ));
    }
    // 10 minutes at most, like --beats.
    let read = |p: &std::path::Path| {
        beats::read(ff, p, 600.0).map_err(|e| {
            (
                Exit::Error,
                format!("cannot read {}: {e}", p.display()),
                "Give a file FFmpeg can read.",
            )
        })
    };
    let mix = read(input)?;
    let vocals = match &ask.vocals {
        Some(v) if !v.is_file() => {
            return Err((
                Exit::Usage,
                format!("{} does not exist", v.display()),
                "Give the vocal stem of this take.",
            ))
        }
        Some(v) => Some(read(v)?),
        None => None,
    };
    let m = measure(&mix, vocals.as_deref())
        .map_err(|e| (Exit::Usage, e, "Give a song with a steady beat."))?;
    let (pass, rules) = hook_gate(&m);
    let findings = rules
        .iter()
        .filter(|r| !r.pass && r.rule != "lift_before_last")
        .map(|r| json!({"gate": format!("song_{}", r.rule), "status": "warn", "detail": format!("{}: {}", r.target, r.value),
            "fix": "Change the song plan (sections, intro, last chorus) and make the take again."}))
        .collect();
    let mut findings: Vec<serde_json::Value> = findings;
    let style = match &ask.score {
        None => None,
        Some(p) => {
            let v = std::fs::read_to_string(p)
                .ok()
                .and_then(|t| {
                    serde_json::from_str::<serde_json::Value>(t.lines().last().unwrap_or("")).ok()
                })
                .ok_or((
                    Exit::Usage,
                    format!("{} is not the JSON line of a style scorer", p.display()),
                    "Give the file the scorer printed for this take.",
                ))?;
            let (ok, rules, score) = style_gate(&v).map_err(|e| {
                (
                    Exit::Usage,
                    e,
                    "Give the file the scorer printed for this take.",
                )
            })?;
            for r in rules.iter().filter(|r| !r.pass) {
                findings.push(json!({"gate": format!("song_{}", r.rule), "status": "fail", "detail": format!("{}: {}", r.target, r.value),
                    "fix": "Do not use this take: make another one with a new seed or guide."}));
            }
            Some(
                json!({"pass": ok, "rules": rules, "score": score, "note": "The score ranks takes; it is not a pass or fail."}),
            )
        }
    };
    let lp = pick_loop(&mix, &m);
    let mut file = None;
    if let (Some(l), Some(out)) = (&lp, &ask.loop_out) {
        let len = l.end_s - l.start_s;
        let mut args = vec![
            "-ss".to_string(),
            format!("{:.3}", l.start_s),
            "-t".into(),
            format!("{len:.3}"),
        ];
        args.extend(
            crate::media_gate::input(input)
                .map_err(|e| (Exit::Usage, e, "Give a plain media file."))?,
        );
        // 20 ms fades at the seam: a loop that wraps with no click.
        args.extend([
            "-vn".into(),
            "-af".into(),
            format!("afade=t=in:d=0.02,afade=t=out:st={:.3}:d=0.02", len - 0.02),
            out.display().to_string(),
        ]);
        ff.run(std::path::Path::new("."), &args, None)
            .map_err(|e| (Exit::Error, e, "Check FFmpeg and the --loop path."))?;
        file = Some(out.clone());
    }
    let note = "Stage 0 measure, not checked against hand labels yet: chorus starts are known to about one bar. A gate, never a hit score.";
    Ok((
        json!({"measure": m, "hook": {"pass": pass, "rules": rules}, "style": style, "loop": lp, "note": note}),
        findings,
        file,
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// A synthetic song at 120 BPM: a part is 16 beats, each beat a kick and a chord of its part, at its level.
    /// Verse chords (A minor, D minor), chorus chords (F, C, G), bridge (E), with a vocal-like tone from `voice_at`.
    /// The last bar of each verse is 2 dB up (a pre-chorus build).
    pub(crate) fn song(parts: &[(&str, f64)], voice_at: f64) -> (Vec<f32>, Vec<f32>) {
        let beat = 0.5;
        let chords: &[(&str, &[&[f64]])] = &[
            ("intro", &[&[220.0]]),
            ("verse", &[&[220.0, 261.6, 329.6], &[293.7, 349.2, 440.0]]),
            (
                "chorus",
                &[
                    &[349.2, 440.0, 523.3],
                    &[261.6, 329.6, 392.0],
                    &[392.0, 493.9, 587.3],
                    &[261.6, 329.6, 392.0],
                ],
            ),
            ("bridge", &[&[329.6, 415.3, 493.9]]),
        ];
        let sr = RATE as f64;
        let mut mix = vec![];
        let mut vox = vec![];
        let mut t0 = 0.0;
        for (name, gain_db) in parts {
            let set = chords.iter().find(|c| c.0 == *name).unwrap().1;
            for k in 0..16 {
                // A pre-chorus build: the last bar of a verse is 2 dB up.
                let g = 10f64.powf(
                    (gain_db
                        + if *name == "verse" && k >= 12 {
                            2.0
                        } else {
                            0.0
                        })
                        / 20.0,
                );
                let notes = set[(k / 4) % set.len()];
                for i in 0..(beat * sr) as usize {
                    let t = i as f64 / sr;
                    let at = t0 + k as f64 * beat + t;
                    let kick = if t < 0.05 {
                        (2.0 * PI * 60.0 * t).sin() * (1.0 - t / 0.05)
                    } else {
                        0.0
                    };
                    let tone: f64 =
                        notes.iter().map(|f| (2.0 * PI * f * at).sin()).sum::<f64>() / 3.0;
                    let v = if at >= voice_at && *name != "intro" {
                        0.2 * (2.0 * PI * 330.0 * at).sin()
                    } else {
                        0.0
                    };
                    mix.push((g * (0.6 * kick + 0.3 * tone) + v) as f32);
                    vox.push(v as f32);
                }
            }
            t0 += 16.0 * beat;
        }
        (mix, vox)
    }

    #[test]
    fn the_style_gate_fails_a_copy_or_a_known_singer_and_only_ranks_the_score() {
        let v = |copy: f64, singer: f64| serde_json::json!({"emirati": -0.1, "copy": copy, "copy_limit": 0.848, "singer": singer, "singer_limit": 0.9, "ok": true});
        let (ok, _, score) = style_gate(&v(0.70, 0.80)).unwrap();
        assert!(ok && score == -0.1, "a low style score does not fail");
        assert!(!style_gate(&v(0.85, 0.80)).unwrap().0);
        // The singer limit is read from the file, not fixed: 0.89 passes under 0.9.
        assert!(style_gate(&v(0.70, 0.89)).unwrap().0);
        assert!(!style_gate(&v(0.70, 0.95)).unwrap().0);
        assert!(style_gate(&serde_json::json!({"emirati": 0.1})).is_err());
        // A take that barely sings fails when the scorer gives `voiced`; with no `voiced` the rule is not there.
        let mut quiet = v(0.70, 0.80);
        quiet["voiced"] = serde_json::json!(0.06);
        let (ok, rules, _) = style_gate(&quiet).unwrap();
        assert!(!ok && rules.iter().any(|r| r.rule == "sung_voice" && !r.pass));
        quiet["voiced_min"] = serde_json::json!(0.05);
        assert!(style_gate(&quiet).unwrap().0);
        assert!(!style_gate(&v(0.70, 0.80))
            .unwrap()
            .1
            .iter()
            .any(|r| r.rule == "sung_voice"));
        // No vocal stem: the scorer gives `voiced: null`, and the rule is not there.
        let mut none = v(0.70, 0.80);
        none["voiced"] = serde_json::Value::Null;
        assert!(style_gate(&none).unwrap().0);
    }

    #[test]
    fn fft_finds_a_tone() {
        let f = 440.0;
        let pcm: Vec<f32> = (0..N * 2)
            .map(|i| (2.0 * PI * f * i as f64 / RATE as f64).sin() as f32)
            .collect();
        let c = chroma_at(&pcm, N);
        let top = c
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert_eq!(top, 9, "A is pitch class 9: {c:?}");
    }

    #[test]
    fn a_pop_shape_passes_the_hook_gate_and_loops_on_a_chorus() {
        // intro 8 s, verse, chorus, verse, chorus, bridge (quiet break), chorus louder: 3 choruses, first at 24 s.
        let parts = [
            ("intro", -6.0),
            ("verse", -3.0),
            ("chorus", 0.0),
            ("verse", -3.0),
            ("chorus", 0.0),
            ("bridge", -12.0),
            ("chorus", 2.0),
        ];
        let (mix, vox) = song(&parts, 8.0);
        let m = measure(&mix, Some(&vox)).unwrap();
        assert!((m.bpm - 120.0).abs() < 2.0, "{m:?}");
        assert_eq!(m.chorus_count, 3, "{m:?}");
        for (got, want) in m.chorus_starts.iter().zip([16.0, 32.0, 48.0]) {
            // Known to one bar (4 beats, 2 s here): a chord change inside the chorus looks like a boundary too.
            assert!(
                (got - want).abs() <= 2.1,
                "chorus at {got}, want {want}: {m:?}"
            );
        }
        assert!(
            m.first_vocal_s.is_some_and(|v| (v - 8.0).abs() < 0.3),
            "{m:?}"
        );
        assert_eq!(m.intro_from, "vocals");
        let (pass, rules) = hook_gate(&m);
        assert!(pass, "{rules:#?}");
        let l = pick_loop(&mix, &m).unwrap();
        assert_eq!(l.beats, 30);
        assert!(m.chorus_starts.contains(&l.start_s));
        assert!((l.end_s - l.start_s - 15.0).abs() < 0.2, "{l:?}");
    }

    #[test]
    fn a_long_intro_and_two_choruses_fail_the_gate() {
        let parts = [
            ("intro", -6.0),
            ("intro", -6.0),
            ("intro", -6.0),
            ("verse", -3.0),
            ("chorus", 0.0),
            ("verse", -3.0),
            ("chorus", 0.0),
        ];
        let (mix, vox) = song(&parts, 24.0);
        let m = measure(&mix, Some(&vox)).unwrap();
        let (pass, rules) = hook_gate(&m);
        assert!(!pass);
        let failed: Vec<_> = rules.iter().filter(|r| !r.pass).map(|r| r.rule).collect();
        assert!(
            failed.contains(&"intro_short") && failed.contains(&"hook_early"),
            "{failed:?} {m:?}"
        );
    }

    #[test]
    fn no_voice_no_first_vocal_and_silence_no_measure() {
        assert_eq!(first_vocal(&vec![0.0; RATE as usize * 5]), None);
        assert!(measure(&vec![0.0; RATE as usize * 10], None).is_err());
    }
}
