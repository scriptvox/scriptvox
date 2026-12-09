//! `scriptvox clips <video>`: a long talk into ranked shorts. The free speech row gives the sentences, the free text row picks
//! the parts that stand alone and writes a hook for each, and `edit` cuts, crops and captions them. Idea: OpenMontage's clip
//! factory, which leaves all of this to the agent; our own code.

use crate::engine_ffmpeg::Ffmpeg;
use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::judge;
use serde_json::{json, Value};
use std::path::PathBuf;

pub struct Args {
    pub input: PathBuf,
    pub count: usize,
    pub min: f64,
    pub max: f64,
    pub aspect: String,
    pub track: bool,
    pub captions: String,
    pub caption_style: crate::caption_style::Style,
    pub lang: Option<String>,
    pub plan: bool,
    /// `--by vision`: the vision service scores the shots by what they show; no speech is read
    /// (`docs/specs/clips-vision.md`).
    pub vision: bool,
    /// `--by signals`: sound, motion and cutting pace score the shots, no service (`signals.rs`).
    pub signals: bool,
    pub terms: Option<crate::say::Terms>,
    /// `--parts "12-42 A hook; 1:40-2:10"`: the agent's own parts, in place of a service.
    pub parts: Option<String>,
    pub use_system: bool,
}

/// `12-42 A hook; 1:40-2:10`: each part a span (seconds or M:SS) and an optional hook, inside the video.
pub fn parse_parts(s: &str, total: f64) -> Result<Vec<(Span, String)>, String> {
    let secs = |t: &str| -> Option<f64> {
        t.split(':').try_fold(0.0, |acc, n| {
            n.trim().parse::<f64>().ok().map(|v| acc * 60.0 + v)
        })
    };
    let mut out = Vec::new();
    for part in s.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (span, hook) = part.split_once(char::is_whitespace).unwrap_or((part, ""));
        let (a, b) = span
            .split_once('-')
            .and_then(|(a, b)| Some((secs(a)?, secs(b)?)))
            .ok_or(format!("\"{part}\" does not start with FROM-TO"))?;
        if !(a >= 0.0 && a < b) {
            return Err(format!("\"{part}\": the start must come before the end"));
        }
        if b > total + 0.5 {
            return Err(format!("\"{part}\" ends after the video ({total:.0} s)"));
        }
        out.push(((a, b.min(total)), hook.trim().to_string()));
    }
    if out.is_empty() {
        return Err("no part given".into());
    }
    Ok(out)
}

fn fail(exit: Exit, msg: impl Into<String>, fix: &str) -> Envelope {
    Envelope::fail("clips", exit, msg.into(), Some(fix.into()))
}

/// A sentence: start and end in seconds.
type Span = (f64, f64);

#[derive(Debug, PartialEq)]
pub struct Pick {
    pub first: usize,
    pub last: usize,
    pub score: u64,
    pub hook: String,
    pub why: String,
}

/// Sentences for one request to the model.
const PICK_CHUNK_S: f64 = 1200.0;

/// Ranges of sentences of about `chunk` seconds each. Each starts `overlap` seconds before the last one ended.
fn pick_chunks(spans: &[Span], chunk: f64, overlap: f64) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut lo = 0;
    while lo < spans.len() {
        // At least one sentence, however long.
        let hi = (lo + 1..spans.len())
            .find(|&i| spans[i].1 - spans[lo].0 > chunk)
            .unwrap_or(spans.len());
        out.push((lo, hi));
        if hi == spans.len() {
            break;
        }
        let back = spans[hi].0 - overlap;
        lo = (lo + 1..hi).find(|&i| spans[i].0 >= back).unwrap_or(hi);
    }
    out
}

/// The picks of one reply, with sentence numbers of the whole list.
fn shift_picks(reply: &str, by: usize) -> Vec<Value> {
    let v: Value = serde_json::from_str(
        reply
            .trim()
            .trim_start_matches("```json")
            .trim_end_matches("```")
            .trim(),
    )
    .unwrap_or(Value::Null);
    v["clips"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let mut c = c.clone();
            c["first"] = json!(c["first"].as_u64()? as usize + by);
            c["last"] = json!(c["last"].as_u64()? as usize + by);
            Some(c)
        })
        .collect()
}

