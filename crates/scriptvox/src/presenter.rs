//! `scriptvox presenter` and `setup presenter` (docs/specs/presenter.md). A talking head from one picture and a voice:
//! SadTalker on this machine's CPU, in a separate plugin process. Scene `presenter` of `make` uses the same clip.

use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::provision as p;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The code (an archive, run unchanged), the 256 px model, the mapping net of the full-picture mode, and the face
/// finder and landmark weights that the code loads from `./gfpgan/weights`.
pub const PINS: [&str; 5] = [
    "presenter-sadtalker-code",
    "presenter-sadtalker-256",
    "presenter-sadtalker-mapping",
    "presenter-face-detection",
    "presenter-face-landmarks",
];

/// The plugin sources (Apache-2.0, own code; a separate process for its Python packages).
pub const FILES: &[(&str, &str)] = &[
    (
        "pyproject.toml",
        include_str!("../../../plugins/presenter/pyproject.toml"),
    ),
    (
        "uv.lock",
        include_str!("../../../plugins/presenter/uv.lock"),
    ),
    (
        "scriptvox_presenter/__init__.py",
        include_str!("../../../plugins/presenter/scriptvox_presenter/__init__.py"),
    ),
    (
        "scriptvox_presenter/__main__.py",
        include_str!("../../../plugins/presenter/scriptvox_presenter/__main__.py"),
    ),
];

pub const LICENCE: &str = "SadTalker code: Apache-2.0 (Tencent). Its 256 px model and mapping net: MIT (the authors' Hugging Face card). Face finder: MIT (Pytorch_Retinaface). Face landmarks: Apache-2.0 (AdaptiveWingLoss).";

/// The label in the MP4 `description` tag of every result.
pub const LABEL: &str = "Talking head made with ScriptVox from one picture";

/// The model's own frame rate.
pub const FPS: f64 = 25.0;
/// The longest voice: 750 frames, about 55 minutes on 4 threads.
pub const MAX_S: f64 = 30.0;
/// The largest picture: the model pastes the face back into it on every frame.
const MAX_PIXELS: u64 = 2_000_000;
/// Measured 3 Dec 2026 on 4 threads at `nice 19` on a busy 12-core machine: 4.3 s a frame, and about 40 s to load.
const SECS_PER_FRAME: f64 = 4.5;
const LOAD_S: f64 = 40.0;

pub fn dir() -> PathBuf {
    p::data_dir()
        .join("plugins")
        .join("presenter")
        .join(format!(
            "{}-{:016x}",
            env!("CARGO_PKG_VERSION"),
            p::fnv(FILES)
        ))
}

/// The folder the plugin runs in: the two model files, and the face weights in `gfpgan/weights`.
fn checkpoints() -> PathBuf {
    dir().join("models")
}

fn model_path(pin: &str) -> PathBuf {
    let bin = p::pin(pin).map(|p| p.bins[0].clone()).unwrap_or_default();
    if pin.starts_with("presenter-face-") {
        checkpoints().join("gfpgan").join("weights").join(bin)
    } else {
        checkpoints().join(bin)
    }
}

/// The unpacked SadTalker code.
fn code() -> Option<PathBuf> {
    let b = p::installed(&p::pin(PINS[0])?)?;
    b[0].parent().map(Path::to_path_buf)
}

pub fn ready() -> bool {
    dir().join(".scriptvox-ready").is_file()
        && code().is_some()
        && PINS[1..].iter().all(|n| model_path(n).is_file())
}

/// Seconds the CPU takes for a voice of this length (the first run of a session also loads the model).
pub fn estimate_s(audio_s: f64) -> f64 {
    ((audio_s * FPS).ceil() * SECS_PER_FRAME + LOAD_S).round()
}

/// `SCRIPTVOX_PRESENTER_THREADS`, else half the cores, at most 4.
fn threads() -> usize {
    std::env::var("SCRIPTVOX_PRESENTER_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4))
        })
}

/// `setup presenter`: the pinned code and weights (checked by sha256), the plugin files and its Python packages.
pub fn setup(dry_run: bool, pending: Vec<p::Pin>) -> Envelope {
    let done = || {
        Envelope::ok("setup")
            .with("presenter", json!("installed"))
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
                json!("The Python packages of the plugin come on top, through uv: about 1 GB on disk (PyTorch for the CPU), and Python 3.12 if uv has none yet."),
            );
    }
    let run = || -> Result<(), String> {
        let d = dir();
        for n in PINS {
            let pin = p::pin(n).ok_or(format!("no pin for {n}"))?;
            let bin = p::install(&pin, &|m| eprintln!("scriptvox: {m}"))?.remove(0);
            if n == PINS[0] {
                continue;
            }
            let to = model_path(n);
            std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(&to);
            std::fs::hard_link(&bin, &to)
                .or_else(|_| std::fs::copy(&bin, &to).map(|_| ()))
                .map_err(|e| e.to_string())?;
        }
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

/// The answer when the part is not there: exit 10, an `install` item.
pub fn not_ready(cmd: &str) -> Envelope {
    let action = "Run `scriptvox setup presenter` (about 1.2 GB of models and 1 GB of Python packages on disk, once).";
    let mut env = Envelope::fail(
        cmd,
        Exit::NeedsInput,
        "the presenter part is not installed",
        Some(action.into()),
    );
    env.needs_input = vec![json!({"field": "setup", "kind": "install", "human_action": action})];
    env
}

/// Checks of the picture before any work: a picture, not too large.
pub fn check_picture(ff: &crate::engine_ffmpeg::Ffmpeg, picture: &Path) -> Result<(), String> {
    if crate::media_gate::check(picture).map(|k| k.kind) != Ok(crate::media_gate::Kind::Picture) {
        return Err(format!(
            "{} is not a picture (PNG, JPEG, WebP)",
            picture.display()
        ));
    }
    let (w, h) = ff
        .shown_size(picture)
        .ok_or_else(|| format!("{} has no picture size", picture.display()))?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(format!(
            "{} is {w}x{h}; the presenter takes up to 2 megapixels",
            picture.display()
        ));
    }
    Ok(())
}

