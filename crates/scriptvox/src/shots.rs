//! `analyze --shots` and `analyze --like --per-shot` (docs/specs/shots.md): each shot of a video with its times, a key
//! frame, a measured camera move and, from the user's vision service, its type and a prompt to make it again; and a
//! brief with one scene per shot. Idea from rea-video's shot breakdown and hypit's "clone a video" skill (README claims
//! only); our own design and code.

use crate::engine_ffmpeg::Ffmpeg;
use serde_json::{json, Value};
use std::path::Path;

/// The shot types a reply may name.
pub const TYPES: [&str; 6] = ["avatar", "screen", "broll", "product", "text", "mixed"];
/// Key frames in one vision request.
pub const BATCH: usize = 6;
/// At most this many requests per video: 48 shots. Shots past it are measured, not seen.
pub const MAX_CALLS: usize = 8;

/// The vision requests for `n` shots.
pub fn calls(n: usize) -> usize {
    n.div_ceil(BATCH).min(MAX_CALLS)
}

// The motion measure: small grey frames at 4 fps.
pub(crate) const W: usize = 64;
pub(crate) const H: usize = 36;
pub(crate) const STEP: f64 = 0.25;

/// Every 0.25 s of the video as a 64x36 grey picture, from one FFmpeg pass.
pub fn grey_frames(ff: &Ffmpeg, video: &Path) -> Result<Vec<Vec<u8>>, String> {
    let o = ff
        .command()
        .args(["-hide_banner", "-nostdin", "-v", "error"])
        .args(crate::media_gate::input(video)?)
        .args(["-an", "-vf", &format!("fps=4,scale={W}:{H},format=gray")])
        .args(["-f", "rawvideo", "-"])
        .output()
        .map_err(|e| format!("cannot start FFmpeg: {e}"))?;
    Ok(o.stdout
        .as_chunks::<{ W * H }>()
        .0
        .iter()
        .map(|c| c.to_vec())
        .collect())
}

/// Mean difference (0 to 1) of `a` and `b` when `b` is read `dx`, `dy` pixels further on, over the part both hold.
pub(crate) fn diff(a: &[u8], b: &[u8], dx: i32, dy: i32) -> f64 {
    let (mut s, mut n) = (0u64, 0u64);
    for y in 0..H as i32 {
        let y2 = y + dy;
        if !(0..H as i32).contains(&y2) {
            continue;
        }
        for x in 0..W as i32 {
            let x2 = x + dx;
            if !(0..W as i32).contains(&x2) {
                continue;
            }
            let (p, q) = (
                a[y as usize * W + x as usize],
                b[y2 as usize * W + x2 as usize],
            );
            s += u64::from(p.abs_diff(q));
            n += 1;
        }
    }
    s as f64 / n.max(1) as f64 / 255.0
}

/// How far the picture moved from `a` to `b`, in pixels of the 64x36 frame (right and down are positive), or (0, 0)
/// when no shift fits clearly better than none.
pub(crate) fn shift(a: &[u8], b: &[u8]) -> (i32, i32) {
    let still = diff(a, b, 0, 0);
    let mut best = (0, 0, still);
    for dy in -4..=4 {
        for dx in -6..=6 {
            let d = diff(a, b, dx, dy);
            if d < best.2 {
                best = (dx, dy, d);
            }
        }
    }
    // ponytail: a whole-frame shift only; a zoom or a subject that moves alone reads as `moving`.
    if still > 0.004 && best.2 < still * 0.8 {
        (best.0, best.1)
    } else {
        (0, 0)
    }
}

/// The measured camera of the shot from `start` to `end`: `change` (mean frame difference, 0 to 1), `shift` (share of
/// the frame width and height the picture moves per second, right and down positive) and `camera`.
pub fn motion(frames: &[Vec<u8>], start: f64, end: f64) -> Value {
    // Frames at least 0.1 s inside the shot, so the cut itself is not measured.
    let at: Vec<&Vec<u8>> = frames
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            let t = *i as f64 * STEP;
            t >= start + 0.1 && t <= end - 0.1
        })
        .map(|(_, f)| f)
        .collect();
    let pairs = at.len().saturating_sub(1);
    if pairs == 0 {
        return json!({"change": null, "shift": null, "camera": "unknown"});
    }
    let (mut change, mut sx, mut sy) = (0.0, 0.0, 0.0);
    for w in at.windows(2) {
        change += diff(w[0], w[1], 0, 0);
        let (dx, dy) = shift(w[0], w[1]);
        sx += f64::from(dx);
        sy += f64::from(dy);
    }
    let secs = pairs as f64 * STEP;
    let (sx, sy) = (sx / W as f64 / secs, sy / H as f64 / secs);
    let change = change / pairs as f64;
    // The camera turns against the way the picture moves: the picture moves left when the camera pans right.
    let camera = if sx.abs().max(sy.abs()) >= 0.03 {
        match (sx.abs() >= sy.abs(), sx < 0.0, sy > 0.0) {
            (true, true, _) => "pan_right",
            (true, false, _) => "pan_left",
            (false, _, true) => "tilt_up",
            (false, _, false) => "tilt_down",
        }
    } else if change > 0.03 {
        "moving"
    } else {
        "still"
    };
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    json!({"change": r(change), "shift": [r(sx), r(sy)], "camera": camera})
}