/// The parts from the reply: inside the sentence list, stretched or cut by whole sentences to `min` to `max` seconds,
/// no two sharing a sentence, best first, at most `count`. A part that cannot fit is left out.
pub fn valid_picks(reply: &str, spans: &[Span], min: f64, max: f64, count: usize) -> Vec<Pick> {
    let v: Value = serde_json::from_str(
        reply
            .trim()
            .trim_start_matches("```json")
            .trim_end_matches("```")
            .trim(),
    )
    .unwrap_or(Value::Null);
    let mut picks: Vec<Pick> = v["clips"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let first = c["first"].as_u64()? as usize;
            let mut last = (c["last"].as_u64()? as usize).min(spans.len().checked_sub(1)?);
            if first > last {
                return None;
            }
            let len = |l: usize| spans[l].1 - spans[first].0;
            while len(last) < min && last + 1 < spans.len() {
                last += 1;
            }
            while len(last) > max && last > first {
                last -= 1;
            }
            (min..=max).contains(&len(last)).then(|| Pick {
                first,
                last,
                score: c["score"].as_u64().unwrap_or(0).min(10),
                hook: c["hook"].as_str().unwrap_or("").trim().to_string(),
                why: c["why"].as_str().unwrap_or("").trim().to_string(),
            })
        })
        .collect();
    picks.sort_by_key(|p| std::cmp::Reverse(p.score));
    let mut kept: Vec<Pick> = Vec::new();
    for p in picks {
        if kept.len() < count && kept.iter().all(|k| p.last < k.first || p.first > k.last) {
            kept.push(p);
        }
    }
    kept
}

/// Ask the free text row for parts; the reply is kept by the sentences, so a rerun picks the same.
fn ask_picks(
    sentences: &[Value],
    count: usize,
    min: f64,
    max: f64,
) -> Result<String, (Exit, String)> {
    let list: String = sentences
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "{i} [{:.0}s] {}\n",
                s["end"].as_f64().unwrap_or(0.0) - s["start"].as_f64().unwrap_or(0.0),
                s["text"].as_str().unwrap_or("")
            )
        })
        .collect();
    let want = count * 2;
    let prompt = format!(
        "Below are the numbered sentences of a long talk, each with its length. Pick up to {want} parts that work as short videos \
for people who did not see the talk: {min:.0} to {max:.0} seconds, a run of whole sentences that makes sense alone and opens with something \
that makes a viewer stay (a claim, a number, a surprise, a question), not with \"so\", \"and\", or a word that points back. It ends on its own last point, not on a sentence that opens the next topic. They must not overlap.\n\n\
For each part give: first and last (sentence numbers), score (1 to 10, how well it stands alone and holds a viewer; be strict), hook (a headline of at most 6 words, in the language of the talk, \
that adds to the first sentence and does not repeat it), why (under 12 words, in English).\n\n{list}"
    );
    let key = blake3::hash(prompt.as_bytes()).to_hex();
    let body = json!({
        "model": judge::vision_model(),
        "temperature": 0,
        "max_tokens": 300 + want * 80,
        "messages": [{"role": "user", "content": prompt}],
        "response_format": {"type": "json_schema", "json_schema": {"name": "clips", "schema": {
            "type": "object",
            "properties": {"clips": {"type": "array", "items": {
                "type": "object",
                "properties": {
                    "first": {"type": "integer"}, "last": {"type": "integer"}, "score": {"type": "integer"},
                    "hook": {"type": "string"}, "why": {"type": "string"}
                },
                "required": ["first", "last", "score", "hook", "why"]
            }}},
            "required": ["clips"]
        }}},
        "chat_template_kwargs": {"enable_thinking": false}
    });
    let url = judge::need_vision()?;
    let mut failed = None;
    // A cut-off reply is not kept, so a retry can help.
    let good = |t: &str| {
        serde_json::from_str::<Value>(t)
            .is_ok_and(|v| v["clips"].as_array().is_some_and(|c| !c.is_empty()))
    };
    let reply = crate::match_media::cached(format!("clips-{}.json", &key[..16]), good, || {
        judge::ask(&url, &body).map_err(|(exit, e)| {
            failed = Some(exit);
            e
        })
    });
    reply.map_err(|e| (failed.unwrap_or(Exit::Error), e))
}

