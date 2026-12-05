//! `scriptvox upscale <picture>` and `setup upscale-image` (docs/specs/upscale-image.md). One picture 2x or 4x larger,
//! or only in another format (png, jpg, webp). With the opt-in part, Real-ESRGAN x4plus on the CPU in a separate
//! plugin process; without it, FFmpeg Lanczos scaling. The result names the method used.

use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::provision as p;
use serde_json::json;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;

pub const PIN: &str = "upscale-realesrgan-x4plus";
pub const MODEL: &str = "real-esrgan-x4plus";
pub const LICENCE: &str = "BSD-3-Clause";

/// The largest input for the model: about 1 megapixel. Measured 3 Dec 2026 on 2 CPU threads: 256x256 in 19 s,
/// 512x512 in 92 s, so 1024x1024 is about 6 minutes on 2 threads (the plugin uses half the cores).
pub const MAX_MODEL_PIXELS: u64 = 1024 * 1024;
/// The largest side of a result (Lanczos too).
pub const MAX_SIDE: u32 = 16384;

/// The plugin sources (Apache-2.0; a separate process for torch).
pub const FILES: &[(&str, &str)] = &[
    (
        "pyproject.toml",
        include_str!("../../../plugins/upscale/pyproject.toml"),
    ),
    ("uv.lock", include_str!("../../../plugins/upscale/uv.lock")),
    (
        "scriptvox_upscale/__init__.py",
        include_str!("../../../plugins/upscale/scriptvox_upscale/__init__.py"),
    ),
    (
        "scriptvox_upscale/__main__.py",
        include_str!("../../../plugins/upscale/scriptvox_upscale/__main__.py"),
    ),
];

pub fn dir() -> PathBuf {
    p::data_dir().join("plugins").join("upscale").join(format!(
        "{}-{:016x}",
        env!("CARGO_PKG_VERSION"),
        p::fnv(FILES)
    ))
}

fn model_path() -> Option<PathBuf> {
    p::pin(PIN).map(|pin| dir().join("models").join(&pin.bins[0]))
}

pub fn ready() -> bool {
    dir().join(".scriptvox-ready").is_file() && model_path().is_some_and(|m| m.is_file())
}

/// `setup upscale-image`: the pinned weights (checked by sha256), the plugin files and its Python packages.
pub fn setup(dry_run: bool, pending: Vec<p::Pin>) -> Envelope {
    let done = || {
        Envelope::ok("setup")
            .with("upscale_image", json!("installed"))
            .with("model", json!(MODEL))
            .with("licence", json!(LICENCE))
    };
    if ready() {
        return done();
    }
    if dry_run {
        let pins: Vec<p::Pin> = pending.into_iter().chain(p::pin(PIN)).collect();
        return crate::doctor::setup_dry_run(&pins)
            .with("licence", json!(LICENCE))
            .with(
                "note",
                json!("The Python packages of the plugin come on top, through uv (about 800 MB on disk, torch for the CPU)."),
            );
    }
    let run = || -> Result<(), String> {
        let pin = p::pin(PIN).ok_or(format!("no pin for {PIN}"))?;
        let bin = p::install(&pin, &|m| eprintln!("scriptvox: {m}"))?.remove(0);
        let to = model_path().ok_or("no model path")?;
        std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&to);
        std::fs::hard_link(&bin, &to)
            .or_else(|_| std::fs::copy(&bin, &to).map(|_| ()))
            .map_err(|e| e.to_string())?;
        let d = dir();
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
    pub image: PathBuf,
    pub scale: u32,
    pub format: Option<String>,
    pub quality: u32,
    pub out: Option<PathBuf>,
    pub lanczos: bool,
    pub use_system: bool,
}

fn fail(e: Exit, msg: impl Into<String>, fix: impl Into<String>) -> Envelope {
    Envelope::fail("upscale", e, msg, Some(fix.into()))
}

