//! `analyze <video> --like <brief> --style` (docs/specs/like-style.md): the look, the captions, the cards and the role
//! of each part of a reference video, read from frames by the user's vision service, and a starter brief with the
//! matching fields. The model answers with words from fixed lists; the code builds the fields and checks each one with
//! the brief's own rules. Idea from OpenMontage's reference-video analysis (style and roles); our own design and code.

use serde_json::{json, Value};
use std::path::Path;

pub const LOOKS: [&str; 8] = [
    "natural", "warm", "cool", "film", "punchy", "mono", "sketch", "lineart",
];
pub const ROLES: [&str; 5] = ["hook", "explain", "proof", "call_to_action", "broll"];
/// Card kinds a frame may show. `title`, `list`, `steps` and `diagram` become cards; the others a title and a note.
pub const CARDS: [&str; 11] = [
    "none",
    "title",
    "list",
    "steps",
    "diagram",
    "stat",
    "quote",
    "chart",
    "lower_third",
    "table",
    "other",
];
const CAPTIONS: [&str; 4] = ["pop", "karaoke", "reveal", "none"];
const AT: [&str; 3] = ["bottom", "middle", "top"];
const SIZES: [&str; 3] = ["small", "normal", "large"];
const CASES: [&str; 3] = ["upper", "lower", "mixed"];
/// Frames sent: one per 2.5 s, 2 to 8.
const MAX_FRAMES: usize = 8;

/// What one frame shows.
#[derive(Clone, PartialEq, Debug)]
pub struct Part {
    pub role: String,
    pub card: String,
    /// `plain` (a flat or gradient background with text or graphics) or `footage`.
    pub picture: String,
    pub prompt: String,
}

/// The style answer, every word checked.
#[derive(Debug)]
pub struct Style {
    pub subject: String,
    pub look: String,
    pub light: String,
    pub background: Vec<String>,
    pub captions: String,
    pub caption_at: String,
    pub caption_size: String,
    pub caption_box: bool,
    pub caption_case: String,
    pub accent: Option<String>,
    pub parts: Vec<Part>,
}

/// The times of the frames for a video of `total` seconds: the middles of equal parts.
pub fn times(total: f64) -> Vec<f64> {
    let n = ((total / 2.5).ceil() as usize).clamp(2, MAX_FRAMES);
    (0..n)
        .map(|i| (i as f64 + 0.5) * total / n as f64)
        .collect()
}