pub fn run(mut a: Args) -> Envelope {
    // `--captions punch`: a caption look (`caption_look.rs`); clips has no highlight option.
    crate::caption_look::apply(&mut a.captions, &mut a.caption_style, None);
    if !["karaoke", "pop", "reveal", "boxed"].contains(&a.captions.as_str()) {
        return fail(
            Exit::Usage,
            format!("unknown caption style {}", a.captions),
            &format!(
                "Use --captions karaoke, pop or reveal, or a look: {}.",
                crate::caption_look::names()
            ),
        );
    }
    // Before any call: a bad style would fail each clip after the talk was heard and scored.
    if let Some((e, fix)) = a.caption_style.check(Some(&a.captions)) {
        return fail(Exit::Usage, e, fix);
    }
    if let Some(env) = crate::media_gate::refuse("clips", [&a.input]) {
        return env;
    }
    let hdr = match crate::engine_ffmpeg::sdr_input(&mut a.input, a.use_system) {
        Ok(h) => h,
        Err(e) => {
            return fail(
                Exit::Error,
                e,
                "Check the file, and that the disk has room.",
            )
        }
    };
    let mut env = run_sdr(a);
    env.findings.extend(hdr);
    env
}

fn run_sdr(a: Args) -> Envelope {
    if a.count == 0 || a.min <= 0.0 || a.max <= a.min {
        return fail(
            Exit::Usage,
            "--count must be 1 or more, and --max over --min",
            "Give for example --count 3 --min 20 --max 60.",
        );
    }
    if crate::make::frame(&a.aspect).is_none() {
        return fail(
            Exit::Usage,
            format!("unknown aspect {}", a.aspect),
            "Use --aspect 9:16, 16:9, 1:1, 4:5, 3:4, 4:3, 2:3 or 21:9.",
        );
    }
    if !a.input.is_file() {
        return fail(
            Exit::Usage,
            format!("{} does not exist", a.input.display()),
            "Give a video file.",
        );
    }
    let ff = match Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("clips", e),
    };
    let total = match ff.duration(&a.input) {
        Ok(t) => t,
        Err(e) => return fail(Exit::Usage, e, "Give a video FFmpeg can read."),
    };
    // The same refusal `edit` gives, before the transcript and with --plan too.
    if let Some(made) = crate::edit::crop_cuts_text(&ff, &a.input, &a.aspect) {
        return fail(
            Exit::Usage,
            format!("this ScriptVox video was made in {made}: a {} crop cuts its burned captions and cards", a.aspect),
            &format!("Give --aspect {made}, or use the original footage."),
        );
    }
    if total < a.min && a.parts.is_none() {
        return fail(
            Exit::Usage,
            format!(
                "the video runs {total:.0} s, shorter than --min {:.0}",
                a.min
            ),
            "Lower --min, or use `scriptvox edit` on this video.",
        );
    }
    let given = match a.parts.as_deref().map(|p| parse_parts(p, total)) {
        Some(Err(e)) => {
            return fail(
                Exit::Usage,
                format!("--parts: {e}"),
                "Give FROM-TO and an optional hook for each part, split by ';': --parts \"12-42 A hook; 1:40-2:10\".",
            )
        }
        Some(Ok(_)) if a.vision || a.signals => {
            return fail(Exit::Usage, "--parts and --by both pick the parts", "Keep one of the two.")
        }
        Some(Ok(p)) => Some(p),
        None => None,
    };
    let (spans, texts, picks, doc_file, units) = match if let Some(g) = &given {
        // The agent's parts: no service, no transcript here; each short hears its own speech for the captions.
        Ok((
            g.iter().map(|x| x.0).collect(),
            vec![String::new(); g.len()],
            g.iter()
                .enumerate()
                .map(|(i, x)| Pick {
                    first: i,
                    last: i,
                    score: 0,
                    hook: x.1.clone(),
                    why: "given".into(),
                })
                .collect(),
            None,
            g.len(),
        ))
    } else if a.vision || a.signals {
        vision_picks(&a, &ff, total)
    } else {
        talk_picks(&a, &ff, total)
    } {
        Ok(x) => x,
        Err(env) => return *env,
    };
    // A little air around the first and last word, as the edit skill says; a shot is cut on its own cuts.
    let (before, after) = if a.vision || a.signals || given.is_some() {
        (0.0, 0.0)
    } else {
        (0.15, 0.2)
    };
    let stem = a
        .input
        .file_stem()
        .map_or("video".into(), |s| s.to_string_lossy().into_owned());
    let mut clips = Vec::new();
    let mut failed = None;
    for (n, p) in picks.iter().enumerate() {
        let from = (spans[p.first].0 - before).max(0.0);
        let to = (spans[p.last].1 + after).min(total);
        // Never over an earlier short: another talk or another run may have the same name.
        let out = (0..)
            .map(|k| match k {
                0 => format!("{stem}-clip{}.mp4", n + 1),
                k => format!("{stem}-clip{}-{k}.mp4", n + 1),
            })
            .map(|name| PathBuf::from("scriptvox-out").join(name))
            .find(|p| !p.exists())
            .unwrap();
        let text: Vec<&str> = texts[p.first..=p.last].iter().map(String::as_str).collect();
        let mut row = json!({
            "rank": n + 1, "score": p.score, "hook": p.hook, "why": p.why,
            "from": (from * 100.0).round() / 100.0, "to": (to * 100.0).round() / 100.0,
            "seconds": ((to - from) * 10.0).round() / 10.0, "text": text.join(" "),
        });
        if !a.plan {
            let env = crate::edit::run(crate::edit::Args {
                terms: None, // the transcript file above has the term fixes already
                label: None,
                lower_third: None,
                keep_words: None,
                bleep: None,
                bleep_with: None,
                bleep_pad: None,
                words: None,
                cut_retakes: false,
                clean_voice: None,
                zoom: vec![],
                text: None,
                fit: None,
                broll: vec![],
                zoom_on_emphasis: false,
                plan: false,
                input: a.input.clone(),
                cut_silence: false,
                min_silence: 0.8,
                pad: 0.15,
                noise_db: -35.0,
                reframe: Some(a.aspect.clone()),
                reframe_at: vec![],
                caption_at: None,
                captions_sync: false,
                track: a.track,
                crop_text: false,
                cut_fillers: false,
                subject: None,
                keep: None,
                speed: None,
                duration: None,
                cut_still: false,
                blur: vec![],
                from: Some(from),
                to: Some(to),
                // By vision no speech was read: no captions.
                captions: (!a.vision && !a.signals).then(|| a.captions.clone()),
                // The talk was heard once above: each clip takes its words from there, so a paid row is not paid twice.
                captions_file: doc_file.clone(),
                captions_second: None,
                lang: a.lang.clone(),
                // A hook the fonts cannot draw (an emoji from the model) is left out: the short still works.
                hook: Some(p.hook.clone())
                    .filter(|h| !h.is_empty() && crate::textlint::check(h).is_empty()),
                emphasis: None,
                music: None,
                music_level: None,
                sfx: vec![],
                sfx_level: None,
                speed_ranges: None,
                small: Default::default(),
                layout: None,
                with: None,
                speakers: None,
                swap_speakers: false,
                caption_style: a.caption_style.clone(),
                music_cut: (None, None),
                background: None,
                alpha: false,
                enhance: false,
                max_spend: None,
                lipsync: None,
                logo: None,
                logo_corner: None,
                logo_width: None,
                progress: false,
                loudness: false,
                look: None,
                hook_at: None,
                fade: None,
                accent: None,
                out: Some(out),
                use_system: a.use_system,
            });
            if let Some(e) = env.error.as_ref().filter(|_| !env.ok) {
                failed = Some((env.exit, n + 1, e.message.clone(), e.fix.clone()));
                row["error"] = json!(e.message);
            }
            row["video"] = env.artifacts.get("video").cloned().unwrap_or(Value::Null);
            row["findings"] = json!(env.findings);
        }
        clips.push(row);
    }
    let mut env = match failed {
        Some((exit, n, m, fix)) => Envelope::fail("clips", exit, format!("clip {n}: {m}"), fix),
        None => Envelope::ok("clips"),
    };
    env.metrics.insert("clips".into(), json!(clips.len()));
    env.metrics.insert(
        if a.vision || a.signals {
            "shots"
        } else {
            "sentences"
        }
        .into(),
        json!(units),
    );
    if !a.plan {
        env.artifacts
            .insert("video".into(), clips[0]["video"].clone());
    }
    if env.ok {
        env.next = if a.plan {
            vec![
                "Drop --plan to cut them, or give the `from` and `to` you like to `scriptvox edit`."
                    .into(),
            ]
        } else {
            let first = clips[0]["video"].as_str().unwrap_or("<clip>");
            vec![
                format!("scriptvox snapshot {first} --sheet 9 --json, then the same for each other `clips[].video`."),
                format!("scriptvox export {first} --json"),
            ]
        };
    }
    env.with("clips", json!(clips))
}

