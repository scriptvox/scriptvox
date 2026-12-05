//! `scriptvox rank`: the rows of one kind in order, from this user's own results only (docs/specs/rank.md). Head to head
//! picks (`rank duel`, `rank pick`) in `<data>/rank.json`, the clip checks and price of `row_score`, and the time each duel
//! side took. No number comes from outside this machine. The licence of a row is never part of the order.

use crate::envelope::Envelope;
use crate::exit::Exit;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The kind of a voice row (`engine:id`). Other kinds are the generator kinds (`video`, `image`, `music` ...).
pub const VOICE: &str = "voice";

/// One side of a duel: the row, its file, and what was measured when it was made.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Side {
    pub row: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// False when the row failed to make its file: a failure of the row.
    #[serde(default = "yes")]
    pub made: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Seconds of output, and the wall seconds it took (None: from the cache, or made outside `rank duel`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_s: Option<f64>,
    /// Integrated loudness (LUFS) of the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lufs: Option<f64>,
}

fn yes() -> bool {
    true
}

/// One head to head: two rows, one prompt, and the pick once someone made it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Match {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub prompt: String,
    pub a: Side,
    pub b: Side,
    /// `a`, `b` or `tie`; None until picked.
    #[serde(default)]
    pub winner: Option<String>,
    /// person, agent or judge.
    #[serde(default)]
    pub by: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
    pub at: String,
}

fn file() -> PathBuf {
    crate::provision::data_dir().join("rank.json")
}

pub fn load() -> Vec<Match> {
    std::fs::read(file())
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| serde_json::from_value(v["matches"].clone()).ok())
        .unwrap_or_default()
}

fn save(all: &[Match]) -> Result<(), String> {
    // ponytail: read, change, write with no lock, as clip-checks.json; two picks at the same moment can lose one.
    let path = file();
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&json!({"matches": all})).unwrap_or_default(),
    )
    .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// `video` for `video.gen`; `voice` stays.
pub fn kind_of(k: &str) -> Option<String> {
    if k == VOICE {
        return Some(VOICE.into());
    }
    crate::generators::KINDS
        .iter()
        .find(|x| x.starts_with(k))
        .map(|x| x.split('.').next().unwrap_or(x).to_string())
}

/// The kind of a row name, when the row exists: `engine:id` is a voice, else a generator row.
pub fn row_kind(row: &str) -> Option<String> {
    if let Some((engine, id)) = row.split_once(':') {
        return crate::voices::all()
            .iter()
            .any(|v| v.engine == engine && v.id == id && v.engine != "none")
            .then(|| VOICE.to_string());
    }
    crate::generators::all()
        .iter()
        .find(|g| g.name == row)
        .and_then(|g| kind_of(&g.kind))
}

/// What one row has, summed over the matches and the clip checks.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Tally {
    pub games: u32,
    pub wins: u32,
    pub ties: u32,
    pub made: u32,
    pub failed: u32,
    pub audio_s: f64,
    pub wall_s: f64,
    pub timed: u32,
    /// Clip checks (`row_score`), video rows only.
    pub checks: Option<(u32, u32)>,
    pub usd_per_s: Option<f64>,
    pub takes_s: Option<f64>,
}

impl Tally {
    /// Wins and half the ties, with one win and one loss added: no picks is 0.5, and one lucky pick is not first.
    pub fn win_rate(&self) -> f64 {
        (f64::from(self.wins) + f64::from(self.ties) / 2.0 + 1.0) / (f64::from(self.games) + 2.0)
    }

    /// The mean of the win rate and, on a video row, the clip check pass rate (same +1/+2 rule).
    pub fn quality(&self) -> f64 {
        match self.checks {
            Some((p, n)) => (self.win_rate() + (f64::from(p) + 1.0) / (f64::from(n) + 2.0)) / 2.0,
            None => self.win_rate(),
        }
    }

    /// Picks, duel sides made or failed, and clip checks: how many results the place stands on.
    pub fn results(&self) -> u32 {
        self.games.max(self.made + self.failed) + self.checks.map_or(0, |c| c.1)
    }

