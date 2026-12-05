//! `scriptvox edit-image <picture> --prompt "..." [--mask <png>]` (docs/specs/edit-image.md). The local image model
//! (FLUX.2 klein 4B through sd.cpp, `setup image-local`) changes one picture as the prompt says. The picture goes in as
//! the reference (`-r`), at its own size. With a mask, only a crop around the white part goes to the model (the whole
//! picture as reference makes klein redraw the main subject, not the masked spot: real runs in the spec), and FFmpeg
//! puts the edited crop back through the mask, so outside the white the result is the original pixels. Before that the
//! crop's tone is matched to the original around the mask: one gain and offset per channel, then a smooth local
//! difference map (`local_match`). With `--angle` the model draws the same scene from a named camera position
//! (`ANGLES`), the angle words first; `from_left` and `from_right` are a depth turn instead (`TURNS`): the depth part
//! warps the picture to a camera up to 40 degrees around the subject (less when the gaps would pass a fifth of the
//! picture), and the gaps it opens are filled as an inpaint.

use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::provision as p;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The largest working picture: about 1 megapixel. A larger one is scaled down (CPU: 512x512 took about 9 minutes).
pub const MAX_PIXELS: u64 = 1024 * 1024;

/// The camera angles of `--angle`: the name, then the words the model gets first (the local 4 step model with a
/// reference copies the reference when the angle comes last, character views, 3 Dec 2026). Left and right say where
/// the near and far edges go: "moved 90 degrees to its right side" kept the camera (real run 4 Dec 2026). Since the
/// depth turn (`TURNS`) their words are not sent; `angle_prompt` still gives them for a direct call.
pub const ANGLES: [(&str, &str); 6] = [
    ("from_above", "High angle view: the camera is high above the scene and looks steeply down on it. We see the tops of the objects and the surface they stand on, and the scene looks smaller"),
    ("low_angle", "Low angle view: the camera is low, near the surface the objects stand on, and points up at them. The nearest objects are large, we see them from below, and the wall or sky behind is above them"),
    ("from_left", "View from the left side: the camera has walked a quarter circle around the scene to its left and now looks back toward the right. What was on the left edge of the reference picture is now nearest the camera, what was on the right edge is now far in the background, and the main object is seen from its left side"),
    ("from_right", "View from the right side: the camera has walked a quarter circle around the scene to its right and now looks back toward the left. What was on the right edge of the reference picture is now nearest the camera, what was on the left edge is now far in the background, and the main object is seen from its right side"),
    ("wide", "Wide shot: the camera has moved far back. The whole scene is small in the middle of the picture, and much more of the room or place around it is visible on all sides"),
    ("close_up", "Close-up: the camera has moved in close to the main object of the scene. It fills most of the picture, with only a little of the scene around it"),
];

/// The angles made by a depth turn, not by the model's angle words (which kept a front camera on two scenes, real runs
/// 4 Dec): the degrees the camera walks around the subject, > 0 to the left. The depth part warps the picture, the
/// image model fills only the gaps the new camera opens.
/// These are the most it tries: it steps down by 5 degrees while the gaps pass a fifth of the picture (the plugin's
/// `HOLES_CAP`), never under 25 (`TURN_MIN`), and the result gives the turn it reached.
pub const TURNS: [(&str, f64); 2] = [("from_left", 40.0), ("from_right", -40.0)];

/// Under this the turn reached is small (the first turn, 4 Dec, was 25 degrees and read as a small step).
pub const TURN_SMALL: f64 = 30.0;

/// The prompt of the fill after a depth turn: the same scene, the gaps drawn, then the user's words.
pub const FILL_WORDS: &str = "The same scene as in the reference picture, complete and sharp: the gaps are filled with what stands behind them, the same objects, colours, materials and light.";

/// The steps of an angle, for `--plan` and the result: how it is made.
pub fn angle_steps(angle: &str) -> Vec<&'static str> {
    if TURNS.iter().any(|t| t.0 == angle) {
        vec![
            "depth: Depth Anything V2 Small on the CPU, a few seconds",
            "turn: the picture warped as seen from a camera up to 40 degrees around the subject, less when the gaps would pass a fifth of the picture (not under 25); the gaps it opens are the mask",
            "fill: the local image model draws only the masked gaps (as edit-image --mask), about 10 minutes at 512x512 on a CPU",
        ]
    } else {
        vec!["model: the local image model draws the scene from the angle words, about 10 minutes at 512x512 on a CPU"]
    }
}

