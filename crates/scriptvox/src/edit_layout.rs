//! `scriptvox edit --layout stack|side` (docs/specs/edit-layout.md): two speakers in one frame. Two panels, from the
//! left and right half of one wide video or from two videos (`--with`). With `--speakers` (a transcript with
//! speakers), the panel of the person who is not talking is dimmed. Local and free. Alone: no other edit option.

use crate::edit::{fail, Args};
use crate::edit_matte::Step;
use crate::engine_ffmpeg::Ffmpeg;
use crate::exit::Exit;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn done(exit: Exit, msg: impl Into<String>, fix: &str) -> Step {
    Step::Done(Box::new(fail(exit, msg, fix)))
}

/// Who talks when. `doc`: the file `analyze --transcript --speakers` names in `transcript.file` (the row's words with
/// `speaker_id`, named S1, S2 here as `analyze` does), or JSON with `words` or `sentences` that carry `speaker`,
/// `start` and `end`. Each speaker's spans, touching ones merged, by speaker name (S1, S2, ...).
pub fn speaker_spans(doc: &Value) -> Vec<(String, Vec<(f64, f64)>)> {
    let doc = if doc.is_array() {
        json!({"words": doc})
    } else {
        doc.clone()
    };
    let words = crate::analyze::stt_words(&doc);
    let list = if words.iter().any(|w| w["speaker"].is_string()) {
        words
    } else {
        doc["sentences"].as_array().cloned().unwrap_or_default()
    };
    let mut out: Vec<(String, Vec<(f64, f64)>)> = Vec::new();
    for e in &list {
        let (Some(who), Some(s), Some(t)) = (
            e["speaker"].as_str(),
            e["start"].as_f64(),
            e["end"].as_f64(),
        ) else {
            continue;
        };
        if t <= s {
            continue;
        }
        let i = out.iter().position(|(w, _)| w == who).unwrap_or_else(|| {
            out.push((who.to_string(), vec![]));
            out.len() - 1
        });
        let spans = &mut out[i].1;
        // A gap under 0.3 s between one speaker's words is the same turn.
        match spans.last_mut() {
            Some(last) if s - last.1 < 0.3 => last.1 = last.1.max(t),
            _ => spans.push((s, t)),
        }
    }
    // Panel 1 is S1, panel 2 is S2, whoever talks first (S10 after S9).
    out.sort_by(|a, b| (a.0.len(), &a.0).cmp(&(b.0.len(), &b.0)));
    out
}

/// An FFmpeg `enable` expression that is true inside any of the spans.
fn when(spans: &[(f64, f64)]) -> String {
    spans
        .iter()
        .map(|(s, e)| format!("between(t,{s:.3},{e:.3})"))
        .collect::<Vec<_>>()
        .join("+")
}

/// The filter graph: two panels of `pw`x`ph`, stacked or side by side, each dimmed while the other speaker talks.
fn graph(
    two_inputs: bool,
    side: bool,
    (pw, ph): (u32, u32),
    fps: f64,
    dim: [&[(f64, f64)]; 2],
) -> String {
    let fit = format!(
        "scale={pw}:{ph}:force_original_aspect_ratio=increase,crop={pw}:{ph},setsar=1,fps={fps:.3}"
    );
    let mut g = if two_inputs {
        format!("[0:v]{fit}[p0];[1:v]{fit}[p1];")
    } else {
        format!("[0:v]split[l][r];[l]crop=iw/2:ih:0:0,{fit}[p0];[r]crop=iw/2:ih:iw/2:0,{fit}[p1];")
    };
    for (i, spans) in dim.iter().enumerate() {
        if spans.is_empty() {
            g.push_str(&format!("[p{i}]null[q{i}];"));
        } else {
            g.push_str(&format!(
                "[p{i}]eq=brightness=-0.22:saturation=0.5:enable='{}'[q{i}];",
                when(spans)
            ));
        }
    }
    g.push_str(if side {
        "[q0][q1]hstack=inputs=2[v]"
    } else {
        "[q0][q1]vstack=inputs=2[v]"
    });
    g
}