    pub fn confidence(&self) -> String {
        match self.results() {
            0 => "none: no results on this machine".into(),
            n @ 1..=4 => format!("low: {n} results; 5 or more before the order means much"),
            n @ 5..=19 => format!("fair: {n} results"),
            n => format!("good: {n} results"),
        }
    }
}

/// Better first: quality, then fewer failures, then cheaper per second, then faster. Licence is not a part.
pub fn order(x: &Tally, y: &Tally) -> Ordering {
    let fail = |t: &Tally| f64::from(t.failed) / f64::from((t.made + t.failed).max(1));
    let speed = |t: &Tally| {
        t.takes_s
            .or((t.timed > 0).then(|| t.wall_s / f64::from(t.timed)))
            .unwrap_or(f64::INFINITY)
    };
    y.quality()
        .total_cmp(&x.quality())
        .then(fail(x).total_cmp(&fail(y)))
        .then(
            x.usd_per_s
                .unwrap_or(f64::INFINITY)
                .total_cmp(&y.usd_per_s.unwrap_or(f64::INFINITY)),
        )
        .then(speed(x).total_cmp(&speed(y)))
}

/// Sums the matches of `kind` per row.
pub fn tally(matches: &[Match], kind: &str) -> BTreeMap<String, Tally> {
    let mut t: BTreeMap<String, Tally> = BTreeMap::new();
    for m in matches.iter().filter(|m| m.kind == kind) {
        for (me, side) in [("a", &m.a), ("b", &m.b)] {
            let r = t.entry(side.row.clone()).or_default();
            if side.made {
                r.made += 1;
            } else {
                r.failed += 1;
            }
            if let (Some(a), Some(w)) = (side.audio_s, side.wall_s) {
                r.audio_s += a;
                r.wall_s += w;
                r.timed += 1;
            }
            match m.winner.as_deref() {
                Some("tie") => {
                    r.games += 1;
                    r.ties += 1;
                }
                Some(w) => {
                    r.games += 1;
                    r.wins += u32::from(w == me);
                }
                None => {}
            }
        }
    }
    t
}

/// The ranking of one kind: each row with data, best first.
pub fn ranking(kind: &str, matches: &[Match]) -> Value {
    let mut t = tally(matches, kind);
    let mut not_ranked = 0;
    if kind == VOICE {
        for v in crate::voices::all() {
            let row = format!("{}:{}", v.engine, v.id);
            if let Some(r) = t.get_mut(&row) {
                // A voice is priced per 1,000 characters, not per second: the per second price is the measured one.
                r.usd_per_s = (v.cost == "free").then_some(0.0);
            } else if v.engine != "none" {
                not_ranked += 1;
            }
        }
    } else {
        let checks = crate::row_score::checks();
        for g in crate::generators::all()
            .iter()
            .filter(|g| kind_of(&g.kind).as_deref() == Some(kind))
        {
            let c = checks.get(&g.name).map(|[p, f]| (*p, p + f));
            if c.is_none() && !t.contains_key(&g.name) {
                not_ranked += 1;
                continue;
            }
            let s = crate::row_score::Score::of(g, 5.0, &checks);
            let r = t.entry(g.name.clone()).or_default();
            // Clip checks are of video rows only.
            r.checks = (kind == "video").then(|| c.unwrap_or((0, 0)));
            r.usd_per_s = Some(s.usd_per_s());
            r.takes_s = s.takes_s;
        }
    }
    let mut rows: Vec<(String, Tally)> = t.into_iter().collect();
    rows.sort_by(|x, y| order(&x.1, &y.1));
    let list: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(i, (row, r))| {
            let round = |x: f64| (x * 1000.0).round() / 1000.0;
            json!({
                "place": i + 1, "row": row, "quality": round(r.quality()), "win_rate": round(r.win_rate()),
                "picks": r.games, "wins": r.wins, "ties": r.ties, "losses": r.games - r.wins - r.ties,
                "made": r.made, "failed": r.failed,
                "clip_checks": r.checks.map(|(p, n)| json!({"passed": p, "checked": n})),
                "usd_per_s": r.usd_per_s.map(round),
                "takes_s": r.takes_s,
                "mean_wall_s": (r.timed > 0).then(|| round(r.wall_s / f64::from(r.timed))),
                "realtime_x": (r.wall_s > 0.0).then(|| round(r.audio_s / r.wall_s)),
                "results": r.results(), "confidence": r.confidence(),
            })
        })
        .collect();
    json!({"kind": kind, "rows": list, "not_ranked": not_ranked,
        "order_by": "quality (win rate of picks, +1 win +1 loss; on video rows the mean with the clip check pass rate), then fewer failures, then price per second, then speed"})
}