/// The sentences (times and text), the picks and the transcript file of a talk.
type Picked = (Vec<Span>, Vec<String>, Vec<Pick>, Option<PathBuf>, usize);

fn talk_picks(a: &Args, ff: &Ffmpeg, total: f64) -> Result<Picked, Box<Envelope>> {
    // Before the transcript: without this service the talk's sound would leave for nothing.
    if let Err((exit, e)) = judge::need_vision() {
        return Err(Box::new(fail(
            exit,
            e,
            "Set a vision service, or pick parts yourself.",
        )));
    }
    let (doc, _) = match crate::analyze::transcribe_terms(
        ff,
        &a.input,
        a.lang.as_deref(),
        total,
        a.terms.as_ref(),
    ) {
        Ok(d) => d,
        Err(mut env) => {
            env.command = "clips".into();
            return Err(env);
        }
    };
    let sentences: Vec<Value> = doc["sentences"].as_array().cloned().unwrap_or_default();
    let spans: Vec<Span> = sentences
        .iter()
        .map(|s| {
            (
                s["start"].as_f64().unwrap_or(0.0),
                s["end"].as_f64().unwrap_or(0.0),
            )
        })
        .collect();
    // A long talk goes in pieces of about 20 minutes that overlap by a clip, so no list is too long for the model. Each
    // piece gives its best, and the scores decide.
    let mut all = Vec::new();
    for (lo, hi) in pick_chunks(&spans, PICK_CHUNK_S, a.max) {
        let reply =
            match ask_picks(&sentences[lo..hi], a.count, a.min, a.max) {
                Ok(r) => r,
                Err((exit, e)) => return Err(Box::new(fail(
                    exit,
                    e,
                    "Run it again, or pick parts yourself from `scriptvox analyze --transcript`.",
                ))),
            };
        all.extend(shift_picks(&reply, lo));
    }
    let reply = json!({"clips": all}).to_string();
    let picks = valid_picks(&reply, &spans, a.min, a.max, a.count);
    if picks.is_empty() {
        return Err(Box::new(fail(
            Exit::GateFailed,
            format!(
                "no part of {:.0} to {:.0} s stands alone in {} sentences",
                a.min,
                a.max,
                sentences.len()
            ),
            "Widen --min and --max, or pick parts yourself from `scriptvox analyze --transcript`.",
        )));
    }
    let texts = sentences
        .iter()
        .map(|s| s["text"].as_str().unwrap_or("").to_string())
        .collect();
    let file = doc["file"].as_str().map(PathBuf::from);
    Ok((spans, texts, picks, file, sentences.len()))
}

