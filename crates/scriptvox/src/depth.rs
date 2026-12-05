//! `scriptvox depth` and `setup depth` (docs/specs/depth.md). A depth map of a picture or a clip, the layers of a
//! picture by depth, and the depth camera moves (`dolly_zoom`, `parallax`, `dolly_in`) of `make`. Depth Anything V2 Small on this
//! machine's CPU, in a separate plugin process.

use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::provision as p;
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const PINS: [&str; 1] = ["depth-anything-v2-small"];

/// The plugin sources (Apache-2.0; a separate process for its Python packages).
pub const FILES: &[(&str, &str)] = &[
    (
        "pyproject.toml",
        include_str!("../../../plugins/depth/pyproject.toml"),
    ),
    ("uv.lock", include_str!("../../../plugins/depth/uv.lock")),
    (
        "scriptvox_depth/__init__.py",
        include_str!("../../../plugins/depth/scriptvox_depth/__init__.py"),
    ),
    (
        "scriptvox_depth/__main__.py",
        include_str!("../../../plugins/depth/scriptvox_depth/__main__.py"),
    ),
];

pub const LICENCE: &str = "Depth Anything V2 Small: Apache-2.0.";

/// The longest clip: about 1.6 s a frame at 854x480 on 2 CPU threads at low priority (measured 3 Dec: 120 frames in
/// 196 s), so 20 s at 30 fps is about 16 minutes.
pub const MAX_S: f64 = 20.0;

/// The camera moves that use depth layers when the part is set up. `dolly_in` is the depth push in (a plain `push_in`
/// stays a flat zoom, so a brief without the part gets no new finding).
pub const MOVES: [&str; 3] = ["dolly_zoom", "parallax", "dolly_in"];

pub fn dir() -> PathBuf {
    p::data_dir().join("plugins").join("depth").join(format!(
        "{}-{:016x}",
        env!("CARGO_PKG_VERSION"),
        p::fnv(FILES)
    ))
}

fn model() -> PathBuf {
    let bin = p::pin(PINS[0])
        .map(|p| p.bins[0].clone())
        .unwrap_or_default();
    dir().join("models").join(bin)
}

pub fn ready() -> bool {
    dir().join(".scriptvox-ready").is_file() && model().is_file()
}

/// A camera spec (`dolly_zoom`, `parallax@0.4,0.5`) that has a depth form: its name and its focus.
pub fn depth_move(spec: &str) -> Option<(&str, Option<&str>)> {
    let (name, focus) = match spec.split_once('@') {
        Some((n, f)) => (n, Some(f)),
        None => (spec, None),
    };
    MOVES.contains(&name).then_some((name, focus))
}

/// `setup depth`: the pinned model (checked by sha256), the plugin files and its Python packages.
pub fn setup(dry_run: bool, pending: Vec<p::Pin>) -> Envelope {
    let done = || {
        Envelope::ok("setup")
            .with("depth", json!("installed"))
            .with("licence", json!(LICENCE))
    };
    if ready() {
        return done();
    }
    if dry_run {
        let pins: Vec<p::Pin> = pending
            .into_iter()
            .chain(PINS.iter().filter_map(|n| p::pin(n)))
            .collect();
        return crate::doctor::setup_dry_run(&pins)
            .with("licence", json!(LICENCE))
            .with(
                "note",
                json!("The Python packages of the plugin come on top, through uv: about 300 MB on disk (measured 292 MB), and Python 3.12 if uv has none yet."),
            );
    }
    let run = || -> Result<(), String> {
        let d = dir();
        let models = d.join("models");
        std::fs::create_dir_all(&models).map_err(|e| e.to_string())?;
        let pin = p::pin(PINS[0]).ok_or("no pin for the depth model")?;
        let bin = p::install(&pin, &|m| eprintln!("scriptvox: {m}"))?.remove(0);
        let to = models.join(&pin.bins[0]);
        let _ = std::fs::remove_file(&to);
        std::fs::hard_link(&bin, &to)
            .or_else(|_| std::fs::copy(&bin, &to).map(|_| ()))
            .map_err(|e| e.to_string())?;
        for (rel, body) in FILES {
            let f = d.join(rel);
            std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(f, body).map_err(|e| e.to_string())?;
        }
        p::prepare_worker(&d, &|m| eprintln!("scriptvox: {m}"))
    };
    match run() {
        Ok(()) => done(),
        Err(e) => crate::doctor::setup_failure(e),
    }
}

pub struct Args {
    pub input: PathBuf,
    pub out: Option<PathBuf>,
    pub layers: Option<u32>,
    pub use_system: bool,
}

fn fail(e: Exit, msg: impl Into<String>, fix: impl Into<String>) -> Envelope {
    Envelope::fail("depth", e, msg, Some(fix.into()))
}