/// `png`, `jpg` or `webp` from a name or an extension.
fn format_of(s: &str) -> Option<&'static str> {
    match s.to_ascii_lowercase().as_str() {
        "png" => Some("png"),
        "jpg" | "jpeg" => Some("jpg"),
        "webp" => Some("webp"),
        _ => None,
    }
}

/// The encoder arguments of a format. jpg: quality 100 is `-q:v 2` (best), 1 is 31 (worst).
fn encode_args(format: &str, quality: u32, alpha: bool) -> Vec<String> {
    let q = quality.clamp(1, 100);
    let a: Vec<&str> = match format {
        "png" => vec![
            "-c:v",
            "png",
            "-pix_fmt",
            if alpha { "rgba" } else { "rgb24" },
        ],
        "jpg" => vec!["-c:v", "mjpeg", "-pix_fmt", "yuvj444p"],
        _ => vec![
            "-c:v",
            "libwebp",
            "-pix_fmt",
            if alpha { "yuva420p" } else { "yuv420p" },
        ],
    };
    let mut a: Vec<String> = a.into_iter().map(String::from).collect();
    match format {
        "jpg" => a.extend(["-q:v".into(), (2 + (100 - q) * 29 / 99).to_string()]),
        "webp" => a.extend(["-quality".into(), q.to_string()]),
        _ => {}
    }
    a.extend(["-frames:v", "1", "-update", "1", "-f", "image2"].map(String::from));
    a
}

/// The output path and format: `--format`, else the extension of `--out`, else png. The default path is
/// `scriptvox-out/<stem>-x<scale>.<format>`. `--plan` calls it too. Err: (message, fix) of an exit 2.
pub fn output(
    image: &Path,
    out: Option<&Path>,
    format: Option<&str>,
    scale: u32,
) -> Result<(PathBuf, &'static str), (String, String)> {
    let out_ext = out
        .and_then(|o| o.extension())
        .map(|e| e.to_string_lossy().into_owned());
    let format = match (format, &out_ext) {
        (Some(f), _) => format_of(f).ok_or_else(|| {
            (
                format!("--format {f} is not png, jpg or webp"),
                "Give --format png, jpg or webp.".to_string(),
            )
        })?,
        (None, Some(e)) => format_of(e).unwrap_or("png"),
        (None, None) => "png",
    };
    if let Some(e) = out_ext.filter(|e| format_of(e) != Some(format)) {
        return Err((
            format!("--out ends in .{e}, the format is {format}"),
            format!("Give an --out that ends in .{format}, or --format to match it."),
        ));
    }
    let stem = image.file_stem().unwrap_or_default().to_string_lossy();
    let out = out.map_or_else(
        || PathBuf::from("scriptvox-out").join(format!("{stem}-x{scale}.{format}")),
        Path::to_path_buf,
    );
    Ok((out, format))
}

/// The size limits of a `w`x`h` picture: the largest side of the result, and 1 megapixel in for the model.
/// `--plan` calls it too. Err: (message, fix) of an exit 2.
pub fn size_check((w, h): (u32, u32), scale: u32, model: bool) -> Result<(), (String, String)> {
    let (ow, oh) = (w * scale, h * scale);
    if ow.max(oh) > MAX_SIDE {
        return Err((
            format!("the result would be {ow}x{oh}; the largest side is {MAX_SIDE}"),
            "Give --scale 2, or crop the part you need first.".into(),
        ));
    }
    if model && u64::from(w) * u64::from(h) > MAX_MODEL_PIXELS {
        return Err((
            format!("the picture is {w}x{h}; the model takes up to 1 megapixel (about 6 minutes on the CPU)"),
            "Crop the part you need first, or give --lanczos (fast, softer).".into(),
        ));
    }
    Ok(())
}