/// The prompt of an angle: the angle words, then the same scene, then the user's own words (if any).
pub fn angle_prompt(angle: &str, extra: &str) -> Option<String> {
    let words = ANGLES.iter().find(|a| a.0 == angle)?.1;
    Some(format!("{words}. The same scene as in the reference picture, seen from this new camera position: the same objects, colours, materials and layout. {extra}").trim_end().to_string())
}

pub struct Args {
    pub image: PathBuf,
    pub prompt: String,
    pub angle: Option<String>,
    pub mask: Option<PathBuf>,
    pub seed: u64,
    pub out: Option<PathBuf>,
    pub use_system: bool,
}

fn fail(e: Exit, msg: impl Into<String>, fix: impl Into<String>) -> Envelope {
    Envelope::fail("edit-image", e, msg, Some(fix.into()))
}

/// The working size: the picture's own, scaled down to `MAX_PIXELS` if larger, each side a multiple of 16 (the model's
/// patch), at least 64.
pub fn work_size(w: u32, h: u32) -> (u32, u32) {
    let px = u64::from(w) * u64::from(h);
    let f = if px > MAX_PIXELS {
        (MAX_PIXELS as f64 / px as f64).sqrt()
    } else {
        1.0
    };
    let side = |s: u32| ((((f64::from(s) * f) as u32) / 16) * 16).max(64);
    (side(w), side(h))
}

/// The output with no `--out` (`--plan` names it too): `<name>-edit.png`, or `<name>-<angle>.png`.
pub fn default_out(image: &Path, angle: Option<&str>) -> PathBuf {
    let stem = image.file_stem().unwrap_or_default().to_string_lossy();
    PathBuf::from("scriptvox-out").join(format!("{stem}-{}.png", angle.unwrap_or("edit")))
}