/// One vision request for a batch of key frames: (start, end, measured camera, JPEG).
pub fn request(model: &str, batch: &[(f64, f64, String, Vec<u8>)]) -> Value {
    use base64::Engine as _;
    let mut content = vec![];
    for (i, (s, e, cam, jpg)) in batch.iter().enumerate() {
        content.push(json!({"type": "text", "text": format!(
            "Shot {}: {s:.1} to {e:.1} s, measured camera: {cam}.", i + 1)}));
        content.push(json!({"type": "image_url", "image_url": {"url": format!(
            "data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpg))}}));
    }
    content.push(json!({"type": "text", "text": format!(
        "These {} frames are the key frames of shots of one video, in time order. For each shot reply with: `type`: \
         `avatar` (a person talks to the camera), `screen` (a screen recording or an app or web page), `broll` \
         (footage of a place, people or things), `product` (one object shown on its own), `text` (a card that is mostly \
         text) or `mixed` (two of these in one frame, such as a person over a screen). `what`: what is in the shot, at \
         most 20 words. `camera`: the framing and the move. `light`: the light, at most 10 words. `prompt`: a prompt of \
         15 to 40 words that makes the same kind of shot again: subject type, action, framing, camera, light and style. \
         Describe only what the frame shows. Name no real person, brand or place, and quote no text from the frame. \
         Reply with JSON only.",
        batch.len()
    )}));
    let item = json!({"type": "object", "properties": {
        "type": {"type": "string", "enum": TYPES},
        "what": {"type": "string"}, "camera": {"type": "string"},
        "light": {"type": "string"}, "prompt": {"type": "string"}},
        "required": ["type", "what", "camera", "light", "prompt"]});
    json!({
        "model": model,
        "temperature": 0,
        "max_tokens": 200 + 160 * batch.len(),
        "messages": [{"role": "user", "content": content}],
        "response_format": {"type": "json_schema", "json_schema": {"name": "shots", "schema": {
            "type": "object",
            "properties": {"shots": {"type": "array", "items": item, "minItems": batch.len(), "maxItems": batch.len()}},
            "required": ["shots"]
        }}},
        "chat_template_kwargs": {"enable_thinking": false}
    })
}

/// The reply for `n` shots: one object per shot, a known type and a prompt each. Long text is cut, so a chatty model
/// cannot fill the result.
pub fn parse(text: &str, n: usize) -> Result<Vec<Value>, String> {
    // The first whole JSON object: a thinking part with braces before it is passed over.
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
        .map(|(i, s)| {
            let kind = s["type"].as_str().unwrap_or("");
            if !TYPES.contains(&kind) {
                return Err(format!("shot {}: `{kind}` is not a known type", i + 1));
            }
            let prompt = cut(&s["prompt"], 400);
            if prompt.is_empty() {
                return Err(format!("shot {}: no prompt", i + 1));
            }
            Ok(json!({"type": kind, "what": cut(&s["what"], 200), "camera_seen": cut(&s["camera"], 120),
                "light": cut(&s["light"], 120), "prompt": prompt}))
        })
        .collect()
}

/// Ask for one batch; a reply that fails or cannot be read is asked once more.
fn see(url: &str, body: &Value, n: usize) -> Result<Vec<Value>, String> {
    let once = || {
        crate::judge::ask(url, body)
            .map_err(|e| e.1)
            .and_then(|t| parse(&t, n))
    };
    once().or_else(|_| once())
}

/// Every shot: times, key frame, measured motion and, when a vision service is set, what it saw. With the findings and
/// the number of requests sent.
pub fn read(
    ff: &Ffmpeg,
    video: &Path,
    shots: &[(f64, f64)],
    dir: &Path,
) -> (Vec<Value>, Vec<Value>, usize) {
    let mut findings = vec![];
    let mut warn = |detail: String, fix: &str| {
        findings.push(json!({"gate": "shots", "status": "warn", "detail": detail, "fix": fix}));
    };
    let grey = grey_frames(ff, video).unwrap_or_else(|e| {
        warn(
            format!("no motion measure: {e}"),
            "Check the video with `scriptvox check`.",
        );
        vec![]
    });
    let _ = std::fs::create_dir_all(dir);
    let r = |x: f64| (x * 100.0).round() / 100.0;
    let mut list: Vec<Value> = vec![];
    let mut jpgs: Vec<Option<Vec<u8>>> = vec![];
    for (i, &(s, e)) in shots.iter().enumerate() {
        let f = dir.join(format!("shot{:02}.jpg", i + 1));
        // A third of the way in: past a crossfade.
        let jpg = crate::judge::grab(ff, video, s + (e - s) / 3.0, 512, &f).ok();
        let m = motion(&grey, s, e);
        list.push(
            json!({"shot": i + 1, "start": r(s), "end": r(e), "seconds": r(e - s),
            "frame": jpg.as_ref().map(|_| std::path::absolute(&f).unwrap_or(f.clone())),
            "motion": m}),
        );
        jpgs.push(jpg);
    }
    let url = match crate::judge::need_vision() {
        Ok(u) => u,
        Err((_, why)) => {
            warn(
                format!("shot types and prompts need a vision service: {why}"),
                "Set it, then run again; or look at each shot's `frame` and write the prompts yourself.",
            );
            return (list, findings, 0);
        }
    };
    let model = crate::judge::vision_model();
    let mut sent = 0;
    let seen_max = MAX_CALLS * BATCH;
    for (c, idx) in (0..shots.len().min(seen_max))
        .collect::<Vec<_>>()
        .chunks(BATCH)
        .enumerate()
    {
        let batch: Vec<(f64, f64, String, Vec<u8>)> = idx
            .iter()
            .filter_map(|&i| {
                let cam = list[i]["motion"]["camera"]
                    .as_str()
                    .unwrap_or("unknown")
                    .to_string();
                Some((shots[i].0, shots[i].1, cam, jpgs[i].clone()?))
            })
            .collect();
        if batch.len() != idx.len() {
            warn(
                format!("request {}: a key frame is missing, not sent", c + 1),
                "Check the video with `scriptvox check`.",
            );
            continue;
        }
        sent += 1;
        match see(&url, &request(&model, &batch), batch.len()) {
            Ok(seen) => {
                for (&i, s) in idx.iter().zip(seen) {
                    for (k, v) in s.as_object().unwrap() {
                        list[i][k] = v.clone();
                    }
                }
            }
            Err(e) => warn(
                format!(
                    "shots {} to {}: the vision service gave no usable answer, asked twice: {e}",
                    idx[0] + 1,
                    idx[idx.len() - 1] + 1
                ),
                "Run again, or set SCRIPTVOX_VISION_MODEL to a model that reads several pictures.",
            ),
        }
    }
    if shots.len() > seen_max {
        warn(
            format!(
                "{} shots: only the first {seen_max} were sent ({MAX_CALLS} requests)",
                shots.len()
            ),
            "Cut the video in parts with `scriptvox edit --from --to` and read each part.",
        );
    }
    (list, findings, sent)
}

/// The brief scene of one shot: its length (the words said in it, or `seconds`), and its picture by type.
pub fn scene(shot: &Value, words: &[&str]) -> Value {
    let mut sc = if words.is_empty() {
        json!({"seconds": shot["seconds"].as_f64().unwrap_or(1.0).clamp(0.2, 600.0)})
    } else {
        json!({"script": words.join(" ")})
    };
    let prompt = shot["prompt"].as_str().unwrap_or("");
    let what = shot["what"].as_str().unwrap_or("");
    let pan = shot["motion"]["camera"]
        .as_str()
        .filter(|c| c.starts_with("pan_"));
    let gen = |still: bool, sc: &mut Value| {
        sc["generate"] = if still {
            json!({"prompt": prompt, "still": true})
        } else {
            json!({"prompt": prompt})
        };
        if let Some(p) = pan {
            sc["camera"] = json!(p);
        }
    };
    match shot["type"].as_str() {
        Some("product") => gen(true, &mut sc),
        Some("broll") | Some("mixed") => gen(false, &mut sc),
        Some("avatar") => {
            gen(false, &mut sc);
            sc["note"] = json!("A person talks to the camera. Use your own clip as `media`, or keep this clip and give it a voice with `scriptvox edit --lipsync`.");
        }
        Some("screen") => {
            sc["note"] = json!(format!("A screen recording ({what}). No generator can make your screen: record it and set `media` to the file, or for a web page run `scriptvox capture <https address> --out <new folder> --scroll 6`."));
        }
        Some("text") => {
            sc["card"] = json!({"kind": "title", "text": "Your title"});
            sc["note"] = json!(format!(
                "A text card in the reference ({what}). Write your own words in `card.text`."
            ));
        }
        _ => {
            sc["note"] = json!("Not seen by a vision service: give this scene a picture (`generate`, `stock`, `media` or `card`).");
        }
    }
    sc
}

/// The per-shot brief: one scene per shot, cut on the same shots.
pub fn brief(
    (w, h): (u64, u64),
    real_fps: f64,
    shots: &[Value],
    said: &[crate::like::Said],
) -> Value {
    let scenes: Vec<Value> = shots
        .iter()
        .map(|s| {
            let (a, b) = (
                s["start"].as_f64().unwrap_or(0.0),
                s["end"].as_f64().unwrap_or(0.0),
            );
            let words: Vec<&str> = said
                .iter()
                .filter(|x| x.at >= a && x.at < b)
                .map(|x| x.text.as_str())
                .collect();
            scene(s, &words)
        })
        .collect();
    json!({
        "aspect": crate::like::aspect(w, h),
        "fps": crate::like::fps(real_fps),
        "transition": "cut",
        "scenes": scenes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame with a soft pattern, moved `dx` pixels right.
    fn frame(dx: i32) -> Vec<u8> {
        let mut f = vec![0u8; W * H];
        for y in 0..H {
            for x in 0..W {
                let u = x as i32 - dx;
                f[y * W + x] = ((u * 7 + (y as i32) * 3).rem_euclid(97) * 2) as u8;
            }
        }
        f
    }

    #[test]
    fn a_picture_that_moves_left_is_a_pan_right() {
        // 2 px left every 0.25 s: 8 px a second, an eighth of the frame.
        let frames: Vec<Vec<u8>> = (0..12).map(|i| frame(-2 * i)).collect();
        let m = motion(&frames, 0.0, 3.0);
        assert_eq!(m["camera"], "pan_right", "{m}");
        assert!(
            (m["shift"][0].as_f64().unwrap() + 0.125).abs() < 0.01,
            "{m}"
        );
        let still: Vec<Vec<u8>> = (0..12).map(|_| frame(0)).collect();
        assert_eq!(motion(&still, 0.0, 3.0)["camera"], "still");
        assert_eq!(motion(&still, 0.0, 0.2)["camera"], "unknown");
    }

    #[test]
    fn a_reply_needs_one_known_type_and_a_prompt_per_shot() {
        let ok = r#"{"shots":[{"type":"screen","what":"a code editor","camera":"static","light":"flat","prompt":"a code editor"},
            {"type":"avatar","what":"a man talks","camera":"close up","light":"soft","prompt":"a man talks to the camera"}]}"#;
        let v = parse(&format!("```json\n{ok}\n```"), 2).unwrap();
        assert_eq!(v[1]["type"], "avatar");
        assert!(parse(ok, 3).unwrap_err().contains("not 3"));
        assert!(parse(&ok.replace("\"screen\"", "\"cartoon\""), 2)
            .unwrap_err()
            .contains("cartoon"));
        assert!(parse(
            &ok.replace("\"prompt\":\"a code editor\"", "\"prompt\":\"\""),
            2
        )
        .is_err());
        assert_eq!(calls(4), 1);
        assert_eq!(calls(7), 2);
        assert_eq!(calls(500), MAX_CALLS);
    }

    #[test]
    fn each_type_gets_its_scene() {
        let shot = |t: &str| json!({"type": t, "seconds": 2.5, "prompt": "p", "what": "w", "motion": {"camera": "pan_left"}});
        assert_eq!(scene(&shot("product"), &[])["generate"]["still"], true);
        assert_eq!(scene(&shot("broll"), &[])["camera"], "pan_left");
        assert!(scene(&shot("screen"), &[])["generate"].is_null());
        assert!(scene(&shot("screen"), &[])["note"]
            .as_str()
            .unwrap()
            .contains("capture"));
        assert_eq!(scene(&shot("text"), &[])["card"]["kind"], "title");
        assert_eq!(scene(&shot("avatar"), &["Hi."])["script"], "Hi.");
        assert_eq!(
            scene(&json!({"seconds": 1.2, "motion": {}}), &[])["seconds"],
            1.2
        );
    }
}