/// `rank [--kind K]`: one kind, or every kind that has a result.
pub fn list(kind: Option<&str>) -> Envelope {
    let matches = load();
    let kinds: Vec<String> = match kind {
        Some(k) => match kind_of(k) {
            Some(k) => vec![k],
            None => {
                return usage(
                    format!("no row has the kind '{k}'"),
                    "Use voice, video, image, music, sfx, tts or stt.",
                )
            }
        },
        None => {
            let mut k: Vec<String> = matches.iter().map(|m| m.kind.clone()).collect();
            if !crate::row_score::checks().is_empty() {
                k.push("video".into());
            }
            k.sort();
            k.dedup();
            k
        }
    };
    let mut env = Envelope::ok("rank").with(
        "rankings",
        json!(kinds
            .iter()
            .map(|k| ranking(k, &matches))
            .collect::<Vec<_>>()),
    );
    let open = matches.iter().filter(|m| m.winner.is_none()).count();
    env.metrics.insert("matches".into(), json!(matches.len()));
    env.metrics.insert("not_picked".into(), json!(open));
    env.next = vec!["Two voices on one line: `scriptvox rank duel <engine:id> <engine:id> --text \"...\"`, then `scriptvox rank pick <match> --winner a|b|tie --why \"...\" --by person|agent|judge`.".into()];
    env
}

fn usage(msg: String, fix: &str) -> Envelope {
    Envelope::fail("rank", Exit::Usage, msg, Some(fix.to_string()))
}

fn new_id(m: &[Match], a: &str, b: &str, prompt: &str) -> String {
    let h = blake3::hash(
        format!("{a}\0{b}\0{prompt}\0{}\0{}", m.len(), crate::run::now_utc()).as_bytes(),
    );
    format!("m_{}", &h.to_hex()[..10])
}

pub struct Duel<'a> {
    pub a: &'a str,
    pub b: &'a str,
    pub text: &'a str,
    pub lang: Option<&'a str>,
    pub approve: Option<&'a str>,
    pub max_spend: Option<f64>,
    pub plan_only: bool,
    pub local_only: bool,
    pub use_system: bool,
}