pub fn run(mut a: Args) -> Envelope {
    if let Some(angle) = &a.angle {
        if a.mask.is_some() {
            return fail(
                Exit::Usage,
                "--angle and --mask together",
                "A new angle draws the whole picture again: leave out --mask.",
            );
        }
        let Some(mut p) = angle_prompt(angle, &a.prompt) else {
            let names: Vec<&str> = ANGLES.iter().map(|a| a.0).collect();
            return fail(
                Exit::Usage,
                format!("--angle {angle} is not known"),
                format!("Give one of: {}.", names.join(", ")),
            );
        };
        if turn_degrees(angle).is_some() {
            p = format!("{FILL_WORDS} {}", a.prompt).trim_end().to_string();
        }
        a.prompt = p;
    } else if a.prompt.trim().is_empty() {
        return fail(
            Exit::Usage,
            "--prompt is empty",
            "Say the change, for example --prompt \"make the sky a sunset\", or give --angle.",
        );
    }
    let mut inputs = vec![&a.image];
    inputs.extend(a.mask.as_ref());
    for f in &inputs {
        if !f.is_file() {
            return fail(
                Exit::Usage,
                format!("{} is not a file", f.display()),
                "Give a path that exists.",
            );
        }
        if crate::media_gate::check(f).map(|k| k.kind) != Ok(crate::media_gate::Kind::Picture) {
            return fail(
                Exit::Usage,
                format!("{} is not a picture", f.display()),
                "Give a PNG, JPEG, WebP or BMP.",
            );
        }
    }
    if let Some(env) = crate::media_gate::refuse("edit-image", &inputs) {
        return env;
    }
    let out = a
        .out
        .clone()
        .unwrap_or_else(|| default_out(&a.image, a.angle.as_deref()));
    if out
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
        != Some("png")
    {
        return fail(
            Exit::Usage,
            format!("--out {} is not a .png", out.display()),
            "Give an --out that ends in .png; `scriptvox upscale <png> --scale 1 --out x.jpg` changes the format after.",
        );
    }
    if out.to_string_lossy().starts_with('-') {
        return fail(
            Exit::Usage,
            "--out starts with -",
            "Give a file path, for example scriptvox-out/edit.png.",
        );
    }
    if crate::engine_ffmpeg::same_file(&out, &a.image) {
        return fail(Exit::Usage, "--out is the input", "Give another --out.");
    }
    if !p::image_ready() {
        let mut env = fail(
            Exit::NeedsInput,
            "the local image model is not installed",
            "scriptvox setup image-local (about 5 GB, once; --dry-run lists the files)",
        );
        env.next
            .push("scriptvox setup image-local --dry-run".into());
        return env;
    }
    let turn = a.angle.as_deref().and_then(turn_degrees);
    if turn.is_some() && !crate::depth::ready() {
        let mut env = fail(
            Exit::NeedsInput,
            "the depth part is not installed (from_left and from_right are a depth turn)",
            "scriptvox setup depth (about 100 MB of model and 300 MB of Python packages, once)",
        );
        env.next.push("scriptvox setup depth --dry-run".into());
        return env;
    }
    let ff = match crate::engine_ffmpeg::Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("edit-image", e),
    };
    let Some((w, h)) = ff.shown_size(&a.image) else {
        return fail(
            Exit::Usage,
            "the picture has no size",
            "Give a picture that opens.",
        );
    };
    let (ow, oh) = if a.mask.is_some() || turn.is_some() {
        (w, h)
    } else {
        work_size(w, h)
    };
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        if let Err(e) = std::fs::create_dir_all(d) {
            return fail(
                Exit::Error,
                format!("{}: {e}", d.display()),
                "Give an --out in a folder that can be written.",
            );
        }
    }
    let out = std::path::absolute(&out).unwrap_or(out);
    // sd-cli picks the format from the name: `<out>.part.png`, renamed when all is done.
    let part = out.with_extension("part.png");
    let started = std::time::Instant::now();
    let mut reached = None;
    let done = match (&a.mask, turn) {
        (Some(m), _) => inpaint(&a, m, &ff, (w, h), &part),
        (None, Some(deg)) => turn_fill(&a, deg, &ff, (w, h), &part).map(|t| reached = Some(t)),
        (None, None) => sd(&a, &a.image, (ow, oh), &part),
    }
    .and_then(|_| std::fs::rename(&part, &out).map_err(|e| (Exit::Error, e.to_string())));
    if let Err((code, e)) = done {
        let _ = std::fs::remove_file(&part);
        let fix = if code == Exit::Error && e.contains("out of memory") {
            "Close other programs and run again, or set SCRIPTVOX_SD_ARGS=\"--vae-tiling -t 4\"; a smaller picture needs less memory."
        } else {
            "Run the same command again; if it fails again, run `scriptvox setup image-local` again or report this message."
        };
        return fail(code, e, fix);
    }
    let mut env = Envelope::ok("edit-image")
        .with("output", json!(out))
        .with("mode", json!(if a.mask.is_some() { "inpaint" } else if a.angle.is_some() { "angle" } else { "edit" }))
        .with("model", json!({"name": "flux2-klein-4b-local", "engine": "sd.cpp", "licence": "Apache-2.0", "steps": 4, "seed": a.seed}))
        .with("input_size", json!([w, h]))
        .with("output_size", json!([ow, oh]));
    if a.mask.is_some() {
        env = env.with(
            "kept",
            json!("outside the mask: the original pixels (the edited crop merged with FFmpeg)"),
        );
    } else if let Some(angle) = &a.angle {
        env = env
            .with("angle", json!(angle))
            .with(
                "method",
                json!(if turn.is_some() {
                    "depth_turn"
                } else {
                    "model"
                }),
            )
            .with("steps", json!(angle_steps(angle)))
            .with("prompt", json!(a.prompt));
        if let Some(t) = reached {
            env.findings.push(turn_finding(&t));
            env = env.with("turn", t);
        } else {
            env.findings.push(json!({"gate": "angle", "status": "warn",
            "detail": "the local 4 step model can keep the camera of the picture (real runs in docs/specs/edit-image.md)",
            "fix": "read the output; if the camera did not move, try another --seed. Name the colours and materials of the main objects in --prompt (\"the table top is pale oak wood, the chair is red\"): low_angle without them turned a wood table red, with them it kept every colour (real runs 4 Dec)"}));
        }
    } else {
        env.findings.push(json!({"gate": "edit_scope", "status": "warn",
            "detail": "with no mask the model draws the whole picture again from the reference: parts outside the change can move a little",
            "fix": "give --mask <png> (white is the part to change) to keep the rest exactly"}));
    }
    if (ow, oh) != (w, h) {
        env.findings.push(json!({"gate": "size", "status": "warn",
            "detail": format!("worked at {ow}x{oh}: each side a multiple of 16, at most 1 megapixel"),
            "fix": "scriptvox upscale <out> to make it larger again"}));
    }
    env.artifacts.insert("image".into(), json!(out));
    env.next.push(format!(
        "Read {} and compare it with {}.",
        out.display(),
        a.image.display()
    ));
    env.metrics.insert(
        "seconds".into(),
        json!((started.elapsed().as_secs_f64() * 10.0).round() / 10.0),
    );
    env.metrics.insert("cost_usd".into(), json!(0.0));
    env
}