/// The model's clip of `picture` speaking `audio`, then encoded to `out` (H.264, even size, with the label). With
/// `sound`, the audio goes in the file too. Returns the frame count.
pub fn clip(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    picture: &Path,
    audio: &Path,
    still: bool,
    sound: bool,
    out: &Path,
) -> Result<u64, String> {
    let abs = |f: &Path| std::path::absolute(f).unwrap_or(f.to_path_buf());
    let code = code().ok_or("the presenter code is not installed")?;
    // Beside the result, removed at the end.
    let work = Work(abs(out).with_extension("presenter-work"));
    let _ = std::fs::remove_dir_all(&work.0);
    std::fs::create_dir_all(&work.0).map_err(|e| e.to_string())?;
    let d = dir();
    let mut c = p::plugin_command(&d, "scriptvox_presenter")?;
    // The model muxes its own result with `ffmpeg` from PATH: the pinned one goes first.
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = ff
        .ffmpeg
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    dirs.extend(std::env::split_paths(&path));
    c.env("PYTHONPATH", &d)
        .env("CUDA_VISIBLE_DEVICES", "")
        .env(
            "PATH",
            std::env::join_paths(dirs).map_err(|e| e.to_string())?,
        )
        .arg("--sadtalker")
        .arg(&code)
        .arg("--checkpoints")
        .arg(checkpoints())
        .arg("--picture")
        .arg(abs(picture))
        .arg("--audio")
        .arg(abs(audio))
        .arg("--out")
        .arg(work.0.as_path())
        .arg("--threads")
        .arg(threads().to_string());
    if still {
        c.arg("--still");
    }
    let o = c
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("cannot start the presenter plugin: {e}"))?;
    let said = String::from_utf8_lossy(&o.stderr);
    let last = said
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('{'))
        .unwrap_or("");
    let res: Value = serde_json::from_str(last).unwrap_or(Value::Null);
    let made = work.0.as_path().join("presenter.mp4");
    if !o.status.success() || !made.is_file() {
        let why = res["error"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| {
                said.lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("no message")
                    .to_string()
            });
        return Err(format!("the presenter plugin failed: {why}"));
    }
    let part = crate::engine_ffmpeg::part_path(out);
    let mut args: Vec<String> = vec!["-i".into(), made.to_string_lossy().into()];
    if sound {
        args.extend(["-i".into(), abs(audio).to_string_lossy().into()]);
    }
    args.extend(["-map".into(), "0:v:0".into()]);
    if sound {
        args.extend([
            "-map".into(),
            "1:a:0".into(),
            "-c:a".into(),
            "aac".into(),
            "-shortest".into(),
        ]);
    } else {
        args.push("-an".into());
    }
    args.extend(
        [
            "-vf",
            "scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p",
            "-r",
            "25",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "18",
            "-metadata",
        ]
        .map(String::from),
    );
    args.push(format!(
        "description={LABEL}. AI-made: the person did not say these words on camera."
    ));
    args.push(format!("file:{}", abs(&part).display()));
    ff.run(work.0.as_path(), &args, None).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })?;
    std::fs::rename(&part, out).map_err(|e| e.to_string())?;
    Ok(res["frames"].as_u64().unwrap_or(0))
}

struct Work(PathBuf);

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Args {
    pub picture: PathBuf,
    pub audio: PathBuf,
    pub out: Option<PathBuf>,
    pub still: bool,
    pub generated: bool,
    pub own: bool,
    pub consent: Option<PathBuf>,
    pub use_system: bool,
}

fn fail(e: Exit, msg: impl Into<String>, fix: impl Into<String>) -> Envelope {
    Envelope::fail("presenter", e, msg, Some(fix.into()))
}

/// The fix of a `check_picture` error (`--plan` gives it too).
pub const PICTURE_FIX: &str =
    "Give a picture with one face, up to 2 megapixels (for example 1024x1024).";