fn plugin() -> Result<Command, String> {
    let d = dir();
    let mut c = p::plugin_command(&d, "scriptvox_depth")?;
    c.env("PYTHONPATH", &d)
        .env("CUDA_VISIBLE_DEVICES", "")
        .arg("--model")
        .arg(model());
    Ok(c)
}

/// The last line the plugin said that is not empty.
fn last_line(said: &str) -> String {
    said.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("no message")
        .to_string()
}

/// The output folder with no `--out` (`--plan` names it too).
pub fn default_out() -> PathBuf {
    PathBuf::from("scriptvox-out").join("depth")
}

pub fn run(a: Args) -> Envelope {
    if !a.input.is_file() {
        return fail(
            Exit::Usage,
            format!("{} is not a file", a.input.display()),
            "Give a picture or a clip that exists.",
        );
    }
    if let Some(n) = a.layers.filter(|n| !(2..=8).contains(n)) {
        return fail(
            Exit::Usage,
            format!("--layers {n}: give 2 to 8"),
            "For example --layers 3: far, middle, near.",
        );
    }
    if let Some(env) = crate::media_gate::refuse("depth", [&a.input]) {
        return env;
    }
    let still = match crate::media_gate::check(&a.input).map(|k| k.kind) {
        Ok(crate::media_gate::Kind::Picture) => true,
        Ok(crate::media_gate::Kind::Clip) => false,
        _ => {
            return fail(
                Exit::Usage,
                "the input has no picture",
                "Give a picture (PNG, JPEG, WebP) or a video.",
            )
        }
    };
    if !still && a.layers.is_some() {
        return fail(
            Exit::Usage,
            "--layers takes a picture, not a clip",
            "Take one frame first: scriptvox snapshot <video> --at <s>, then scriptvox depth <frame.png> --layers 3.",
        );
    }
    if !ready() {
        let action = "Run `scriptvox setup depth` (about 100 MB of model and 300 MB of Python packages on disk, once; Apache-2.0).";
        let mut env = fail(Exit::NeedsInput, "the depth part is not installed", action);
        env.needs_input =
            vec![json!({"field": "setup", "kind": "install", "human_action": action})];
        return env;
    }
    let out = a.out.clone().unwrap_or_else(default_out);
    if let Err(e) = std::fs::create_dir_all(&out) {
        return fail(
            Exit::Error,
            format!("{}: {e}", out.display()),
            "Give an --out folder that can be written.",
        );
    }
    let started = std::time::Instant::now();
    let mut env = if still {
        picture(&a, &out)
    } else {
        clip(&a, &out)
    };
    env.metrics.insert(
        "seconds".into(),
        json!((started.elapsed().as_secs_f64() * 10.0).round() / 10.0),
    );
    env
}

fn ok(model: &Value) -> Envelope {
    Envelope::ok("depth")
        .with("nearness", json!("0 is far, the top value is near (the model gives relative inverse depth, not metres)"))
        .with("model", model.clone())
        .with("licence", json!(LICENCE))
}

fn model_row() -> Value {
    p::pin(PINS[0]).map_or(Value::Null, |p| {
        json!({"name": p.name, "revision": p.version, "sha256": p.sha256, "licence": p.licence})
    })
}

fn picture(a: &Args, out: &Path) -> Envelope {
    let abs = |f: &Path| std::path::absolute(f).unwrap_or(f.to_path_buf());
    let mut c = match plugin() {
        Ok(c) => c,
        Err(e) => return fail(Exit::Error, e, "Run `scriptvox setup depth` again."),
    };
    c.arg("--image")
        .arg(abs(&a.input))
        .arg("--out")
        .arg(abs(out));
    if let Some(n) = a.layers {
        c.arg("--layers").arg(n.to_string());
    }
    let o = match c.stdin(Stdio::null()).output() {
        Ok(o) => o,
        Err(e) => {
            return fail(
                Exit::Error,
                format!("cannot start the depth plugin: {e}"),
                "Run `scriptvox setup depth` again.",
            )
        }
    };
    let said = String::from_utf8_lossy(&o.stderr);
    let res: Value = match serde_json::from_slice(&o.stdout) {
        Ok(v) if o.status.success() => v,
        _ => {
            return fail(
                Exit::Error,
                format!("the depth plugin failed: {}", last_line(&said)),
                "Give a picture that opens; if it fails again, report it with this message.",
            )
        }
    };
    let mut env = ok(&model_row());
    env.artifacts.insert("depth".into(), res["depth"].clone());
    env.metrics.insert("width".into(), res["width"].clone());
    env.metrics.insert("height".into(), res["height"].clone());
    env.metrics.insert("bits".into(), json!(16));
    if let Some(l) = res.get("layers") {
        env.artifacts
            .insert("layers_json".into(), res["layers_json"].clone());
        env = env.with("layers", l.clone());
        env = env.with(
            "layers_note",
            json!("Layer 0 is the far band, filled behind the nearer bands (a clean plate). The others are their band only, with a soft alpha. near_from and near_to are nearness from 0 (far) to 1 (near)."),
        );
    }
    env
}