/// The degrees of a depth turn angle, or none for an angle the model draws.
pub fn turn_degrees(angle: &str) -> Option<f64> {
    TURNS.iter().find(|t| t.0 == angle).map(|t| t.1)
}

/// The finding of a depth turn: `warn` when the turn reached is small (under `TURN_SMALL`), else `pass`; both say
/// what it reached and what to read.
pub fn turn_finding(t: &serde_json::Value) -> serde_json::Value {
    let num = |k: &str| t[k].as_f64().unwrap_or(0.0);
    let what = format!("a depth turn: the camera walked {} degrees around the subject (asked up to {}), near things moved up to {:.0} percent of the width against it, and {:.0} percent of the picture was a gap the image model drew. The depth is relative, so the degrees are on a set depth scale, not measured", num("degrees"), num("asked"), num("parallax") * 100.0, num("holes") * 100.0);
    let read = "read the output, mostly the edges of near objects and the filled gaps beside them";
    if num("degrees") < TURN_SMALL {
        json!({"gate": "angle", "status": "warn",
            "detail": format!("a small turn, not a quarter circle: the turn steps down from 40 while the gaps pass a fifth of the picture (not under 25), and near objects open large gaps. {what}"),
            "fix": format!("{read}. A picture with less in the foreground turns farther. There is no method yet for a quarter circle view: the model's own angle words kept a front camera or drew the room again")})
    } else {
        json!({"gate": "angle", "status": "pass", "detail": what, "fix": read})
    }
}

/// A depth turn: the depth part warps the picture to the new camera, then the masked gaps are filled as an inpaint,
/// with the warped picture as the picture. The turn reached (`depth::turn`).
fn turn_fill(
    a: &Args,
    degrees: f64,
    ff: &crate::engine_ffmpeg::Ffmpeg,
    size: (u32, u32),
    part: &Path,
) -> Result<serde_json::Value, (Exit, String)> {
    let dir = part.with_extension("turn");
    let done = crate::depth::turn(&a.image, degrees, &dir)
        .map_err(|e| (Exit::Error, e))
        .and_then(|(warp, mask, reached)| {
            let b = Args {
                image: warp,
                prompt: a.prompt.clone(),
                angle: None,
                mask: None,
                seed: a.seed,
                out: None,
                use_system: a.use_system,
            };
            inpaint(&b, &mask, ff, size, part).map(|_| reached)
        });
    let _ = std::fs::remove_dir_all(&dir);
    done
}

/// One sd-cli process with `reference` as `-r` (one at a time on this machine, the lock of the image row).
fn sd(a: &Args, reference: &Path, (w, h): (u32, u32), part: &Path) -> Result<(), (Exit, String)> {
    let file =
        |n: &str| p::pin_file(n).ok_or_else(|| (Exit::NeedsInput, format!("{n} is not installed")));
    let mut c = Command::new(file("sd-cli")?);
    c.arg("--diffusion-model")
        .arg(file("klein-4b-dit")?)
        .arg("--llm")
        .arg(file("klein-4b-text")?)
        .arg("--vae")
        .arg(file("klein-4b-vae")?)
        .args([
            "--cfg-scale",
            "1.0",
            "--steps",
            "4",
            "--offload-to-cpu",
            "--mmap",
        ])
        .arg("-p")
        .arg(&a.prompt)
        .args([
            "-W",
            &w.to_string(),
            "-H",
            &h.to_string(),
            "-s",
            &a.seed.to_string(),
        ])
        .arg("-r")
        .arg(reference)
        .arg("-o")
        .arg(part);
    // The knob for a small machine, as for the image row: `-t 4 --vae-tiling`.
    if let Ok(extra) = std::env::var("SCRIPTVOX_SD_ARGS") {
        c.args(extra.split_whitespace());
    }
    let lock = std::fs::File::create(p::data_dir().join("image-local.lock"))
        .map_err(|e| (Exit::Error, e.to_string()))?;
    lock.lock().map_err(|e| (Exit::Error, e.to_string()))?;
    let done = c.output().map_err(|e| (Exit::Error, e.to_string()));
    drop(lock);
    let done = done?;
    let text = String::from_utf8_lossy(&done.stderr);
    if crate::genjob::out_of_memory(&done.status, &text) {
        return Err((
            Exit::Error,
            "the local image model ran out of memory".into(),
        ));
    }
    if !done.status.success() || !part.is_file() {
        let tail: Vec<&str> = text.lines().rev().take(3).collect();
        return Err((
            Exit::Error,
            format!(
                "the local image model failed: {} {}",
                done.status,
                tail.join(" | ")
            ),
        ));
    }
    Ok(())
}