pub fn run(a: Args) -> Envelope {
    if let Some(o) = a.out.as_deref().filter(|o| not_a_plain_path(o)) {
        return fail(
            Exit::Usage,
            format!("--out {} is not a plain file path", o.display()),
            "Give a file path in this project, for example scriptvox-out/pic.png (no address, no leading -).",
        );
    }
    if !a.image.is_file() {
        return fail(
            Exit::Usage,
            format!("{} is not a file", a.image.display()),
            "Give a path that exists.",
        );
    }
    if let Some(env) = crate::media_gate::refuse("upscale", [&a.image]) {
        return env;
    }
    if crate::media_gate::check(&a.image).map(|k| k.kind) != Ok(crate::media_gate::Kind::Picture) {
        return fail(
            Exit::Usage,
            "the input is not a picture",
            "Give a PNG, JPEG, WebP or BMP. A clip goes through `scriptvox edit <clip> --enhance`.",
        );
    }
    if ![1, 2, 4].contains(&a.scale) {
        return fail(
            Exit::Usage,
            format!("--scale {} is not 1, 2 or 4", a.scale),
            "Give --scale 4, 2, or 1 (only the format changes).",
        );
    }
    if !(1..=100).contains(&a.quality) {
        return fail(
            Exit::Usage,
            format!("--quality {} is not 1 to 100", a.quality),
            "Give --quality from 1 to 100 (default 90).",
        );
    }
    let (out, format) = match output(&a.image, a.out.as_deref(), a.format.as_deref(), a.scale) {
        Ok(o) => o,
        Err((m, f)) => return fail(Exit::Usage, m, f),
    };
    let ff = match crate::engine_ffmpeg::Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("upscale", e),
    };
    let Some((w, h)) = ff.shown_size(&a.image) else {
        return fail(
            Exit::Usage,
            "the picture has no size",
            "Give a picture that opens.",
        );
    };
    let installed = ready();
    let model = a.scale > 1 && !a.lanczos && installed;
    if let Err((m, f)) = size_check((w, h), a.scale, model) {
        return fail(Exit::Usage, m, f);
    }
    let (ow, oh) = (w * a.scale, h * a.scale);
    let method = if model {
        MODEL
    } else if a.scale == 1 {
        "none"
    } else {
        "lanczos"
    };
    let alpha_in = ff.has_alpha(&a.image);
    let alpha = alpha_in && format != "jpg";
    if crate::engine_ffmpeg::same_file(&out, &a.image) {
        return fail(Exit::Usage, "--out is the input", "Give another --out.");
    }
    let mut part = out.clone().into_os_string();
    part.push(".part");
    // Absolute, so FFmpeg gets `file:<path>` below: never a protocol or an option.
    let part = std::path::absolute(PathBuf::from(part)).unwrap_or_default();
    // The folder and the file can be written, checked before the work (eval 3 Dec night: exit 1 after it).
    let writable = out
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::File::create(&part))
        .and_then(|_| std::fs::remove_file(&part));
    if let Err(e) = writable {
        return fail(
            Exit::Usage,
            format!("--out {}: {e}", out.display()),
            "Give an --out in a folder you can write, for example scriptvox-out/big.png.",
        );
    }
    let started = std::time::Instant::now();
    let done = if model {
        with_model(
            &ff,
            &a.image,
            &part,
            (w, h),
            (ow, oh),
            format,
            a.quality,
            alpha,
        )
    } else {
        with_ffmpeg(&ff, &a.image, &part, (ow, oh), format, a.quality, alpha)
    };
    let tiles = match done.and_then(|t| {
        std::fs::rename(&part, &out)
            .map(|_| t)
            .map_err(|e| e.to_string())
    }) {
        Ok(t) => t,
        Err(e) => {
            // A half result never stays.
            let _ = std::fs::remove_file(&part);
            // Agent-first eval 3 Dec night: `--out /etc/x.png` said "run again".
            let fix = if e.contains("Permission denied") {
                "Give an --out in a folder you can write, for example scriptvox-out/big.png."
            } else {
                "Run the same command again; if it fails again, give --lanczos or report it with this message."
            };
            return fail(Exit::Error, e, fix);
        }
    };
    let mut env = Envelope::ok("upscale")
        .with("output", json!(out))
        .with("method", json!(method))
        .with("scale", json!(a.scale))
        .with("format", json!(format))
        .with("input_size", json!([w, h]))
        .with("output_size", json!([ow, oh]))
        .with(
            "alpha",
            json!(if alpha {
                "kept"
            } else if alpha_in {
                "dropped (jpg has none)"
            } else {
                "none"
            }),
        );
    // The agent's usual place for a made file (as `snapshot` gives it), an absolute path.
    let abs = std::path::absolute(&out).unwrap_or_else(|_| out.clone());
    env.artifacts.insert("image".into(), json!(abs));
    if model {
        let pin = p::pin(PIN);
        env = env.with(
            "model",
            json!({"name": MODEL, "file": pin.as_ref().map(|p| &p.bins[0]), "sha256": pin.as_ref().map(|p| &p.sha256),
                "licence": LICENCE, "device": "cpu", "tiles": tiles}),
        );
        if a.scale == 2 {
            env.findings.push(json!({"gate": "scale", "status": "pass",
                "detail": "the model gives 4x; the result is that, scaled to 2x with Lanczos"}));
        }
    } else if a.scale > 1 && !installed && !a.lanczos {
        env.findings.push(json!({"gate": "upscale_model", "status": "warn",
            "detail": "the model part is not installed: Lanczos scaling was used (softer)",
            "fix": "scriptvox setup upscale-image (about 67 MB of weights and 800 MB of packages, once)"}));
        env.next
            .push("scriptvox setup upscale-image --dry-run".into());
    }
    env.metrics.insert(
        "seconds".into(),
        json!((started.elapsed().as_secs_f64() * 10.0).round() / 10.0),
    );
    env.metrics.insert(
        "bytes".into(),
        json!(std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0)),
    );
    env
}