/// `inset` and `circle`: the `--with` video small in the bottom right corner over the first, with a thin white edge
/// (eval 7 Dec: a webcam in a circle over a screen recording). The frame stays the first video's size.
fn pip_graph(circle: bool, (w, h): (u32, u32)) -> String {
    let m = w * 4 / 100;
    let e = (w / 270).max(2);
    let shape = if circle {
        let d = (w * 28 / 100) / 2 * 2;
        let ring = |c: &str| format!("{c}='if(gt(hypot(X-W/2,Y-H/2),W/2-{e}),255,{c}(X,Y))'");
        format!(
            "scale={d}:{d}:force_original_aspect_ratio=increase,crop={d}:{d},setsar=1,format=rgba,geq={}:{}:{}:a='if(gt(hypot(X-W/2,Y-H/2),W/2),0,255)'",
            ring("r"),
            ring("g"),
            ring("b")
        )
    } else {
        // A tall webcam on a wide frame fits by the height (it ran off the top at 32 percent of the width).
        format!(
            "scale={}:{}:force_original_aspect_ratio=decrease:force_divisible_by=2,setsar=1,pad=iw+{}:ih+{}:{e}:{e}:white",
            (w * 32 / 100) / 2 * 2,
            (h / 2) / 2 * 2,
            2 * e,
            2 * e
        )
    };
    format!("[1:v]{shape}[pip];[0:v]setsar=1[main];[main][pip]overlay=W-w-{m}:H-h-{m}[v]")
}