/// The white part of a mask (gray bytes, `w` wide): its box, end exclusive, or none.
pub fn mask_box(px: &[u8], w: u32) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (i, _) in px.iter().enumerate().filter(|(_, v)| **v > 127) {
        let (x, y) = (i as u32 % w, i as u32 / w);
        b = Some(b.map_or((x, y, x + 1, y + 1), |(x0, y0, x1, y1)| {
            (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1))
        }));
    }
    b
}

/// The crop the model sees: the mask box with 32 px around it, at least 256 px a side (the model needs some of the
/// scene), inside the picture. (x, y, width, height).
pub fn crop_box(
    (x0, y0, x1, y1): (u32, u32, u32, u32),
    (w, h): (u32, u32),
) -> (u32, u32, u32, u32) {
    let side = |lo: u32, hi: u32, total: u32| {
        let (lo, hi) = (lo.saturating_sub(32), (hi + 32).min(total));
        let need = 256.min(total).max(hi - lo);
        let lo = lo.saturating_sub((need - (hi - lo)) / 2).min(total - need);
        (lo, need)
    };
    let ((x, cw), (y, ch)) = (side(x0, x1, w), side(y0, y1, h));
    (x, y, cw, ch)
}

fn ffmpeg_run(c: &mut Command) -> Result<std::process::Output, (Exit, String)> {
    let o = c
        .output()
        .map_err(|e| (Exit::Error, format!("cannot start FFmpeg: {e}")))?;
    if !o.status.success() {
        let text = String::from_utf8_lossy(&o.stderr);
        return Err((
            Exit::Error,
            format!("FFmpeg failed: {}", text.lines().last().unwrap_or("")),
        ));
    }
    Ok(o)
}