/// An `--out` that FFmpeg could read as an address (`http://`, `tcp:`) or an option (`-y`). One letter before `:` is
/// a Windows drive and stays allowed.
fn not_a_plain_path(o: &Path) -> bool {
    let s = o.to_string_lossy();
    let scheme = s.split_once(':').is_some_and(|(head, _)| {
        head.len() > 1
            && head
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    });
    s.starts_with('-') || scheme
}

/// An FFmpeg output on the file protocol only.
fn file_arg(path: &Path) -> String {
    format!("file:{}", path.display())
}

const QUIET: [&str; 5] = ["-hide_banner", "-nostdin", "-loglevel", "error", "-y"];

fn ffmpeg_failed(o: &std::process::Output) -> String {
    format!(
        "FFmpeg failed: {}",
        String::from_utf8_lossy(&o.stderr)
            .lines()
            .last()
            .unwrap_or("")
    )
}

/// Lanczos scaling (or none at scale 1), then the format.
fn with_ffmpeg(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    image: &Path,
    part: &Path,
    (ow, oh): (u32, u32),
    format: &str,
    quality: u32,
    alpha: bool,
) -> Result<u64, String> {
    let o = ff
        .command()
        .args(QUIET)
        .args(crate::media_gate::input(image)?)
        .args([
            "-vf",
            &format!("scale={ow}:{oh}:flags=lanczos+accurate_rnd+full_chroma_int"),
        ])
        .args(encode_args(format, quality, alpha))
        .arg(file_arg(part))
        .output()
        .map_err(|e| format!("cannot start FFmpeg: {e}"))?;
    if !o.status.success() {
        return Err(ffmpeg_failed(&o));
    }
    Ok(0)
}