/// `rank duel`: two voice rows read the same line, through `voices --preview` (its plan, approval and `--local-only`).
/// Both files and what was measured are stored as one match with no pick.
pub fn duel(d: &Duel) -> Envelope {
    if d.plan_only {
        return usage(
            "rank duel has no plan of its own".into(),
            "See each side's plan and price with `scriptvox voices --preview <id> --tts <engine> --text \"...\" --plan`.",
        );
    }
    if d.a == d.b {
        return usage(
            "the two rows are the same".into(),
            "Give two different rows.",
        );
    }
    for r in [d.a, d.b] {
        if row_kind(r).as_deref() != Some(VOICE) {
            return usage(
                format!("{r} is not a voice row"),
                "A duel takes 2 voice rows as engine:id (`scriptvox voices --json`), for example kokoro-rust:af_heart. For clips or pictures made another way, store the pick with `rank pick --a <row> --b <row>`.",
            );
        }
    }
    let ff = crate::engine_ffmpeg::Ffmpeg::locate(d.use_system, true).ok();
    let mut sides = vec![];
    for row in [d.a, d.b] {
        let (engine, id) = row.split_once(':').unwrap_or_default();
        let lang = d
            .lang
            .map(crate::voices::lang_code)
            .unwrap_or_else(|| crate::make::detect_lang(d.text).to_string());
        // A file from the voice cache took no time: it is not timed.
        let cached =
            crate::voices::choose(&lang, Some(engine), Some(id), d.local_only).is_ok_and(|v| {
                crate::make::voice_parts(
                    &v,
                    &[],
                    &[crate::pauses::Seg::Speech(d.text.to_string())],
                    None,
                )
                .iter()
                .all(|p| p.cached)
            });
        let t = std::time::Instant::now();
        let env = crate::voices::preview(&crate::voices::Preview {
            id,
            text: Some(d.text),
            brief: None,
            lang: d.lang,
            tts: Some(engine),
            out: None,
            approve: d.approve,
            max_spend: d.max_spend,
            plan_only: false,
            local_only: d.local_only,
            use_system: d.use_system,
        });
        let wall = t.elapsed().as_secs_f64();
        // A plan to approve, a missing install or a bad line is the person's step, not a failure of the row.
        if !env.ok && env.exit != Exit::Error && env.exit != Exit::ProviderRetryable {
            let mut env = env;
            env.command = "rank".into();
            return env;
        }
        let file = env
            .artifacts
            .get("audio")
            .and_then(Value::as_str)
            .map(String::from);
        let lufs = match (&ff, &file) {
            (Some(ff), Some(f)) => {
                crate::audio::measure(ff, std::path::Path::new("."), std::path::Path::new(f))
                    .ok()
                    .and_then(|m| m["input_i"].as_str().and_then(|s| s.parse().ok()))
                    .filter(|l: &f64| l.is_finite() && *l > -70.0)
            }
            _ => None,
        };
        sides.push(Side {
            row: row.to_string(),
            made: env.ok,
            error: env.error.as_ref().map(|e| e.message.clone()),
            audio_s: env.metrics.get("duration_s").and_then(Value::as_f64),
            wall_s: (env.ok && !cached).then_some((wall * 100.0).round() / 100.0),
            lufs: lufs.map(|l: f64| (l * 10.0).round() / 10.0),
            file,
        });
    }
    let mut all = load();
    let b = sides.pop().unwrap_or_default();
    let a = sides.pop().unwrap_or_default();
    let m = Match {
        id: new_id(&all, d.a, d.b, d.text),
        kind: VOICE.into(),
        prompt: d.text.into(),
        a,
        b,
        winner: None,
        by: None,
        why: None,
        at: crate::run::now_utc(),
    };
    all.push(m.clone());
    if let Err(e) = save(&all) {
        return Envelope::fail("rank", Exit::Error, e, None);
    }
    let mut env = Envelope::ok("rank").with("match", json!(m));
    for (k, s) in [("a", &m.a), ("b", &m.b)] {
        if let Some(f) = &s.file {
            env.artifacts.insert(k.into(), json!(f));
        }
    }
    env.next = vec![format!(
        "The person listens to both (artifacts a and b), then `scriptvox rank pick {} --winner a|b|tie --why \"...\" --by person|agent|judge`.",
        m.id
    )];
    env
}

pub struct Pick<'a> {
    pub id: Option<&'a str>,
    pub a: Option<&'a str>,
    pub b: Option<&'a str>,
    pub prompt: Option<&'a str>,
    pub winner: &'a str,
    pub why: &'a str,
    pub by: &'a str,
}