/// The mask read at the picture's size, a crop around its white part edited by the model, and the crop put back
/// through the mask: the original where the mask is black, the model where it is white.
fn inpaint(
    a: &Args,
    mask: &Path,
    ff: &crate::engine_ffmpeg::Ffmpeg,
    (w, h): (u32, u32),
    part: &Path,
) -> Result<(), (Exit, String)> {
    let gate = |f: &Path| crate::media_gate::input(f).map_err(|e| (Exit::Error, e));
    let quiet = ["-hide_banner", "-nostdin", "-loglevel", "error", "-y"];
    let png = [
        "-frames:v",
        "1",
        "-update",
        "1",
        "-c:v",
        "png",
        "-f",
        "image2",
    ];
    let px = ffmpeg_run(
        ff.command()
            .args(quiet)
            .args(gate(mask)?)
            .args(["-vf", &format!("scale={w}:{h},format=gray")])
            .args(["-frames:v", "1", "-f", "rawvideo", "-"]),
    )?
    .stdout;
    let Some(b) = mask_box(&px, w) else {
        return Err((
            Exit::Usage,
            "the mask has no white part: nothing to change".into(),
        ));
    };
    let (x, y, cw, ch) = crop_box(b, (w, h));
    let crop = part.with_extension("crop.png");
    let done = ffmpeg_run(
        ff.command()
            .args(quiet)
            .args(gate(&a.image)?)
            .args(["-vf", &format!("crop={cw}:{ch}:{x}:{y},format=rgb24")])
            .args(png)
            .arg(format!("file:{}", crop.display())),
    )
    .and_then(|_| sd(a, &crop, work_size(cw, ch), part));
    let _ = std::fs::remove_file(&crop);
    done?;
    // The model draws the crop a little off in tone (real run: grayer), so the box shows. Match it to the original,
    // measured on the crop outside the mask, where both show the same scene.
    let raw = |input: &Path, vf: String| {
        Ok::<_, (Exit, String)>(
            ffmpeg_run(ff.command().args(quiet).args(gate(input)?).args([
                "-vf",
                &vf,
                "-frames:v",
                "1",
                "-f",
                "rawvideo",
                "-",
            ]))?
            .stdout,
        )
    };
    let orig = raw(&a.image, format!("crop={cw}:{ch}:{x}:{y},format=rgb24"))?;
    let model = raw(part, format!("scale={cw}:{ch},format=rgb24"))?;
    // The ring: outside the mask, at most 24 px from its box.
    let (bx0, by0, bx1, by1) = b;
    let ring: Vec<bool> = (y..y + ch)
        .flat_map(|r| (x..x + cw).map(move |c| (c, r)))
        .map(|(c, r)| {
            px[(r * w + c) as usize] <= 127
                && c + 24 >= bx0
                && c < bx1 + 24
                && r + 24 >= by0
                && r < by1 + 24
        })
        .collect();
    // The global match first, then a local one: a cast that changes across the crop (the pink of a nearby red ball)
    // is followed by a smooth difference map spread in from the ring. The blur reaches the middle of the mask.
    let reach = ((bx1 - bx0).min(by1 - by0) / 4).clamp(16, 64) as usize;
    let fixed = part.with_extension("fix.rgb");
    std::fs::write(
        &fixed,
        local_match(&orig, &model, &ring, cw as usize, reach),
    )
    .map_err(|e| (Exit::Error, e.to_string()))?;
    let merged = part.with_extension("merge.png");
    let done = ffmpeg_run(
        ff.command()
            .args(quiet)
            .args(gate(&a.image)?)
            .args(["-f", "rawvideo", "-pixel_format", "rgb24", "-video_size", &format!("{cw}x{ch}"), "-i"])
            .arg(&fixed)
            .args(gate(mask)?)
            .args(["-filter_complex", &format!(
                "[0]format=gbrp,split[a][b];[1]format=gbrp[c];[b][c]overlay={x}:{y}:format=gbrp[f];[2]scale={w}:{h},format=gray,split[m0][m1];[m1]gblur=sigma=8[mb];[m0][mb]blend=all_mode=multiply,format=gbrp[m];[a][f][m]maskedmerge,format=rgb24"
            )])
            .args(png)
            .arg(format!("file:{}", merged.display())),
    )
    .and_then(|_| std::fs::rename(&merged, part).map_err(|e| (Exit::Error, e.to_string())));
    let _ = std::fs::remove_file(&fixed);
    if done.is_err() {
        let _ = std::fs::remove_file(&merged);
    }
    done
}

/// A ring pixel that counts: the model drew the same scene there (no channel more than 48 levels off).
fn same_scene(a: &[u8; 3], b: &[u8; 3]) -> bool {
    a.iter().zip(b).all(|(p, q)| p.abs_diff(*q) <= 48)
}

/// Three box means of radius `r` along rows, then along columns (about a Gaussian, sigma near `r`), edges cut.
fn blur(v: &mut [f32], w: usize, r: usize) {
    let (h, k) = (v.len() / w, (2 * r + 1) as f32);
    let line = |get: &dyn Fn(usize) -> usize, n: usize, v: &mut [f32]| {
        let mut sum = vec![0f32; n + 1];
        for _ in 0..3 {
            for i in 0..n {
                sum[i + 1] = sum[i] + v[get(i)];
            }
            for i in 0..n {
                v[get(i)] = (sum[(i + r + 1).min(n)] - sum[i.saturating_sub(r)]) / k;
            }
        }
    };
    for y in 0..h {
        line(&|i| y * w + i, w, v);
    }
    for x in 0..w {
        line(&|i| i * w + x, h, v);
    }
}

/// The model crop matched to the original: first the global gain and offset (`tone_match`), then a local difference
/// map. On the ring pixels that count, the difference original minus matched model, held to 24 levels (a shadow on the
/// ring makes no halo), is spread over the whole crop by a normalized blur (blur of difference times weight over blur
/// of weight) with radius `r`, and added. Where no ring pixel reaches, nothing is added. Both rgb24, `w` wide.
pub fn local_match(orig: &[u8], model: &[u8], ring: &[bool], w: usize, r: usize) -> Vec<u8> {
    let t = tone_match(orig, model, ring);
    let o = orig.as_chunks::<3>().0;
    let m: Vec<[f32; 3]> = model
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| std::array::from_fn(|c| f32::from(p[c]) * t[c].0 as f32 + t[c].1 as f32))
        .collect();
    let wt: Vec<f32> = o
        .iter()
        .zip(model.as_chunks::<3>().0)
        .zip(ring)
        .map(|((a, b), r)| f32::from(u8::from(*r && same_scene(a, b))))
        .collect();
    let d: [Vec<f32>; 3] = std::array::from_fn(|c| {
        o.iter()
            .zip(&m)
            .zip(&wt)
            .map(|((a, b), k)| k * (f32::from(a[c]) - b[c]).clamp(-24.0, 24.0))
            .collect()
    });
    let mut k = wt;
    blur(&mut k, w, r);
    let f: [Vec<f32>; 3] = d.map(|mut v| {
        blur(&mut v, w, r);
        v.iter()
            .zip(&k)
            .map(|(v, k)| if *k > 1e-3 { v / k } else { 0.0 })
            .collect()
    });
    m.iter()
        .enumerate()
        .flat_map(|(i, p)| {
            let f = &f;
            (0..3).map(move |c| (p[c] + f[c][i]).round().clamp(0.0, 255.0) as u8)
        })
        .collect()
}