/// The output with no `--out` (`--plan` names it too).
pub fn default_out(picture: &Path) -> PathBuf {
    let stem = picture.file_stem().unwrap_or_default().to_string_lossy();
    PathBuf::from("scriptvox-out").join(format!("{stem}-presenter.mp4"))
}

/// Whose face the picture is, before any work (`--plan` checks it too). `Err` is the refusal to give.
pub fn consent(
    picture: &Path,
    generated: bool,
    own: bool,
    consent: Option<&Path>,
) -> Result<serde_json::Value, Box<Envelope>> {
    crate::faces::consent_of("presenter", "a presenter", picture, generated, own, consent)
}

pub fn run(a: Args) -> Envelope {
    for f in [&a.picture, &a.audio] {
        if !f.is_file() {
            return fail(
                Exit::Usage,
                format!("{} is not a file", f.display()),
                "Give a path that exists.",
            );
        }
    }
    if let Some(env) = crate::media_gate::refuse("presenter", [&a.picture, &a.audio]) {
        return env;
    }
    let consent = match consent(&a.picture, a.generated, a.own, a.consent.as_deref()) {
        Ok(c) => c,
        Err(env) => return *env,
    };
    let out = a.out.clone().unwrap_or_else(|| default_out(&a.picture));
    let o = out.to_string_lossy();
    if o.starts_with('-')
        || o.contains("://")
        || o.split_once(':').is_some_and(|(s, _)| s.len() > 1)
    {
        return fail(
            Exit::Usage,
            format!("--out {o} is not a file path"),
            "Give a plain path such as clips/talk.mp4.",
        );
    }
    if out.extension().and_then(|e| e.to_str()) != Some("mp4") {
        return fail(
            Exit::Usage,
            "--out must end in .mp4",
            "For example --out talk.mp4.",
        );
    }
    let ff = match crate::engine_ffmpeg::Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("presenter", e),
    };
    if let Err(e) = check_picture(&ff, &a.picture) {
        return fail(Exit::Usage, e, PICTURE_FIX);
    }
    let secs = match ff.duration(&a.audio) {
        Ok(s) if s > 0.0 && s <= MAX_S => s,
        Ok(s) => {
            return fail(
                Exit::Usage,
                format!("the audio is {s:.1} s; the presenter takes up to {MAX_S} s"),
                "Cut the voice into parts of 30 s or less, or use scene `presenter` in a brief: one clip per scene.",
            )
        }
        Err(e) => return fail(Exit::Usage, e, "Give an audio file that plays."),
    };
    if !ready() {
        return not_ready("presenter");
    }
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        if let Err(e) = std::fs::create_dir_all(d) {
            return fail(
                Exit::Error,
                format!("{}: {e}", d.display()),
                "Give an --out in a folder that can be written.",
            );
        }
    }
    let estimate = estimate_s(secs);
    eprintln!(
        "scriptvox: presenter, {:.0} frames, about {} min on {} CPU threads",
        (secs * FPS).ceil(),
        (estimate / 60.0).ceil(),
        threads()
    );
    let started = std::time::Instant::now();
    let frames = match clip(&ff, &a.picture, &a.audio, a.still, true, &out) {
        Ok(n) => n,
        Err(e) => {
            return fail(
                Exit::Error,
                e,
                "Give a picture with one clear face that looks at the camera; if it fails again, report it with this message.",
            )
        }
    };
    let out = std::path::absolute(&out).unwrap_or(out);
    let mut env = Envelope::ok("presenter")
        .with("output", json!(out))
        .with("consent", consent)
        .with("label", json!(LABEL))
        .with("model", json!(PINS.iter().filter_map(|n| p::pin(n)).map(|p| json!({"name": p.name, "version": p.version, "sha256": p.sha256, "licence": p.licence})).collect::<Vec<_>>()))
        .with("licence", json!(LICENCE));
    // Agent-first eval, 3 Dec night: the clip was only in `output`, not in `artifacts`.
    env.artifacts.insert("video".into(), json!(out));
    env.metrics.insert("frames".into(), json!(frames));
    env.metrics.insert("fps".into(), json!(FPS));
    env.metrics
        .insert("audio_s".into(), json!((secs * 100.0).round() / 100.0));
    env.metrics.insert("estimate_s".into(), json!(estimate));
    env.metrics.insert("threads".into(), json!(threads()));
    env.metrics.insert(
        "seconds".into(),
        json!((started.elapsed().as_secs_f64() * 10.0).round() / 10.0),
    );
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_are_there_and_the_estimate_grows_with_the_voice() {
        for n in PINS {
            let pin = p::pin(n).unwrap_or_else(|| panic!("no pin {n}"));
            assert_eq!(pin.sha256.len(), 64, "{n}");
            assert!(!pin.licence.is_empty(), "{n}");
        }
        assert!(model_path(PINS[3]).ends_with("gfpgan/weights/detection_Resnet50_Final.pth"));
        assert_eq!(estimate_s(10.0), 250.0 * SECS_PER_FRAME + LOAD_S);
        assert!(estimate_s(MAX_S) > estimate_s(1.0));
    }
}