fn clip(a: &Args, out: &Path) -> Envelope {
    let ff = match crate::engine_ffmpeg::Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("depth", e),
    };
    match ff.video_duration(&a.input) {
        Ok(s) if s <= MAX_S => {}
        Ok(s) => {
            return fail(
                Exit::Usage,
                format!("the clip is {s:.1} s; a depth clip takes up to {MAX_S} s"),
                "Cut the part you need first: scriptvox edit <video> --cut <from>-<to>.",
            )
        }
        Err(e) => return fail(Exit::Usage, e, "Give a video that plays."),
    }
    let Some((sw, sh)) = ff.shown_size(&a.input) else {
        return fail(
            Exit::Usage,
            "the clip has no picture size",
            "Give a video that opens.",
        );
    };
    // The model reads 518 px on the short side: a frame wider than 960 px gives no more depth, only more to move.
    let w = 960u32.min(sw) / 2 * 2;
    let h = ((f64::from(sh) * f64::from(w) / f64::from(sw.max(1))) / 2.0).round() as u32 * 2;
    let stem = a
        .input
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let dst = out.join(format!("{stem}.depth.mp4"));
    let fps = ff.frame_rate(&a.input).unwrap_or(30.0);
    let r = pipe(&ff, &a.input, (w, h), fps, &dst);
    match r {
        Ok(frames) => {
            let mut env = ok(&model_row());
            env.artifacts.insert(
                "depth".into(),
                json!(std::path::absolute(&dst).unwrap_or(dst)),
            );
            env.metrics.insert("frames".into(), json!(frames));
            env.metrics.insert("width".into(), json!(w));
            env.metrics.insert("height".into(), json!(h));
            env.metrics.insert("bits".into(), json!(8));
            env.with(
                "range",
                json!("a running range over the clip (the 1st to 99th percentile, eased frame to frame), so a thing keeps its shade"),
            )
        }
        Err(e) => {
            let _ = std::fs::remove_file(crate::engine_ffmpeg::part_path(&dst));
            fail(
                Exit::Error,
                e,
                "Run the same command again; if it fails again, report it with this message.",
            )
        }
    }
}