/// The one vision request.
pub fn request(model: &str, at: &[f64], frames: &[Vec<u8>]) -> Value {
    use base64::Engine as _;
    let mut content = vec![];
    for (i, (t, jpg)) in at.iter().zip(frames).enumerate() {
        content.push(json!({"type": "text", "text": format!("Frame {} at {t:.1} s:", i + 1)}));
        content.push(json!({"type": "image_url", "image_url": {"url": format!(
            "data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpg))}}));
    }
    content.push(json!({"type": "text", "text": format!(
        "These {n} frames come from one short video, in time order. We want a new video in the same style. Reply with \
         JSON only. `subject`: what the video is about, at most 12 words, no names. `look`: the colour grade, one of \
         {looks}. `light`: the light, at most 10 words. `background`: when the frames show a plain or gradient \
         background (no camera footage), its 2 main colours as #RRGGBB, else an empty list. `captions`: the spoken-word \
         captions: `pop` (1 to 3 big words at a time), `karaoke` (one or two lines, the spoken word lit), `reveal` (lines \
         with no box) or `none`. `caption_at`: where they sit, bottom, middle (lower middle of the frame) or top. \
         `caption_size`: small, normal or large. `caption_box`: true when a dark box is behind the caption words. \
         `caption_case`: upper, lower or mixed. `accent`: the colour of the lit or highlighted caption word as #RRGGBB, \
         or an empty string. `frames`: for each frame, in order: `role` (hook: the opening that grabs; explain; proof: a \
         number, a result or an example; call_to_action; broll: a picture with no point of its own), `card` (any text or \
         graphic other than the captions of the spoken words, such as a short headline in a box in the upper half: \
         none, title, list, steps, diagram (boxes with arrows), stat, quote, chart, lower_third, table or other), `picture` (plain or footage) and `prompt` (for footage: a video prompt of 15 to 30 words for \
         the same kind of shot; for plain: an empty string). Name no real person, brand or place, and quote no text.",
        n = frames.len(),
        looks = LOOKS.join(", ")
    )}));
    let word = |list: &[&str]| json!({"type": "string", "enum": list});
    let hex = json!({"type": "string"});
    json!({
        "model": model,
        "temperature": 0,
        "max_tokens": 500 + 90 * frames.len(),
        "messages": [{"role": "user", "content": content}],
        "response_format": {"type": "json_schema", "json_schema": {"name": "style", "schema": {
            "type": "object",
            "properties": {
                "subject": {"type": "string"}, "look": word(&LOOKS), "light": {"type": "string"},
                "background": {"type": "array", "items": hex, "maxItems": 3},
                "captions": word(&CAPTIONS), "caption_at": word(&AT), "caption_size": word(&SIZES),
                "caption_box": {"type": "boolean"}, "caption_case": word(&CASES), "accent": hex,
                "frames": {"type": "array", "minItems": frames.len(), "maxItems": frames.len(), "items": {
                    "type": "object",
                    "properties": {"role": word(&ROLES), "card": word(&CARDS),
                        "picture": word(&["plain", "footage"]), "prompt": {"type": "string"}},
                    "required": ["role", "card", "picture", "prompt"]}}
            },
            "required": ["subject", "look", "light", "background", "captions", "caption_at", "caption_size",
                "caption_box", "caption_case", "accent", "frames"]
        }}},
        "chat_template_kwargs": {"enable_thinking": false}
    })
}

fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// The answer for `n` frames. A word outside its list, a wrong frame count or a colour that is not #RRGGBB is an
/// error (the request is asked once more). Text before the JSON (a thinking part) is allowed.
pub fn parse(text: &str, n: usize) -> Result<Style, String> {
    let v = crate::text_rows::first_json(text).ok_or("the reply holds no JSON object")?;
    let cut = |k: &str, max: usize| -> String {
        v[k].as_str()
            .unwrap_or("")
            .trim()
            .chars()
            .take(max)
            .collect()
    };
    let one = |x: &Value, k: &str, list: &[&str]| -> Result<String, String> {
        let w = x[k].as_str().unwrap_or("");
        if list.contains(&w) {
            Ok(w.to_string())
        } else {
            Err(format!("`{k}` is `{w}`, not one of {}", list.join(", ")))
        }
    };
    let frames = v["frames"]
        .as_array()
        .ok_or("the reply has no `frames` list")?;
    if frames.len() != n {
        return Err(format!("the reply has {} frames, not {n}", frames.len()));
    }
    let mut parts = vec![];
    for (i, f) in frames.iter().enumerate() {
        let at = |e: String| format!("frame {}: {e}", i + 1);
        let picture = one(f, "picture", &["plain", "footage"]).map_err(at)?;
        parts.push(Part {
            role: one(f, "role", &ROLES).map_err(at)?,
            card: one(f, "card", &CARDS).map_err(at)?,
            prompt: if picture == "footage" {
                f["prompt"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .chars()
                    .take(400)
                    .collect()
            } else {
                String::new()
            },
            picture,
        });
    }
    let background: Vec<String> = v["background"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| c.as_str())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if let Some(c) = background.iter().find(|c| !is_hex(c)) {
        return Err(format!("background colour `{c}` is not #RRGGBB"));
    }
    let accent = cut("accent", 7);
    if !accent.is_empty() && !is_hex(&accent) {
        return Err(format!("accent `{accent}` is not #RRGGBB"));
    }
    Ok(Style {
        subject: cut("subject", 120),
        look: one(&v, "look", &LOOKS)?,
        light: cut("light", 100),
        background,
        captions: one(&v, "captions", &CAPTIONS)?,
        caption_at: one(&v, "caption_at", &AT)?,
        caption_size: one(&v, "caption_size", &SIZES)?,
        caption_box: v["caption_box"]
            .as_bool()
            .ok_or("`caption_box` is not true or false")?,
        caption_case: one(&v, "caption_case", &CASES)?,
        accent: (!accent.is_empty()).then_some(accent),
        parts,
    })
}

/// Scene spans: frames in a row with the same role, card and picture are one scene. A frame owns the time from the
/// middle between it and the frame before to the middle between it and the next.
pub fn spans(at: &[f64], total: f64, parts: &[Part]) -> Vec<(f64, f64, usize)> {
    let mut out: Vec<(f64, f64, usize)> = vec![];
    for (i, p) in parts.iter().enumerate() {
        let start = if i == 0 {
            0.0
        } else {
            (at[i - 1] + at[i]) / 2.0
        };
        let end = if i + 1 == at.len() {
            total
        } else {
            (at[i] + at[i + 1]) / 2.0
        };
        match out.last_mut() {
            Some(l)
                if parts[l.2]
                    == Part {
                        prompt: parts[l.2].prompt.clone(),
                        ..p.clone()
                    } =>
            {
                l.1 = end
            }
            _ => out.push((start, end, i)),
        }
    }
    out
}

/// A card of the kind seen, with words to replace. Kinds with no simple form become a title.
pub fn card(kind: &str, words: &[String]) -> Option<Value> {
    let w = |i: usize, d: &str| words.get(i).cloned().unwrap_or_else(|| d.to_string());
    match kind {
        "none" => None,
        "list" | "steps" => {
            let items: Vec<String> = if words.len() >= 2 {
                words.iter().take(5).cloned().collect()
            } else {
                vec!["Point one".into(), "Point two".into(), "Point three".into()]
            };
            Some(json!({"kind": kind, "items": items}))
        }
        "diagram" => {
            let nodes: Vec<String> = if words.len() >= 2 {
                words.iter().take(4).cloned().collect()
            } else {
                vec!["Start".into(), "Middle".into(), "End".into()]
            };
            let edges: Vec<Value> = nodes.windows(2).map(|p| json!([p[0], p[1]])).collect();
            Some(json!({"kind": "diagram", "nodes": nodes, "edges": edges}))
        }
        _ => Some(json!({"kind": "title", "text": w(0, "Your title")})),
    }
}

/// The starter brief: the measured shape, one scene per span, and the style fields that pass the brief's own checks.
/// Returns the brief and the fields dropped, with why.
pub fn brief(
    (w, h): (u64, u64),
    real_fps: f64,
    total: f64,
    spans: &[(f64, f64, usize)],
    said: &[crate::like::Said],
    s: &Style,
    check: &Path,
) -> Result<(Value, Vec<String>), String> {
    let scenes: Vec<Value> = spans
        .iter()
        .map(|&(a, b, i)| {
            let p = &s.parts[i];
            let words: Vec<&str> =
                said.iter().filter(|x| x.at >= a && x.at < b).map(|x| x.text.as_str()).collect();
            let mut sc = if words.is_empty() {
                json!({"script": format!("Write about {} words for this scene.", ((b - a) * 2.5).round().max(3.0))})
            } else {
                json!({"script": words.join(" ")})
            };
            if p.picture == "footage" && !p.prompt.is_empty() {
                sc["generate"] = json!({"prompt": p.prompt});
            }
            if let Some(c) = card(&p.card, &[]) {
                sc["card"] = c;
            }
            let shown = if p.card == "none" { String::new() } else { format!(" The reference shows a {} card here.", p.card) };
            sc["note"] = json!(format!("Role: {}.{shown} Write your own words.", p.role));
            sc
        })
        .collect();
    let mut v = json!({
        "aspect": crate::like::aspect(w, h),
        "fps": crate::like::fps(real_fps),
        "duration": (total * 10.0).round() / 10.0,
        "transition": if total / spans.len().max(1) as f64 >= 3.0 { "fade" } else { "cut" },
        "scenes": scenes,
    });
    let loads = |v: &Value| -> Result<(), String> {
        std::fs::write(check, v.to_string()).map_err(|e| format!("{}: {e}", check.display()))?;
        crate::brief::Brief::load(check).map(|_| ())
    };
    loads(&v)?;
    // Each style field is kept only when the brief still loads with it; `caption_at` last, because a hook or a card
    // takes the middle and the top.
    let mut fields: Vec<(&str, Value)> = vec![];
    if s.look != "natural" {
        fields.push(("look", json!(s.look)));
    }
    if s.background.len() >= 2 {
        fields.push(("background", json!(s.background.join(","))));
    }
    if s.captions != "none" {
        fields.push(("captions", json!(s.captions)));
    }
    if s.caption_size != "normal" {
        fields.push(("caption_size", json!(s.caption_size)));
    }
    if !s.caption_box {
        fields.push(("caption_box", json!(0.0)));
    }
    if s.caption_case != "mixed" {
        fields.push(("caption_case", json!(s.caption_case)));
    }
    if let Some(a) = &s.accent {
        fields.push(("accent", json!(a)));
    }
    if s.caption_at != "bottom" {
        fields.push(("caption_at", json!(s.caption_at)));
    }
    let mut dropped = vec![];
    for (k, x) in fields {
        let mut t = v.clone();
        t[k] = x.clone();
        match loads(&t) {
            Ok(()) => v = t,
            Err(e) => dropped.push(format!("{k} {x}: {e}")),
        }
    }
    loads(&v)?;
    Ok((v, dropped))
}

/// Caption size and case measured from frames, with no model (spec: "Measured, not guessed").
#[derive(Debug, Default, PartialEq)]
pub struct Measured {
    /// small, normal or large: the nearest of the sizes the renderer draws.
    pub size: Option<&'static str>,
    /// The size as a percent of normal, for the kind of captions below.
    pub size_pct: Option<u32>,
    /// `upper`, or `mixed` for text that is not all capitals: shape cannot tell lower from mixed.
    pub case: Option<&'static str>,
    /// `pop` (one short line in every frame) or `lines` (two lines, or a wide line, in some frame).
    pub kind: Option<&'static str>,
    /// A dark box was found behind the caption words.
    pub boxed: bool,
    /// Frames with a caption line.
    pub frames: usize,
}

/// One line of caption ink in a frame (rows and columns in px).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    top: usize,
    bottom: usize,
    x0: usize,
    x1: usize,
    /// The first and last rows of the dense band: the x-height of lower case, the cap height of capitals.
    band: (usize, usize),
    /// The dark box behind it: its first and last rows.
    boxed: Option<(usize, usize)>,
}

/// The light of the letters: the captions are white, with the lit word in the accent.
const INK: u32 = 150;

fn luma(px: &[u8], w: usize, x: usize, y: usize) -> u32 {
    let i = (y * w + x) * 3;
    (299 * px[i] as u32 + 587 * px[i + 1] as u32 + 114 * px[i + 2] as u32) / 1000
}

fn row_median(px: &[u8], w: usize, y: usize, (x0, x1): (usize, usize)) -> u32 {
    let mut v: Vec<u32> = (x0..=x1).map(|x| luma(px, w, x, y)).collect();
    v.sort_unstable();
    v[v.len() / 2]
}

/// The rows where the captions sit for `caption_at`, from `make::caption_pages` and `make.rs` (bottom: 19 percent
/// margin on a tall frame, 9 on a wide one; middle: the bottom at 62 percent; top: from 12 percent), with room for
/// three lines of large captions.
fn zone(w: usize, h: usize, at: &str) -> (usize, usize) {
    let s = w.min(h);
    let (room, pad) = (s * 45 / 100, s * 8 / 100);
    match at {
        "top" => {
            let e = h * 12 / 100;
            (e.saturating_sub(pad), (e + room).min(h))
        }
        _ => {
            let e = if at == "middle" {
                h * 62 / 100
            } else if h > w {
                h - h * 19 / 100
            } else {
                h - h * 9 / 100
            };
            (e.saturating_sub(room), (e + pad).min(h))
        }
    }
}

/// The caption lines in one RGB frame: runs of rows with bright ink in the caption zone.
fn lines(px: &[u8], w: usize, h: usize, at: &str) -> Vec<Line> {
    let (y0, y1) = zone(w, h, at);
    let need = (w / 200).max(2);
    let mut out: Vec<(Line, Vec<usize>)> = vec![];
    for y in y0..y1 {
        let xs: Vec<usize> = (0..w).filter(|&x| luma(px, w, x, y) >= INK).collect();
        // Light over most of the row is a light picture, not letters.
        if xs.len() < need || xs.len() * 10 > w * 6 {
            continue;
        }
        let (a, b) = (xs[0], xs[xs.len() - 1]);
        match out.last_mut() {
            // A gap of 2 rows or less is inside a line (the dot of an i).
            Some((l, p)) if y - l.bottom <= 3 => {
                p.extend(std::iter::repeat_n(0, y - l.bottom - 1));
                p.push(xs.len());
                l.bottom = y;
                l.x0 = l.x0.min(a);
                l.x1 = l.x1.max(b);
            }
            _ => out.push((
                Line {
                    top: y,
                    bottom: y,
                    x0: a,
                    x1: b,
                    band: (y, y),
                    boxed: None,
                },
                vec![xs.len()],
            )),
        }
    }
    out.into_iter()
        .filter(|(l, _)| l.bottom - l.top >= w.min(h) / 60)
        .map(|(mut l, p)| {
            // The dense band: rows with at least 40 percent of the most ink. Ascenders and descenders are thin.
            let most = *p.iter().max().unwrap_or(&1);
            let dense: Vec<usize> = (0..p.len()).filter(|&i| p[i] * 10 >= most * 4).collect();
            l.band = (l.top + dense[0], l.top + dense[dense.len() - 1]);
            l.boxed = find_box(px, w, h, &l);
            l
        })
        .collect()
}

/// The dark box around a line: from the rows just outside the ink, out to where the picture is much lighter. A box
/// that is not about 2.7 times the height from the top of the ink to the baseline is not taken.
fn find_box(px: &[u8], w: usize, h: usize, l: &Line) -> Option<(usize, usize)> {
    let cols = (l.x0, l.x1);
    let tall = l.band.1 + 1 - l.top;
    let reach = tall * 2;
    let edge = |from: usize, up: bool| -> Option<usize> {
        let inside = row_median(px, w, from, cols);
        (1..=reach).find_map(|d| {
            let y = if up { from.checked_sub(d)? } else { from + d };
            (y < h && row_median(px, w, y, cols) > inside * 3 / 2 + 6).then_some(y)
        })
    };
    let top = edge(l.top.checked_sub(2)?, true)? + 1;
    let bottom = edge((l.bottom + 2).min(h - 1), false)? - 1;
    let r = (bottom + 1 - top) as f64 / tall as f64;
    (2.2..=3.2).contains(&r).then_some((top, bottom))
}

/// Upper median: pop captions grow from 85 percent in their first 120 ms, so a few frames read small.
fn upper(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() * 3 / 4).copied()
}

/// Caption size and case from RGB frames (`w` by `h`). `at` is where the captions sit (the model's word, else
/// bottom); `model` the model's caption kind, used only to tell `reveal` from `karaoke` when there is no box.
///
/// Size: the renderer draws captions at 84 px on a 1080 px short side, times 27/20 for pop and 6/5 for reveal, then
/// times 4/5, 1 or 5/4 for small, normal and large (`make::caption_pages`, `captions::size_scale`). In px, a line is
/// the font size tall, and the box adds a sixth of it above and below (`captions::to_ass`, BorderStyle 4). So one
/// line's box is 4/3 of the size; two lines are the size apart (baseline to baseline); with no box, the ink from the
/// top of the capitals or ascenders to the baseline is about half of it. Case: capitals fill their whole height, so
/// the dense band reaches the top of the ink; lower case has a band at the x-height under thin ascenders.
pub fn measure(frames: &[(Vec<u8>, usize, usize)], at: &str, model: Option<&str>) -> Measured {
    let (mut sizes, mut boxed, mut many, mut seen) = (vec![], false, 0, 0);
    let (mut caps, mut cased) = (0, 0);
    let mut base = 0.0;
    for (px, w, h) in frames {
        let ls = lines(px, *w, *h, at);
        if ls.is_empty() {
            continue;
        }
        let est = match &ls[..] {
            [l] => match l.boxed {
                Some((a, b)) => {
                    boxed = true;
                    (b + 1 - a) as f64 * 3.0 / 4.0
                }
                None => (l.band.1 + 1 - l.top) as f64 * 2.0,
            },
            _ => {
                boxed |= ls.iter().any(|l| l.boxed.is_some());
                let pitch: Vec<f64> = ls
                    .windows(2)
                    .map(|p| (p[1].band.1 - p[0].band.1) as f64)
                    .collect();
                pitch.iter().sum::<f64>() / pitch.len() as f64
            }
        };
        // Normal karaoke in px for this frame. A size the renderer cannot draw (60 to 200 percent of it, pop and
        // large included) is not a caption: footage or a card.
        base = 84.0 * (*w).min(*h) as f64 / 1080.0;
        if !(0.6..=2.0).contains(&(est / base)) {
            continue;
        }
        seen += 1;
        let short = (*w).min(*h);
        if ls.len() > 1 || ls.iter().any(|l| (l.x1 - l.x0) * 100 > short * 64) {
            many += 1;
        }
        sizes.push(est);
        for l in &ls {
            cased += 1;
            // Capitals: the band starts within an eighth of the line's height from the top of the ink.
            if (l.band.0 - l.top) * 8 <= l.band.1 + 1 - l.top {
                caps += 1;
            }
        }
    }
    // At least 3 frames agree, and a quarter of them with two lines or a wide line is not pop (one card or one
    // long word does not change the kind).
    if seen < 3 {
        return Measured::default();
    }
    let Some(px) = upper(sizes) else {
        return Measured::default();
    };
    let many = many * 4 >= seen;
    let times = if !many {
        27.0 / 20.0
    } else if !boxed && model == Some("reveal") {
        6.0 / 5.0
    } else {
        1.0
    };
    let pct = px / base / times;
    Measured {
        size: Some(if pct < 0.894 {
            "small"
        } else if pct < 1.118 {
            "normal"
        } else {
            "large"
        }),
        size_pct: Some((pct * 100.0).round() as u32),
        case: Some(if caps * 10 >= cased * 9 {
            "upper"
        } else {
            "mixed"
        }),
        kind: Some(if many { "lines" } else { "pop" }),
        boxed,
        frames: seen,
    }
}

/// The measured fields win over the model's words. The caption kind follows the measure too, so the size is named
/// for the kind the brief gets: one short line in every frame is pop, two lines are karaoke (or the model's reveal).
pub fn apply(m: &Measured, s: &mut Style) {
    if let Some(x) = m.size {
        s.caption_size = x.into();
    }
    if let Some(x) = m.case {
        s.caption_case = x.into();
    }
    match (m.kind, s.captions.as_str()) {
        (Some("pop"), c) if c != "pop" => s.captions = "pop".into(),
        (Some("lines"), "pop" | "none") => s.captions = "karaoke".into(),
        _ => {}
    }
}

/// With no vision service: the style the frames give with no model (caption kind, size, case and box), one scene for
/// the whole video, and the fields still missing (agent-first eval 3 Dec night: no brief was written).
pub fn measured_only(m: &Measured) -> (Style, Vec<&'static str>) {
    let mut s = Style {
        subject: String::new(),
        look: "natural".into(),
        light: String::new(),
        background: vec![],
        captions: "none".into(),
        caption_at: "bottom".into(),
        caption_size: "normal".into(),
        caption_box: m.frames == 0 || m.boxed,
        caption_case: "mixed".into(),
        accent: None,
        parts: vec![Part {
            role: "explain".into(),
            card: "none".into(),
            picture: "plain".into(),
            prompt: String::new(),
        }],
    };
    apply(m, &mut s);
    let mut missing = vec![
        "subject",
        "look",
        "light",
        "background",
        "caption_at",
        "accent",
        "scenes",
    ];
    if m.size.is_none() {
        missing.extend(["captions", "caption_size", "caption_case", "caption_box"]);
    }
    (s, missing)
}

/// Frames to measure: 12 at the middles of equal parts, RGB, the short side 720 px (or less when the video is
/// smaller), so the three sizes are about 10 px apart. A frame FFmpeg cannot give is left out.
pub fn rgb_frames(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    video: &Path,
    total: f64,
    (w, h): (u64, u64),
    dir: &Path,
) -> Vec<(Vec<u8>, usize, usize)> {
    let k = (720.0 / w.min(h).max(1) as f64).min(1.0);
    let even = |x: u64| ((x as f64 * k / 2.0).round() as usize * 2).max(2);
    let (fw, fh) = (even(w), even(h));
    let out = dir.join("measure.rgb");
    let frames = (0..12)
        .filter_map(|i| {
            let t = format!("{:.3}", (i as f64 + 0.5) * total / 12.0);
            let a: Vec<String> = [
                "-ss",
                &t,
                "-i",
                &video.to_string_lossy(),
                "-frames:v",
                "1",
                "-vf",
                &format!("scale={fw}:{fh}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-y",
                &out.to_string_lossy(),
            ]
            .map(String::from)
            .to_vec();
            ff.run(Path::new("."), &a, None).ok()?;
            let px = std::fs::read(&out).ok()?;
            (px.len() == fw * fh * 3).then_some((px, fw, fh))
        })
        .collect();
    let _ = std::fs::remove_file(&out);
    frames
}

/// The measured fields in the envelope: what was found and how.
pub fn measured_report(m: &Measured) -> Value {
    json!({"caption_size": m.size, "caption_size_pct": m.size_pct, "caption_case": m.case,
        "kind": m.kind, "box": m.boxed, "frames": m.frames,
        "how": "from the frames, no model: the box or line height for the size; the shape of the letters for the \
                case, which tells capitals from the rest only (mixed means not all capitals)"})
}

/// What the style read gives in the envelope.
pub fn report(s: &Style, spans: &[(f64, f64, usize)]) -> Value {
    let r = |x: f64| (x * 100.0).round() / 100.0;
    json!({
        "subject": s.subject, "look": s.look, "light": s.light, "background": s.background,
        "captions": s.captions, "caption_at": s.caption_at, "caption_size": s.caption_size,
        "caption_box": s.caption_box, "caption_case": s.caption_case, "accent": s.accent,
        "scenes": spans.iter().map(|&(a, b, i)| json!({"start": r(a), "end": r(b), "role": s.parts[i].role,
            "card": s.parts[i].card, "picture": s.parts[i].picture})).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(frames: &str) -> String {
        format!(
            r##"Thinking {{about it}}. </think> {{"subject":"why cities need rain gardens","look":"natural","light":"soft even light",
            "background":["#1E4D2B","#3F6B2E"],"captions":"pop","caption_at":"middle","caption_size":"large","caption_box":true,
            "caption_case":"mixed","accent":"#F2E600","frames":[{frames}]}}"##
        )
    }
    const TWO: &str = r#"{"role":"hook","card":"title","picture":"plain","prompt":"x"},{"role":"proof","card":"list","picture":"plain","prompt":""}"#;

    #[test]
    fn a_reply_after_thinking_is_read_and_each_word_is_checked() {
        let s = parse(&answer(TWO), 2).unwrap();
        assert_eq!(s.parts[0].role, "hook");
        assert_eq!(s.parts[0].prompt, "", "a plain frame keeps no prompt");
        assert_eq!(s.accent.as_deref(), Some("#F2E600"));
        assert!(parse(&answer(TWO), 3).unwrap_err().contains("not 3"));
        assert!(parse(&answer(&TWO.replace("\"proof\"", "\"outro\"")), 2)
            .unwrap_err()
            .contains("outro"));
        assert!(parse(&answer(TWO).replace("#F2E600", "yellow"), 2)
            .unwrap_err()
            .contains("accent"));
        assert!(parse(&answer(TWO).replace("\"pop\"", "\"big\""), 2).is_err());
    }

    #[test]
    fn frames_in_a_row_that_match_are_one_scene() {
        let at = times(20.0);
        assert_eq!(at.len(), 8);
        let p = |role: &str, card: &str| Part {
            role: role.into(),
            card: card.into(),
            picture: "plain".into(),
            prompt: String::new(),
        };
        let parts = [
            p("hook", "title"),
            p("explain", "title"),
            p("explain", "title"),
            p("explain", "diagram"),
            p("explain", "diagram"),
            p("broll", "none"),
            p("proof", "list"),
            p("proof", "list"),
        ];
        let s = spans(&at, 20.0, &parts);
        assert_eq!(s.len(), 5);
        assert_eq!((s[0].0, s[4].1), (0.0, 20.0));
        assert_eq!(s[1], (2.5, 7.5, 1));
    }

    #[test]
    fn the_brief_loads_and_a_field_that_breaks_it_is_dropped() {
        let at = [2.5, 7.5];
        let s = parse(&answer(TWO), 2).unwrap();
        let sp = spans(&at, 10.0, &s.parts);
        let d = tempfile::tempdir().unwrap();
        let (v, dropped) = brief(
            (1080, 1920),
            30.0,
            10.0,
            &sp,
            &[],
            &s,
            &d.path().join("c.json"),
        )
        .unwrap();
        assert_eq!(v["accent"], "#F2E600");
        assert_eq!(v["background"], "#1E4D2B,#3F6B2E");
        assert_eq!(v["captions"], "pop");
        assert_eq!(v["caption_size"], "large");
        assert_eq!(v["scenes"][1]["card"]["kind"], "list");
        assert!(v["scenes"][0]["note"].as_str().unwrap().contains("hook"));
        // The cards take the middle: `caption_at` middle is refused by the brief, so it is dropped and said.
        assert!(v["caption_at"].is_null());
        assert!(
            dropped.iter().any(|x| x.starts_with("caption_at")),
            "{dropped:?}"
        );
        // A dark accent fails the contrast rule on the caption box.
        let dark = parse(&answer(TWO).replace("#F2E600", "#101010"), 2).unwrap();
        let (v, dropped) = brief(
            (1080, 1920),
            30.0,
            10.0,
            &sp,
            &[],
            &dark,
            &d.path().join("c.json"),
        )
        .unwrap();
        assert!(v["accent"].is_null());
        assert!(
            dropped.iter().any(|x| x.starts_with("accent")),
            "{dropped:?}"
        );
        // No cards and no box: `caption_at` middle stays, and the box is 0.
        let plain = parse(
            &answer(
                &TWO.replace("\"title\"", "\"none\"")
                    .replace("\"list\"", "\"none\""),
            )
            .replace("\"caption_box\":true", "\"caption_box\":false"),
            2,
        )
        .unwrap();
        let sp = spans(&at, 10.0, &plain.parts);
        let (v, dropped) = brief(
            (1080, 1920),
            30.0,
            10.0,
            &sp,
            &[],
            &plain,
            &d.path().join("c.json"),
        )
        .unwrap();
        assert_eq!(v["caption_at"], "middle", "{dropped:?}");
        assert_eq!(v["caption_box"], 0.0);
        assert!(dropped.is_empty(), "{dropped:?}");
        // Measured capitals go into the brief; the renderer draws them.
        let up = parse(&answer(TWO).replace("\"mixed\"", "\"upper\""), 2).unwrap();
        let (v, _) = brief(
            (1080, 1920),
            30.0,
            10.0,
            &sp,
            &[],
            &up,
            &d.path().join("c.json"),
        )
        .unwrap();
        assert_eq!(v["caption_case"], "upper");
        let w = [crate::captions::Word {
            text: "Rain".into(),
            start: 0.0,
            end: 0.5,
        }];
        assert_eq!(crate::captions::cased(&w, Some("upper"))[0].text, "RAIN");
        assert_eq!(crate::captions::cased(&w, Some("mixed"))[0].text, "Rain");
    }

    #[test]
    fn each_card_kind_has_a_form_the_brief_takes() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("b.json");
        for k in CARDS {
            let mut sc = json!({"script": "Rain falls on the city."});
            if let Some(c) = card(k, &[]) {
                sc["card"] = c;
            }
            std::fs::write(&f, json!({"scenes": [sc]}).to_string()).unwrap();
            crate::brief::Brief::load(&f).unwrap_or_else(|e| panic!("{k}: {e}"));
        }
        let c = card("diagram", &["Rain".into(), "Soil".into(), "Water".into()]).unwrap();
        assert_eq!(c["edges"], json!([["Rain", "Soil"], ["Soil", "Water"]]));
    }

    /// A 720 by 1280 frame of captions as the renderer draws them, at `size` px: each line's ink from half the size
    /// above the baseline, the box from 0.92 of the size above to 0.41 below, the last baseline 0.3 of the size over
    /// the 19 percent margin. Capitals are blocks of the full height; lower case blocks at 0.36 of the size with a
    /// thin ascender on every third.
    fn frame(
        size: f64,
        lines: usize,
        upper: bool,
        wide: bool,
        boxed: bool,
    ) -> (Vec<u8>, usize, usize) {
        let (w, h) = (720usize, 1280usize);
        let mut px: Vec<u8> = (0..w * h).flat_map(|_| [60u8, 90, 60]).collect();
        let (x0, x1) = if wide { (70, 650) } else { (250, 470) };
        let mut paint =
            |ys: std::ops::Range<f64>, xs: std::ops::Range<usize>, f: &dyn Fn(u8) -> u8| {
                for y in ys.start.round() as usize..ys.end.round() as usize {
                    for x in xs.clone() {
                        for c in 0..3 {
                            px[(y * w + x) * 3 + c] = f(px[(y * w + x) * 3 + c]);
                        }
                    }
                }
            };
        let last = 1037.0 - size * 0.3;
        for i in 0..lines {
            let b = last - (lines - 1 - i) as f64 * size;
            if boxed {
                paint(b - size * 0.92..b + size * 0.41, x0 - 20..x1 + 20, &|v| {
                    (v as u32 * 35 / 100) as u8
                });
            }
            for (k, x) in (x0..x1).step_by(12).enumerate() {
                let stem = !upper && k % 3 == 0;
                paint(b - size * 0.36..b, x..x + 7, &|_| 255);
                if upper || stem {
                    let wd = if upper { 7 } else { 3 };
                    paint(b - size * 0.5..b, x..x + wd, &|_| 255);
                }
            }
        }
        (px, w, h)
    }

    #[test]
    fn caption_size_and_case_are_measured_from_the_frames() {
        // 720 px short side: normal karaoke is 56 px, pop 27/20 of it.
        let m = measure(
            &vec![frame(56.0 * 1.35, 1, false, false, true); 4],
            "bottom",
            Some("karaoke"),
        );
        assert_eq!(
            (m.size, m.case, m.kind, m.boxed),
            (Some("normal"), Some("mixed"), Some("pop"), true),
            "{m:?}"
        );
        let m = measure(
            &vec![frame(56.0 * 1.25, 2, true, true, true); 4],
            "bottom",
            None,
        );
        assert_eq!(
            (m.size, m.case, m.kind),
            (Some("large"), Some("upper"), Some("lines")),
            "{m:?}"
        );
        // Pop normal is taller than karaoke large: one short line in every frame is pop, so it is not read as large.
        let m = measure(&vec![frame(70.0, 1, false, false, true); 4], "bottom", None);
        assert_eq!(m.size, Some("normal"), "{m:?}");
        let m = measure(&vec![frame(70.0, 2, false, true, true); 4], "bottom", None);
        assert_eq!(m.size, Some("large"), "{m:?}");
        // No box: the size from the ink, small karaoke.
        let m = measure(
            &vec![frame(56.0 * 0.8, 1, false, true, false); 4],
            "bottom",
            None,
        );
        assert_eq!((m.size, m.boxed), (Some("small"), false), "{m:?}");
        // A light picture is not letters; fewer than 3 frames is not enough.
        let mut light = frame(56.0, 0, false, true, true);
        light.0.fill(230);
        assert_eq!(
            measure(&vec![light; 4], "bottom", None),
            Measured::default()
        );
        assert_eq!(
            measure(&vec![frame(56.0, 2, false, true, true); 2], "bottom", None),
            Measured::default()
        );
        // One frame of two lines in 12 (a card, a long word) leaves pop as pop.
        let mut v = vec![frame(56.0 * 1.35, 1, false, false, true); 11];
        v.push(frame(56.0, 2, false, true, true));
        assert_eq!(measure(&v, "bottom", None).kind, Some("pop"));
        // The model said karaoke, large and lower; the measure says pop, normal, mixed, and the brief gets those.
        let mut s = parse(&answer(TWO), 2).unwrap();
        s.captions = "karaoke".into();
        s.caption_case = "lower".into();
        apply(&measure(&v, "bottom", None), &mut s);
        assert_eq!(
            (
                s.captions.as_str(),
                s.caption_size.as_str(),
                s.caption_case.as_str()
            ),
            ("pop", "normal", "mixed")
        );
        // No captions: nothing measured, so the model's words stay.
        assert_eq!(
            measure(&[frame(56.0, 0, false, true, true)], "bottom", None),
            Measured::default()
        );
    }

    #[test]
    fn with_no_model_the_brief_has_the_measured_fields_only() {
        let d = tempfile::tempdir().unwrap();
        let check = d.path().join("c.json");
        let one = |m: &Measured| {
            let (s, missing) = measured_only(m);
            let spans = spans(&[5.0], 10.0, &s.parts);
            (
                brief((720, 1280), 30.0, 10.0, &spans, &[], &s, &check).unwrap(),
                missing,
            )
        };
        // Large capitals in two lines, no box: karaoke, large, upper, no box.
        let m = measure(
            &vec![frame(56.0 * 1.25, 2, true, true, false); 4],
            "bottom",
            None,
        );
        let ((b, dropped), missing) = one(&m);
        assert!(dropped.is_empty(), "{dropped:?}");
        assert_eq!(
            (
                &b["captions"],
                &b["caption_size"],
                &b["caption_case"],
                &b["caption_box"]
            ),
            (
                &json!("karaoke"),
                &json!("large"),
                &json!("upper"),
                &json!(0.0)
            ),
            "{b}"
        );
        assert!(missing.contains(&"look") && !missing.contains(&"caption_size"));
        assert_eq!(b["scenes"].as_array().unwrap().len(), 1);
        // Nothing measured: no caption field is written, and they are all missing.
        let ((b, _), missing) = one(&Measured::default());
        for k in [
            "captions",
            "caption_size",
            "caption_case",
            "caption_box",
            "look",
        ] {
            assert!(b.get(k).is_none(), "{k}: {b}");
        }
        assert!(missing.contains(&"caption_case"));
    }
}