/// `rank pick`: the winner of a duel, or of two rows made outside `rank` (`--a`, `--b`). A second pick replaces the first.
pub fn pick(p: &Pick) -> Envelope {
    if !["a", "b", "tie"].contains(&p.winner) {
        return usage(format!("winner is {}", p.winner), "Use a, b or tie.");
    }
    if !["person", "agent", "judge"].contains(&p.by) {
        return usage(format!("by is {}", p.by), "Use person, agent or judge.");
    }
    if p.why.trim().is_empty() {
        return usage(
            "why is empty".into(),
            "Say what decided the pick, for example: the words were clearer.",
        );
    }
    let mut all = load();
    let i = match (p.id, p.a, p.b) {
        (Some(id), None, None) => match all.iter().position(|m| m.id == id) {
            Some(i) => i,
            None => {
                return usage(
                    format!("no match has the id {id}"),
                    "Run `scriptvox rank --json`, or `rank duel` first.",
                )
            }
        },
        (None, Some(a), Some(b)) => {
            let (ka, kb) = (row_kind(a), row_kind(b));
            if ka.is_none() || kb.is_none() {
                return usage(
                    format!("{} is not a row", if ka.is_none() { a } else { b }),
                    "Use a name from `scriptvox providers --json` or a voice as engine:id from `scriptvox voices --json`.",
                );
            }
            if ka != kb || a == b {
                return usage(
                    "the two rows are not 2 different rows of one kind".into(),
                    "Pick between 2 rows of the same kind.",
                );
            }
            let prompt = p.prompt.unwrap_or_default();
            let side = |r: &str| Side {
                row: r.into(),
                made: true,
                ..Side::default()
            };
            all.push(Match {
                id: new_id(&all, a, b, prompt),
                kind: ka.unwrap_or_default(),
                prompt: prompt.into(),
                a: side(a),
                b: side(b),
                winner: None,
                by: None,
                why: None,
                at: crate::run::now_utc(),
            });
            all.len() - 1
        }
        _ => return usage(
            "give a match id, or both --a and --b".into(),
            "`rank pick <match> --winner a ...` or `rank pick --a <row> --b <row> --winner a ...`.",
        ),
    };
    let m = &mut all[i];
    let before = m.winner.clone();
    m.winner = Some(p.winner.into());
    m.by = Some(p.by.into());
    m.why = Some(p.why.trim().into());
    let (m, kind) = (m.clone(), m.kind.clone());
    if let Err(e) = save(&all) {
        return Envelope::fail("rank", Exit::Error, e, None);
    }
    let mut env = Envelope::ok("rank")
        .with("match", json!(m))
        .with("ranking", ranking(&kind, &all));
    if let Some(b) = before {
        env.findings.push(json!({"gate": "rank", "status": "warn", "detail": format!("the pick was {b}; it is now {}", p.winner)}));
    }
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(a: &str, b: &str, w: Option<&str>) -> Match {
        let side = |r: &str| Side {
            row: r.into(),
            made: true,
            audio_s: Some(2.0),
            wall_s: Some(1.0),
            ..Side::default()
        };
        Match {
            id: "m".into(),
            kind: VOICE.into(),
            prompt: String::new(),
            a: side(a),
            b: side(b),
            winner: w.map(String::from),
            by: None,
            why: None,
            at: String::new(),
        }
    }

    #[test]
    fn wins_order_rows_and_few_results_say_low() {
        let all = [
            m("x", "y", Some("a")),
            m("x", "y", Some("a")),
            m("y", "x", Some("tie")),
            m("x", "y", None),
        ];
        let t = tally(&all, VOICE);
        let (x, y) = (&t["x"], &t["y"]);
        assert_eq!((x.games, x.wins, x.ties, x.made), (3, 2, 1, 4));
        assert_eq!((y.games, y.wins, y.ties), (3, 0, 1));
        assert!((x.win_rate() - 3.5 / 5.0).abs() < 1e-9);
        assert_eq!(order(x, y), Ordering::Less);
        assert!(x.confidence().starts_with("low: 4"));
        assert!(Tally::default().confidence().starts_with("none"));
    }

    #[test]
    fn a_failure_ranks_lower_when_picks_tie() {
        let mut all = [m("x", "y", None)];
        all[0].b.made = false;
        let t = tally(&all, VOICE);
        assert_eq!(order(&t["x"], &t["y"]), Ordering::Less);
        assert_eq!(t["y"].failed, 1);
    }

    #[test]
    fn clip_checks_count_in_quality_and_kinds_fold() {
        let a = Tally {
            checks: Some((4, 4)),
            ..Tally::default()
        };
        let b = Tally {
            checks: Some((0, 4)),
            ..Tally::default()
        };
        assert_eq!(order(&a, &b), Ordering::Less);
        assert_eq!(a.results(), 4);
        assert_eq!(kind_of("video").as_deref(), Some("video"));
        assert_eq!(kind_of("voice").as_deref(), Some("voice"));
        assert_eq!(kind_of("nope"), None);
    }
}