pub fn step(a: &Args, pad_to: Option<f64>) -> Step {
    let Some(kind) = a.layout.as_deref() else {
        if a.with.is_some() || a.speakers.is_some() || a.swap_speakers {
            return done(
                Exit::Usage,
                "--with, --speakers and --swap-speakers belong to --layout",
                "Give --layout stack (9:16) or --layout side (16:9).",
            );
        }
        return Step::Next(None);
    };
    let pip = matches!(kind, "inset" | "circle");
    let side = match kind {
        "stack" | "inset" | "circle" => false,
        "side" => true,
        k => {
            return done(
                Exit::Usage,
                format!("--layout {k} is not a layout"),
                "Give --layout stack (two panels, one above the other, 1080x1920), side (side by side, 1920x1080), inset or circle (the --with video small in a corner over this one).",
            )
        }
    };
    if pip && (a.with.is_none() || a.speakers.is_some()) {
        return done(
            Exit::Usage,
            format!("--layout {kind} needs --with and takes no --speakers"),
            "Give the small video with --with, for example `--layout circle --with webcam.mp4` over a screen recording.",
        );
    }
    if crate::edit_matte::other_options(a) || a.small.any() {
        return done(
            Exit::Usage,
            "--layout works alone: use two calls for another edit option",
            "Cut first, make the layout, then add captions: `scriptvox edit <layout result> --captions-file <transcript.json>` colours each speaker.",
        );
    }
    if side && a.with.is_none() {
        return done(
            Exit::Usage,
            "--layout side of one video is the same video",
            "Give the second speaker's video with --with, or use --layout stack to put the two halves one above the other.",
        );
    }
    for f in std::iter::once(&a.input).chain(&a.with).chain(&a.speakers) {
        if !f.is_file() {
            return done(
                Exit::Usage,
                format!("{} does not exist", f.display()),
                "Give a file in this project folder.",
            );
        }
    }
    let ff = match Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return Step::Done(Box::new(crate::engine_ffmpeg::locate_failure("edit", e))),
    };
    let probe = |f: &Path| {
        Some((
            ff.duration(f).ok()?,
            ff.shown_size(f)?,
            ff.readback(f).ok()?.fps,
        ))
    };
    let Some((total, (w, h), fps)) = probe(&a.input) else {
        return done(
            Exit::Usage,
            format!("{} has no picture FFmpeg can read", a.input.display()),
            "Give a video file.",
        );
    };
    let mut length = total;
    if let Some(b) = &a.with {
        let Some((t2, _, _)) = probe(b) else {
            return done(
                Exit::Usage,
                format!("{} has no picture FFmpeg can read", b.display()),
                "Give a video file to --with.",
            );
        };
        length = length.min(t2);
    } else if w < h {
        return done(
            Exit::Usage,
            format!(
                "{} is {w}x{h}, taller than wide: it has no left and right speaker to split",
                a.input.display()
            ),
            "Give a wide two-shot, or the second speaker's own video with --with.",
        );
    }
    let mut info = serde_json::Map::new();
    let mut findings = Vec::new();
    let mut dim: [Vec<(f64, f64)>; 2] = [vec![], vec![]];
    match &a.speakers {
        Some(file) => {
            let doc: Value = match std::fs::read_to_string(file)
                .map_err(|e| e.to_string())
                .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
            {
                Ok(v) => v,
                Err(e) => {
                    return done(
                        Exit::Usage,
                        format!("{}: {e}", file.display()),
                        "Give the transcript JSON of `scriptvox analyze <video> --transcript --speakers`.",
                    )
                }
            };
            let who = speaker_spans(&doc);
            if who.is_empty() {
                return done(
                    Exit::Usage,
                    format!("{} names no speaker", file.display()),
                    "Make it with `scriptvox analyze <video> --transcript --speakers` (free after `scriptvox setup speakers`, or a speech row that tells speakers apart), or drop --speakers for a plain split.",
                );
            }
            // Panel 1 is S1, panel 2 is S2 (the other way with --swap-speakers): each is dimmed while the other talks.
            let panel = |i: usize| if a.swap_speakers { 1 - i } else { i };
            for (i, (_, spans)) in who.iter().take(2).enumerate() {
                dim[1 - panel(i)] = spans.clone();
            }
            info.insert(
                "speakers".into(),
                json!(who
                    .iter()
                    .enumerate()
                    .map(|(i, (s, sp))| json!({"speaker": s, "panel": if i < 2 { json!(panel(i) + 1) } else { Value::Null },
                        "turns": sp.len(), "seconds": (sp.iter().map(|(a, b)| b - a).sum::<f64>() * 10.0).round() / 10.0}))
                    .collect::<Vec<_>>()),
            );
            if who.len() > 2 {
                findings.push(json!({"gate": "layout_speakers", "status": "warn",
                    "detail": format!("{} speakers in the file and 2 panels: {} has no panel and lights neither", who.len(),
                        who[2..].iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(", ")),
                    "fix": "Cut the part where only two people talk, or accept it."}));
            }
        }
        None => findings.push(json!({"gate": "layout_speakers", "status": "warn",
            "detail": "no speaker times: a plain split, no panel is lit",
            "fix": "Run `scriptvox analyze <video> --transcript --speakers` (free after `scriptvox setup speakers`, or a speech row that tells speakers apart) and give its transcript JSON to --speakers."})),
    }
    let (size, panel) = if pip {
        ((w / 2 * 2, h / 2 * 2), (0, 0))
    } else if side {
        ((1920, 1080), (960, 1080))
    } else {
        ((1080, 1920), (1080, 960))
    };
    let g = if pip {
        // The speaker finding is for panels; a corner picture has none.
        findings.clear();
        pip_graph(kind == "circle", size)
    } else {
        graph(
            a.with.is_some(),
            side,
            panel,
            fps.clamp(1.0, 60.0),
            [&dim[0], &dim[1]],
        )
    };
    if a.plan {
        return Step::Done(Box::new(crate::edit::preview(a)));
    }
    let stem = a
        .input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video")
        .to_string();
    let out = a
        .out
        .clone()
        .unwrap_or_else(|| PathBuf::from("scriptvox-out").join(format!("{stem}-edit.mp4")));
    if let Some(p) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(p);
    }
    let enc = match ff.pick_encoder() {
        Ok((e, _)) => e.args(),
        Err(e) => {
            return done(
                Exit::Error,
                e,
                "Install an FFmpeg build with libx264 or libopenh264.",
            )
        }
    };
    let s0 = ff.has_stream(&a.input, "audio");
    let s1 = a.with.as_ref().is_some_and(|b| ff.has_stream(b, "audio"));
    let mut args: Vec<String> = vec!["-i".into(), a.input.display().to_string()];
    if let Some(b) = &a.with {
        args.extend(["-i".into(), b.display().to_string()]);
    }
    // Both sounds when both videos have one (two microphones), else the one there is.
    let (g, sound0) = match pad_to {
        Some(end) => (format!("{g};[0:a]apad=whole_dur={end}[padded]"), "[padded]"),
        None => (g, "0:a:0"),
    };
    let (g, sound) = match (s0, s1) {
        (true, true) => (
            format!(
                "{g};{}[1:a]amix=inputs=2:duration=shortest:normalize=0[a]",
                if pad_to.is_some() { sound0 } else { "[0:a]" }
            ),
            Some("[a]"),
        ),
        (true, false) => (g, Some(sound0)),
        (false, true) => (g, Some("1:a:0")),
        (false, false) => (g, None),
    };
    args.extend(["-filter_complex".into(), g, "-map".into(), "[v]".into()]);
    if let Some(s) = sound {
        args.extend([
            "-map".into(),
            s.into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "192k".into(),
        ]);
    }
    args.extend(["-t".into(), format!("{length:.3}")]);
    args.extend(enc);
    args.extend([
        "-movflags".into(),
        "+faststart".into(),
        out.display().to_string(),
    ]);
    if let Err(e) = ff.run(Path::new("."), &args, None) {
        let _ = std::fs::remove_file(&out);
        return done(Exit::Error, e, "Check that the input videos play.");
    }
    info.insert(
        "layout".into(),
        json!({"kind": kind, "size": format!("{}x{}", size.0, size.1),
            "panels": [
                if a.with.is_some() { a.input.display().to_string() } else { format!("left half of {}", a.input.display()) },
                a.with.as_ref().map_or(format!("right half of {}", a.input.display()), |b| b.display().to_string()),
            ],
            "lit_by_speaker": a.speakers.is_some()}),
    );
    let mut env = crate::edit_small::result(&ff, &out, total, length, info);
    env.findings.extend(findings);
    Step::Done(Box::new(env))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_picture_stays_inside_the_frame() {
        let c = pip_graph(true, (1920, 1080));
        assert!(
            c.starts_with("[1:v]scale=536:536:force_original_aspect_ratio=increase,crop=536:536"),
            "{c}"
        );
        assert!(c.ends_with("[main][pip]overlay=W-w-76:H-h-76[v]"), "{c}");
        // A tall webcam on a wide frame: at most half the height.
        let r = pip_graph(false, (1920, 1080));
        assert!(
            r.starts_with("[1:v]scale=614:540:force_original_aspect_ratio=decrease"),
            "{r}"
        );
    }

    #[test]
    fn spans_per_speaker_merge_short_gaps_and_keep_first_talk_order() {
        let doc = json!({"sentences": [
            {"start": 0.0, "end": 1.0, "speaker": "S2", "text": "a"},
            {"start": 1.1, "end": 2.0, "speaker": "S2", "text": "b"},
            {"start": 2.5, "end": 3.0, "speaker": "S1", "text": "c"},
            {"start": 4.0, "end": 4.0, "speaker": "S1", "text": "empty"},
            {"start": 5.0, "end": 6.0, "text": "no speaker"},
        ]});
        let s = speaker_spans(&doc);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0], ("S1".to_string(), vec![(2.5, 3.0)]));
        assert_eq!(s[1], ("S2".to_string(), vec![(0.0, 2.0)]));
        assert_eq!(when(&s[1].1), "between(t,0.000,2.000)");
        // No speaker anywhere: nothing to light.
        assert!(speaker_spans(&json!({"sentences": [{"start": 0.0, "end": 1.0}]})).is_empty());
    }
}