/// Per channel gain and offset that give `model` the mean and spread of `orig` (both rgb24, the same size) on the
/// pixels where `ring` is true. Only a small drift is undone: a ring pixel that differs by more than 48 levels in a
/// channel is not counted (the model drew something else there, for example the object's shadow), and the gain stays
/// in 0.67 to 1.5. No pixels left is no change; a flat channel gets only the shift.
pub fn tone_match(orig: &[u8], model: &[u8], ring: &[bool]) -> [(f64, f64); 3] {
    let pairs: Vec<[&[u8; 3]; 2]> = orig
        .as_chunks::<3>()
        .0
        .iter()
        .zip(model.as_chunks::<3>().0)
        .zip(ring)
        .filter(|((a, b), r)| **r && same_scene(a, b))
        .map(|((a, b), _)| [a, b])
        .collect();
    let n = pairs.len() as f64;
    let mut out = [(1.0, 0.0); 3];
    if pairs.is_empty() {
        return out;
    }
    for (ch, o) in out.iter_mut().enumerate() {
        let stats = |k: usize| {
            let mean = pairs.iter().map(|p| f64::from(p[k][ch])).sum::<f64>() / n;
            let var = pairs
                .iter()
                .map(|p| (f64::from(p[k][ch]) - mean).powi(2))
                .sum::<f64>()
                / n;
            (mean, var.sqrt())
        };
        let ((mo, so), (mm, sm)) = (stats(0), stats(1));
        let g = if sm < 1.0 {
            1.0
        } else {
            (so / sm).clamp(0.67, 1.5)
        };
        *o = (g, mo - g * mm);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        angle_prompt, crop_box, local_match, mask_box, tone_match, turn_finding, work_size,
    };

    #[test]
    fn a_turn_under_30_degrees_is_a_warn_and_a_larger_one_passes() {
        let t = |d: f64| serde_json::json!({"degrees": d, "asked": 40.0, "parallax": 0.2, "holes": 0.18});
        let small = turn_finding(&t(20.0));
        assert_eq!(small["status"], "warn");
        assert!(small["detail"].as_str().unwrap().contains("small turn"));
        assert!(small["detail"].as_str().unwrap().contains("20 degrees"));
        let large = turn_finding(&t(35.0));
        assert_eq!(large["status"], "pass");
        assert!(large["detail"].as_str().unwrap().contains("35 degrees"));
        assert!(large["detail"]
            .as_str()
            .unwrap()
            .contains("20 percent of the width"));
    }

    #[test]
    fn the_angle_words_come_first() {
        let p = angle_prompt("low_angle", "a cafe table").unwrap();
        assert!(
            p.starts_with("Low angle view") && p.ends_with("layout. a cafe table"),
            "{p}"
        );
        assert!(angle_prompt("wide", "").unwrap().ends_with("layout."));
        assert!(angle_prompt("behind", "").is_none());
    }

    #[test]
    fn the_local_match_follows_a_cast_that_changes_across_the_crop() {
        // 128x64 crop, the mask x 32..96, y 16..48. The original table turns pink to the right (red 180 to 240), the
        // model drew it flat and neutral. One gain and offset cannot follow that; the local map must.
        let (w, h) = (128usize, 64usize);
        let inside = |x: usize, y: usize| (32..96).contains(&x) && (16..48).contains(&y);
        let orig: Vec<u8> = (0..w * h)
            .flat_map(|i| [180 + (60 * (i % w) / (w - 1)) as u8, 200, 200])
            .collect();
        let model = [190u8, 190, 190].repeat(w * h);
        let ring: Vec<bool> = (0..w * h).map(|i| !inside(i % w, i / w)).collect();
        let out = local_match(&orig, &model, &ring, w, 16);
        let g = tone_match(&orig, &model, &ring);
        // Red step across the left and right mask edges, mean over the mask rows: the edited pixel just inside
        // against the original just outside.
        let step = |x_in: usize, x_out: usize, red: &dyn Fn(usize) -> f64| {
            (16..48)
                .map(|y| (red(y * w + x_in) - f64::from(orig[(y * w + x_out) * 3])).abs())
                .sum::<f64>()
                / 32.0
        };
        let local = |i: usize| f64::from(out[i * 3]);
        let global = |_: usize| 190.0 * g[0].0 + g[0].1;
        for (x_in, x_out) in [(95, 96), (32, 31)] {
            assert!(
                step(x_in, x_out, &global) > 10.0,
                "global {x_in}: {}",
                step(x_in, x_out, &global)
            );
            assert!(
                step(x_in, x_out, &local) < 3.0,
                "local {x_in}: {}",
                step(x_in, x_out, &local)
            );
        }
        // Green and blue were only grayer: matched everywhere.
        assert!(out.chunks(3).all(|p| p[1] == 200 && p[2] == 200));
        // No ring pixel that counts (a crop drawn all another colour): no change at all.
        assert_eq!(
            local_match(&[255, 0, 0], &[0, 0, 255], &[true], 1, 16),
            [0, 0, 255]
        );
    }

    #[test]
    fn the_tone_match_undoes_a_grayer_crop() {
        // The original ring: red 100..=200, green 50, blue 10..=30. The model: the same, grayer (0.8 of the spread,
        // pulled to 128). The last pixel is inside the mask and does not count.
        let orig: Vec<u8> = (0..=100u8)
            .flat_map(|i| [100 + i, 50, 10 + i / 5])
            .chain([0, 0, 0])
            .collect();
        let model: Vec<u8> = orig
            .chunks(3)
            .flat_map(|p| {
                p.iter()
                    .map(|v| (f64::from(*v) * 0.8 + 25.6).round() as u8)
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut ring = vec![true; 101];
        ring.push(false);
        let t = tone_match(&orig, &model, &ring);
        for (k, p) in orig.chunks(3).zip(model.chunks(3)).take(101) {
            for c in 0..3 {
                let back = f64::from(p[c]) * t[c].0 + t[c].1;
                assert!(
                    (back - f64::from(k[c])).abs() < 1.5,
                    "{c}: {back} vs {}",
                    k[c]
                );
            }
        }
        // Green is flat: no gain, only the shift.
        assert_eq!(t[1].0, 1.0);
        assert_eq!(tone_match(&orig, &model, &[false; 102]), [(1.0, 0.0); 3]);
        // A crop drawn all another colour is left alone.
        assert_eq!(
            tone_match(&[255, 0, 0], &[0, 0, 255], &[true]),
            [(1.0, 0.0); 3]
        );
    }

    #[test]
    fn the_crop_holds_the_mask_and_some_scene() {
        // 4x2 picture, white at (1,0) and (2,1).
        assert_eq!(
            mask_box(&[0, 255, 0, 0, 0, 0, 200, 0], 4),
            Some((1, 0, 3, 2))
        );
        assert_eq!(mask_box(&[0, 100, 0, 0], 4), None);
        // A small box in 512x512: 256 a side, the box inside, the crop inside the picture.
        assert_eq!(
            crop_box((20, 330, 190, 480), (512, 512)),
            (0, 256, 256, 256)
        );
        assert_eq!(crop_box((0, 0, 400, 10), (512, 512)), (0, 0, 432, 256));
        assert_eq!(crop_box((0, 0, 10, 10), (100, 80)), (0, 0, 100, 80));
    }

    #[test]
    fn the_work_size_keeps_the_shape_and_fits_the_model() {
        assert_eq!(work_size(512, 512), (512, 512));
        assert_eq!(work_size(500, 300), (496, 288));
        let (w, h) = work_size(4000, 3000);
        assert!(
            u64::from(w) * u64::from(h) <= super::MAX_PIXELS && w % 16 == 0 && h % 16 == 0,
            "{w}x{h}"
        );
        assert!(
            (f64::from(w) / f64::from(h) - 4.0 / 3.0).abs() < 0.02,
            "{w}x{h}"
        );
        assert_eq!(work_size(10, 10), (64, 64));
    }
}