/// FFmpeg decodes, the plugin gives a gray depth frame per frame, FFmpeg encodes. The number of frames.
fn pipe(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    input: &Path,
    (w, h): (u32, u32),
    fps: f64,
    dst: &Path,
) -> Result<u64, String> {
    let quiet = ["-hide_banner", "-nostdin", "-loglevel", "error", "-y"];
    let mut dec = ff
        .command()
        .args(quiet)
        .args(crate::media_gate::input(input)?)
        .args(["-map", "0:v:0", "-vf"])
        .arg(format!("scale={w}:{h}"))
        .args(["-f", "rawvideo", "-pix_fmt", "bgr24", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start FFmpeg: {e}"))?;
    let mut worker = plugin()?;
    worker
        .arg("--size")
        .arg(format!("{w}x{h}"))
        .arg("--clip")
        .stdin(dec.stdout.take().ok_or("no frames")?)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut worker = worker
        .spawn()
        .map_err(|e| format!("cannot start the depth plugin: {e}"))?;
    let part = crate::engine_ffmpeg::part_path(dst);
    let (enc, _) = ff.pick_encoder()?;
    let enc_out = ff
        .command()
        .args(quiet)
        .args([
            "-f",
            "rawvideo",
            "-pix_fmt",
            "gray",
            "-s",
            &format!("{w}x{h}"),
        ])
        .args(["-r", &format!("{fps:.6}"), "-i", "pipe:0"])
        .args(enc.args())
        .args([
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ])
        .arg(&part)
        .stdin(worker.stdout.take().ok_or("no depth frames")?)
        .stderr(Stdio::piped())
        .output();
    finish(&mut worker, Some(dec), enc_out, &part, dst)
}

/// Wait for the plugin, check FFmpeg, move the part into place. The plugin's frame count.
fn finish(
    worker: &mut std::process::Child,
    dec: Option<std::process::Child>,
    enc: std::io::Result<std::process::Output>,
    part: &Path,
    dst: &Path,
) -> Result<u64, String> {
    let mut said = String::new();
    if let Some(mut e) = worker.stderr.take() {
        let _ = e.read_to_string(&mut said);
    }
    let ws = worker.wait().map_err(|e| e.to_string());
    if let Some(mut d) = dec {
        let _ = d.kill();
        let _ = d.wait();
    }
    if !ws?.success() {
        return Err(format!("the depth plugin failed: {}", last_line(&said)));
    }
    match enc {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            return Err(format!(
                "FFmpeg failed: {}",
                last_line(&String::from_utf8_lossy(&o.stderr))
            ))
        }
        Err(e) => return Err(format!("cannot start FFmpeg: {e}")),
    }
    std::fs::rename(part, dst).map_err(|e| e.to_string())?;
    let last: Value = serde_json::from_str(&last_line(&said)).unwrap_or_default();
    Ok(last["frames"].as_u64().unwrap_or(0))
}

/// A camera turn of a picture by depth (`edit-image --angle from_left|from_right`): the picture as seen from a camera
/// that walked up to `degrees` around the subject (> 0 to the left), less when the gaps would pass a fifth of the
/// picture, written to `dir`. The warped picture (gaps pre-filled), the mask of the gaps (white), and the turn reached:
/// `degrees`, `asked`, `parallax` (how far near things moved against the subject, a share of the width) and `holes`
/// (the share of the picture in gaps).
pub fn turn(picture: &Path, degrees: f64, dir: &Path) -> Result<(PathBuf, PathBuf, Value), String> {
    let abs = |f: &Path| std::path::absolute(f).unwrap_or(f.to_path_buf());
    let o = plugin()?
        .arg("--image")
        .arg(abs(picture))
        .arg("--out")
        .arg(abs(dir))
        .arg("--turn")
        .arg(format!("{degrees}"))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot start the depth plugin: {e}"))?;
    let res: Value = serde_json::from_slice(&o.stdout)
        .ok()
        .filter(|_| o.status.success())
        .ok_or_else(|| {
            format!(
                "the depth plugin failed: {}",
                last_line(&String::from_utf8_lossy(&o.stderr))
            )
        })?;
    let path = |k: &str| {
        res[k]
            .as_str()
            .map(PathBuf::from)
            .ok_or(format!("the depth plugin gave no {k}"))
    };
    let num = |k: &str, or: f64| res[k].as_f64().unwrap_or(or);
    let reached = json!({"degrees": num("degrees", degrees).abs(), "asked": degrees.abs(),
        "parallax": num("parallax", 0.0), "holes": num("holes", 0.0)});
    Ok((path("turn")?, path("mask")?, reached))
}

/// A depth camera move on a picture, as a clip of `seconds` at the frame size and rate of the video (`make`). The
/// picture is fitted to the frame as the renderer fits it, split in 3 layers by depth, and the layers move apart.
pub fn move_clip(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    picture: &Path,
    spec: &str,
    (w, h): (u32, u32),
    seconds: f64,
    fps: u32,
    dst: &Path,
) -> Result<(), String> {
    let (name, focus) = depth_move(spec).ok_or(format!("{spec} has no depth form"))?;
    let mut worker = plugin()?;
    worker
        .arg("--image")
        .arg(std::path::absolute(picture).unwrap_or(picture.to_path_buf()))
        .args(["--move", name, "--layers", "3"])
        .arg("--size")
        .arg(format!("{w}x{h}"))
        .arg("--seconds")
        .arg(format!("{seconds:.3}"))
        .arg("--fps")
        .arg(fps.to_string());
    if let Some(f) = focus {
        worker.arg("--focus").arg(f);
    }
    let mut worker = worker
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start the depth plugin: {e}"))?;
    let part = crate::engine_ffmpeg::part_path(dst);
    let (enc, _) = ff.pick_encoder()?;
    let enc_out = ff
        .command()
        .args(["-hide_banner", "-nostdin", "-loglevel", "error", "-y"])
        .args([
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgr24",
            "-s",
            &format!("{w}x{h}"),
        ])
        .args(["-r", &fps.to_string(), "-i", "pipe:0"])
        .args(enc.args())
        .args(["-pix_fmt", "yuv420p", "-f", "mp4"])
        .arg(&part)
        .stdin(worker.stdout.take().ok_or("no frames")?)
        .stderr(Stdio::piped())
        .output();
    finish(&mut worker, None, enc_out, &part, dst).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pin_is_there_and_only_two_moves_have_a_depth_form() {
        let pin = p::pin(PINS[0]).expect("depth pin");
        assert_eq!(pin.sha256.len(), 64);
        assert_eq!(pin.licence, "Apache-2.0");
        assert!(pin.url.contains("/resolve/") && pin.url.contains("4472b73"));
        assert_eq!(depth_move("dolly_zoom"), Some(("dolly_zoom", None)));
        assert_eq!(
            depth_move("parallax@0.4,0.5"),
            Some(("parallax", Some("0.4,0.5")))
        );
        assert_eq!(depth_move("push_in"), None);
        assert_eq!(
            depth_move("dolly_in@0.3,0.6"),
            Some(("dolly_in", Some("0.3,0.6")))
        );
        for m in MOVES {
            assert!(crate::media::CAMERAS.iter().any(|(n, _)| *n == m), "{m}");
        }
    }
}