/// The shots of a video (a shot longer than `max` is split in equal pieces), at most this many scored.
const MAX_SHOTS: usize = crate::shots::MAX_CALLS * crate::shots::BATCH;

/// Shots from the cuts; a shot longer than `max` becomes equal pieces of at most `max`, so a long take can be a part.
fn shot_spans(shots: &[Span], max: f64) -> Vec<Span> {
    shots
        .iter()
        .flat_map(|&(s, e)| {
            let n = ((e - s) / max).ceil().max(1.0) as usize;
            let step = (e - s) / n as f64;
            (0..n).map(move |i| (s + step * i as f64, s + step * (i + 1) as f64))
        })
        .collect()
}

/// One vision request for a batch of shots: (start, end, measured change, key frame JPEG).
fn score_request(model: &str, batch: &[(f64, f64, f64, Vec<u8>)]) -> Value {
    use base64::Engine as _;
    let mut content = vec![];
    for (i, (s, e, change, jpg)) in batch.iter().enumerate() {
        content.push(json!({"type": "text", "text": format!(
            "Shot {}: {s:.1} to {e:.1} s, measured picture change {change:.2} (0 still, 0.1 and more: much motion).", i + 1)}));
        content.push(json!({"type": "image_url", "image_url": {"url": format!(
            "data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpg))}}));
    }
    content.push(json!({"type": "text", "text": format!(
        "These {} frames are the key frames of shots of one video, in time order. For each shot reply with: `score`: 1 to \
         10, how much a viewer wants to see this shot in a highlight reel (action, faces and emotion, a change or a \
         surprise score high; an empty, flat or static frame scores low; be strict). `what`: what is in the shot, at \
         most 15 words. `hook`: a headline of at most 6 words. `why`: the reason for the score, at most 12 words. \
         Describe only what the frame shows; name no real person, brand or place. Reply with JSON only.",
        batch.len()
    )}));
    let item = json!({"type": "object", "properties": {
        "score": {"type": "integer"}, "what": {"type": "string"}, "hook": {"type": "string"}, "why": {"type": "string"}},
        "required": ["score", "what", "hook", "why"]});
    json!({
        "model": model,
        "temperature": 0,
        "max_tokens": 200 + 120 * batch.len(),
        "messages": [{"role": "user", "content": content}],
        "response_format": {"type": "json_schema", "json_schema": {"name": "highlights", "schema": {
            "type": "object",
            "properties": {"shots": {"type": "array", "items": item, "minItems": batch.len(), "maxItems": batch.len()}},
            "required": ["shots"]
        }}},
        "chat_template_kwargs": {"enable_thinking": false}
    })
}

/// The scores of `n` shots: one entry per shot, a score of 1 to 10. Text around the JSON (a thinking part) is allowed.
fn parse_scores(text: &str, n: usize) -> Result<Vec<Value>, String> {
    let v = crate::text_rows::first_json(text).ok_or("the reply holds no JSON object")?;
    let list = v["shots"]
        .as_array()
        .ok_or("the reply has no `shots` list")?;
    if list.len() != n {
        return Err(format!("the reply has {} shots, not {n}", list.len()));
    }
    let cut = |x: &Value, max: usize| {
        x.as_str()
            .unwrap_or("")
            .trim()
            .chars()
            .take(max)
            .collect::<String>()
    };
    list.iter()
        .enumerate()
        .map(|(i, s)| match s["score"].as_u64() {
            Some(score @ 1..=10) => Ok(json!({"score": score, "what": cut(&s["what"], 120),
                "hook": cut(&s["hook"], 60), "why": cut(&s["why"], 120)})),
            _ => Err(format!("shot {}: `score` must be 1 to 10", i + 1)),
        })
        .collect()
}

/// The shots scored by the vision service, and the picks: the best shots, each grown by whole shots to `--min`.
fn vision_picks(a: &Args, ff: &Ffmpeg, total: f64) -> Result<Picked, Box<Envelope>> {
    let url = if a.signals {
        String::new()
    } else {
        judge::need_vision().map_err(|(exit, e)| {
            Box::new(fail(
                exit,
                e,
                "Set a vision service, or pick parts yourself with `scriptvox analyze --shots`.",
            ))
        })?
    };
    let cuts = crate::analyze::picture_cuts(ff, &a.input, 0.25).map_err(|e| {
        Box::new(fail(
            Exit::Error,
            e,
            "Check the video with `scriptvox check`.",
        ))
    })?;
    let mut spans = shot_spans(&crate::analyze::shot_stats(&cuts, total).0, a.max);
    // The cap holds down the vision service's calls; signals cost nothing per shot, so a long video keeps all of them.
    if !a.signals {
        spans.truncate(MAX_SHOTS);
    }
    let grey = crate::shots::grey_frames(ff, &a.input).unwrap_or_default();
    // No service: each shot scored by its sound, motion and pace.
    let seen: Vec<Value> = if a.signals {
        let loud = crate::signals::loudness(ff, &a.input).unwrap_or_default();
        let motion: Vec<f64> = spans
            .iter()
            .map(|&(s, e)| {
                crate::shots::motion(&grey, s, e)["change"]
                    .as_f64()
                    .unwrap_or(0.0)
            })
            .collect();
        crate::signals::score(&spans, &loud, &motion)
            .into_iter()
            .map(|(mark, sig)| json!({"score": mark, "hook": "", "why": crate::signals::why(&sig), "what": "", "signals": sig}))
            .collect()
    } else {
        Vec::new()
    };
    let seen = if a.signals {
        seen
    } else {
        vision_scores(a, ff, &spans, &grey, &url)?
    };
    // Each shot is one candidate; `valid_picks` grows it by whole shots to --min, keeps it under --max, best first.
    let clips: Vec<Value> = seen
        .iter()
        .enumerate()
        .map(|(i, s)| json!({"first": i, "last": i, "score": s["score"], "hook": s["hook"], "why": s["why"]}))
        .collect();
    let picks = valid_picks(
        &json!({"clips": clips}).to_string(),
        &spans,
        a.min,
        a.max,
        a.count,
    );
    if picks.is_empty() {
        return Err(Box::new(fail(
            Exit::GateFailed,
            format!(
                "no run of shots of {:.0} to {:.0} s in {} shots",
                a.min,
                a.max,
                spans.len()
            ),
            "Widen --min and --max.",
        )));
    }
    let texts = seen
        .iter()
        .map(|s| s["what"].as_str().unwrap_or("").to_string())
        .collect();
    let n = spans.len();
    Ok((spans, texts, picks, None, n))
}

/// The vision service's score of each shot, from a key frame and its motion.
fn vision_scores(
    a: &Args,
    ff: &Ffmpeg,
    spans: &[Span],
    grey: &[Vec<u8>],
    url: &str,
) -> Result<Vec<Value>, Box<Envelope>> {
    let stem = a
        .input
        .file_stem()
        .map_or("video".into(), |s| s.to_string_lossy().into_owned());
    let dir = PathBuf::from("scriptvox-out").join(format!("{stem}.highlights"));
    let _ = std::fs::create_dir_all(&dir);
    let model = judge::vision_model();
    let mut seen: Vec<Value> = Vec::new();
    for (c, idx) in (0..spans.len())
        .collect::<Vec<_>>()
        .chunks(crate::shots::BATCH)
        .enumerate()
    {
        let mut batch = Vec::new();
        for &i in idx {
            let (s, e) = spans[i];
            let f = dir.join(format!("shot{:02}.jpg", i + 1));
            let jpg = judge::grab(ff, &a.input, s + (e - s) / 3.0, 512, &f).map_err(|e| {
                Box::new(fail(
                    Exit::Error,
                    format!("shot {}: no key frame: {e}", i + 1),
                    "Check the video with `scriptvox check`.",
                ))
            })?;
            let change = crate::shots::motion(grey, s, e)["change"]
                .as_f64()
                .unwrap_or(0.0);
            batch.push((s, e, change, jpg));
        }
        let body = score_request(&model, &batch);
        // A reply that fails or cannot be read is asked once more.
        let once = || {
            judge::ask(url, &body)
                .and_then(|t| parse_scores(&t, batch.len()).map_err(|e| (Exit::Error, e)))
        };
        let got = once().or_else(|_| once()).map_err(|(exit, e)| {
            Box::new(fail(exit, format!("request {}: the vision service gave no usable scores, asked twice: {e}", c + 1),
                "Run it again, or set SCRIPTVOX_VISION_MODEL to a model that reads several pictures."))
        })?;
        seen.extend(got);
    }
    // `media find` searches what was seen (`find_index.rs`).
    if let Some(k) = crate::find_index::key(&a.input) {
        let parts: Vec<Value> = seen
            .iter()
            .zip(spans)
            .map(|(s, (from, to))| json!({"start": from, "end": to, "text": s["what"]}))
            .collect();
        crate::find_index::add(std::path::Path::new("."), &a.input, &k, "sight", &parts);
    }
    Ok(seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_goes_in_chunks_that_overlap_by_a_clip() {
        let spans: Vec<Span> = (0..100)
            .map(|i| (i as f64 * 60.0, i as f64 * 60.0 + 50.0))
            .collect();
        let c = pick_chunks(&spans, 1200.0, 120.0);
        assert_eq!(c[0], (0, 20));
        assert_eq!(c[1].0, 18);
        assert_eq!(c.last().unwrap().1, 100);
        assert_eq!(pick_chunks(&spans[..5], 1200.0, 120.0), [(0, 5)]);
        // A sentence longer than a chunk must not hang.
        assert_eq!(
            pick_chunks(&[(0.0, 5000.0), (5000.0, 5001.0)], 1200.0, 60.0).len(),
            2
        );
        let s = shift_picks(r#"{"clips":[{"first":1,"last":2,"score":7}]}"#, 18);
        assert_eq!(
            (
                s[0]["first"].as_u64(),
                s[0]["last"].as_u64(),
                s[0]["score"].as_u64()
            ),
            (Some(19), Some(20), Some(7))
        );
    }

    fn spans() -> Vec<Span> {
        (0..10)
            .map(|i| (i as f64 * 10.0, i as f64 * 10.0 + 9.5))
            .collect()
    }

    #[test]
    fn parts_fit_the_length_and_do_not_overlap_best_first() {
        let r = r#"{"clips": [
            {"first": 0, "last": 0, "score": 5, "hook": "short", "why": "x"},
            {"first": 1, "last": 2, "score": 9, "hook": "overlap", "why": "x"},
            {"first": 2, "last": 9, "score": 7, "hook": "long", "why": "x"},
            {"first": 7, "last": 40, "score": 3, "hook": "past the end", "why": "x"},
            {"first": 7, "last": 2, "score": 10, "hook": "backward", "why": "x"}
        ]}"#;
        let p = valid_picks(r, &spans(), 20.0, 40.0, 3);
        let got: Vec<(usize, usize, &str)> = p
            .iter()
            .map(|x| (x.first, x.last, x.hook.as_str()))
            .collect();
        // "overlap" 1-2 is 19.5 s, stretched to 1-3. "long" 2-9 is cut to 2-5, which overlaps, so it goes. "short" 0-0
        // stretches into 1-3, so it goes too. "past the end" is held at the last sentence.
        assert_eq!(got, vec![(1, 3, "overlap"), (7, 9, "past the end")]);
    }

    #[test]
    fn a_long_take_is_split_and_scores_are_read_past_a_thinking_part() {
        let s = shot_spans(&[(0.0, 4.0), (4.0, 16.0)], 5.0);
        assert_eq!(s, [(0.0, 4.0), (4.0, 8.0), (8.0, 12.0), (12.0, 16.0)]);
        let r = r#"I think {a lot}. {"shots":[{"score":8,"what":"a dog runs","hook":"Run","why":"motion"}]}"#;
        assert_eq!(parse_scores(r, 1).unwrap()[0]["score"], 8);
        assert!(parse_scores(r, 2).unwrap_err().contains("not 2"));
        assert!(parse_scores(r#"{"shots":[{"score":0}]}"#, 1)
            .unwrap_err()
            .contains("1 to 10"));
    }

    #[test]
    fn given_parts_are_read_and_bad_ones_named() {
        let p = parse_parts("12-42 A strong hook; 1:40-2:10", 300.0).unwrap();
        assert_eq!(
            p,
            vec![
                ((12.0, 42.0), "A strong hook".into()),
                ((100.0, 130.0), String::new())
            ]
        );
        assert!(parse_parts("42-12", 300.0)
            .unwrap_err()
            .contains("before the end"));
        assert!(parse_parts("10-400", 300.0)
            .unwrap_err()
            .contains("after the video"));
        assert!(parse_parts("Intro 0-10", 300.0).is_err());
        assert!(parse_parts(" ; ", 300.0).is_err());
    }

    #[test]
    fn a_bad_reply_gives_no_parts() {
        assert!(valid_picks("sorry", &spans(), 20.0, 40.0, 3).is_empty());
        assert!(valid_picks(r#"{"clips": [{"first": 0}]}"#, &spans(), 20.0, 40.0, 3).is_empty());
        assert!(valid_picks(r#"{"clips": []}"#, &[], 20.0, 40.0, 3).is_empty());
    }
}