/// The picture as rgb24 into the plugin, its 4x picture out to FFmpeg; at scale 2 FFmpeg halves it with Lanczos.
/// Alpha goes beside the model: the source alpha scaled with Lanczos and merged again.
#[allow(clippy::too_many_arguments)]
fn with_model(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    image: &Path,
    part: &Path,
    (w, h): (u32, u32),
    (ow, oh): (u32, u32),
    format: &str,
    quality: u32,
    alpha: bool,
) -> Result<u64, String> {
    let gate = crate::media_gate::input(image)?;
    let mut dec = ff
        .command()
        .args(QUIET)
        .args(&gate)
        .args([
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start FFmpeg: {e}"))?;
    let d = dir();
    let mut worker = p::plugin_command(&d, "scriptvox_upscale")?;
    worker
        .env("PYTHONPATH", &d)
        .env("CUDA_VISIBLE_DEVICES", "")
        .arg("--model")
        .arg(model_path().ok_or("no model path")?)
        .arg("--size")
        .arg(format!("{w}x{h}"))
        .stdin(dec.stdout.take().unwrap())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut worker = match worker.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = dec.kill();
            let _ = dec.wait();
            return Err(format!("cannot start the upscale plugin: {e}"));
        }
    };
    let scale = format!("scale={ow}:{oh}:flags=lanczos+accurate_rnd+full_chroma_int");
    let mut args: Vec<String> = [
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        &format!("{}x{}", w * 4, h * 4),
        "-i",
        "pipe:0",
    ]
    .map(String::from)
    .to_vec();
    if alpha {
        args.extend(gate);
        args.extend([
            "-filter_complex".into(),
            format!("[0:v]{scale}[c];[1:v]format=rgba,alphaextract,{scale}[a];[c][a]alphamerge"),
        ]);
    } else {
        args.extend(["-vf".into(), scale]);
    }
    args.extend(encode_args(format, quality, alpha));
    args.push(file_arg(part));
    let enc = ff
        .command()
        .args(QUIET)
        .args(args)
        .stdin(worker.stdout.take().unwrap())
        .stderr(Stdio::piped())
        .output();
    let mut said = String::new();
    if let Some(mut e) = worker.stderr.take() {
        let _ = e.read_to_string(&mut said);
    }
    let ws = worker.wait().map_err(|e| e.to_string());
    let _ = dec.kill();
    let _ = dec.wait();
    if !ws?.success() {
        let line = said
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("no message");
        return Err(format!("the upscale plugin failed: {line}"));
    }
    match enc {
        Ok(o) if o.status.success() => {}
        Ok(o) => return Err(ffmpeg_failed(&o)),
        Err(e) => return Err(format!("cannot start FFmpeg: {e}")),
    }
    let last: serde_json::Value = said
        .lines()
        .last()
        .and_then(|l| serde_json::from_str(l).ok())
        .unwrap_or_default();
    Ok(last["tiles"].as_u64().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_quality_map_to_encoder_flags() {
        assert_eq!(format_of("JPEG"), Some("jpg"));
        assert_eq!(format_of("gif"), None);
        let jpg = encode_args("jpg", 100, false);
        assert!(jpg.windows(2).any(|w| w == ["-q:v", "2"]), "{jpg:?}");
        assert!(encode_args("jpg", 1, false)
            .windows(2)
            .any(|w| w == ["-q:v", "31"]));
        assert!(encode_args("webp", 80, true)
            .windows(2)
            .any(|w| w == ["-pix_fmt", "yuva420p"]));
        assert!(encode_args("png", 90, true)
            .windows(2)
            .any(|w| w == ["-pix_fmt", "rgba"]));
        for bad in [
            "http://127.0.0.1:1/x.png",
            "tcp:h:1",
            "-y",
            "pipe:1",
            "file:x.png",
        ] {
            assert!(not_a_plain_path(Path::new(bad)), "{bad}");
        }
        for ok in ["x.png", "out/x.png", "/tmp/x.png", "C:\\x.png", "a-b.png"] {
            assert!(!not_a_plain_path(Path::new(ok)), "{ok}");
        }
        assert!(p::pin(PIN).is_some_and(|p| p.sha256.len() == 64 && p.licence == LICENCE));
    }
}
