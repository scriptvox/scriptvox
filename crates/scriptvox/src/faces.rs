//! `scriptvox face swap` and `setup faces` (MILESTONE-PARITY P11.1 and P11.5, docs/specs/face-swap.md).
//! The face of one picture goes on the largest face of a video or a picture, on this machine's CPU, in a separate
//! plugin process. Three rules are not optional: a consent kind before any work, a "face changed" label on every
//! result (no flag removes it), and the models' licence (non-commercial) on the result.
//!
//! `scriptvox face restore` and `setup face-restore` (docs/specs/face-restore.md): GFPGAN 1.4 on every face of a picture
//! or a clip, in the same plugin, with YuNet to find the faces. Its own part: it needs none of the swap models.

use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::provision as p;
use serde_json::json;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const PINS: [&str; 3] = ["faces-yunet", "faces-arcface", "faces-inswapper"];
/// The face restore part: the finder and GFPGAN 1.4.
pub const RESTORE_PINS: [&str; 2] = ["faces-yunet", "faces-gfpgan"];
pub const RESTORE_MODEL: &str = "gfpgan-1.4";
pub const RESTORE_LICENCE: &str = "GFPGAN 1.4: Apache-2.0 (Tencent ARC; its repository lists StyleGAN2 code under the NVIDIA licence and DFDNet code under CC BY-NC-SA 4.0). The ONNX export is FaceFusion's, whose repository names no licence. YuNet: MIT.";
/// Seconds a frame with one face: 1.9 measured 3 Dec 2026 (640x360, 2 CPU threads, nice 19, a busy machine). For the estimate.
pub const RESTORE_S_PER_FRAME: f64 = 2.0;
/// The most frames in one call: about 10 minutes at the rate above.
pub const RESTORE_MAX_FRAMES: u64 = 300;

/// The plugin sources (Apache-2.0; a separate process for its size and its Python packages).
pub const FILES: &[(&str, &str)] = &[
    (
        "pyproject.toml",
        include_str!("../../../plugins/faces/pyproject.toml"),
    ),
    ("uv.lock", include_str!("../../../plugins/faces/uv.lock")),
    (
        "scriptvox_faces/__init__.py",
        include_str!("../../../plugins/faces/scriptvox_faces/__init__.py"),
    ),
    (
        "scriptvox_faces/__main__.py",
        include_str!("../../../plugins/faces/scriptvox_faces/__main__.py"),
    ),
];

pub const LICENCE: &str = "YuNet: MIT. ArcFace and inswapper (InsightFace): for non-commercial research only. A result is not for business use.";

/// The longest video: about 0.65 s a frame on a laptop CPU (measured 19 Nov, 768x1344), so 60 s at 24 fps is about 15 minutes.
pub const MAX_S: f64 = 60.0;

/// The first words of the MP4 `description` tag of every result. `check` looks for them.
pub const LABEL: &str = "Face changed with ScriptVox";

pub fn dir() -> PathBuf {
    p::data_dir().join("plugins").join("faces").join(format!(
        "{}-{:016x}",
        env!("CARGO_PKG_VERSION"),
        p::fnv(FILES)
    ))
}

pub fn ready() -> bool {
    has(&PINS)
}

/// The face restore part is installed.
pub fn restore_ready() -> bool {
    has(&RESTORE_PINS)
}

fn has(pins: &[&str]) -> bool {
    dir().join(".scriptvox-ready").is_file()
        && pins
            .iter()
            .all(|n| dir().join("models").join(model_file(n)).is_file())
}

fn model_file(pin: &str) -> String {
    p::pin(pin).map(|p| p.bins[0].clone()).unwrap_or_default()
}

/// `setup faces`: the notice, the pinned models (checked by sha256), the plugin files and its Python packages.
pub fn setup(dry_run: bool, pending: Vec<p::Pin>) -> Envelope {
    let done = Envelope::ok("setup")
        .with("faces", json!("installed"))
        .with("licence", json!(LICENCE));
    install(&PINS, ready(), dry_run, pending, done, LICENCE)
}

/// `setup face-restore`: YuNet and GFPGAN 1.4 (about 340 MB) in the same plugin folder; no swap model.
pub fn setup_restore(dry_run: bool, pending: Vec<p::Pin>) -> Envelope {
    let done = Envelope::ok("setup")
        .with("face_restore", json!("installed"))
        .with("model", json!(RESTORE_MODEL))
        .with("licence", json!(RESTORE_LICENCE));
    install(
        &RESTORE_PINS,
        restore_ready(),
        dry_run,
        pending,
        done,
        RESTORE_LICENCE,
    )
}

fn install(
    pins: &[&str],
    ready: bool,
    dry_run: bool,
    pending: Vec<p::Pin>,
    done: Envelope,
    licence: &str,
) -> Envelope {
    if ready {
        return done;
    }
    if dry_run {
        let pins: Vec<p::Pin> = pending
            .into_iter()
            .chain(pins.iter().filter_map(|n| p::pin(n)))
            .collect();
        return crate::doctor::setup_dry_run(&pins)
            .with("licence", json!(licence))
            .with(
                "note",
                json!("The Python packages of the plugin come on top, through uv (about 120 MB)."),
            );
    }
    eprintln!("scriptvox: {licence}");
    let run = || -> Result<(), String> {
        let d = dir();
        let models = d.join("models");
        std::fs::create_dir_all(&models).map_err(|e| e.to_string())?;
        for n in pins {
            let pin = p::pin(n).ok_or(format!("no pin for {n}"))?;
            let bin = p::install(&pin, &|m| eprintln!("scriptvox: {m}"))?.remove(0);
            let to = models.join(&pin.bins[0]);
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
        Ok(()) => done,
        Err(e) => crate::doctor::setup_failure(e),
    }
}

pub struct Args {
    pub input: PathBuf,
    pub face: PathBuf,
    pub out: Option<PathBuf>,
    pub generated: bool,
    pub own: bool,
    pub consent: Option<PathBuf>,
    pub use_system: bool,
}

fn fail(e: Exit, msg: impl Into<String>, fix: impl Into<String>) -> Envelope {
    Envelope::fail("face", e, msg, Some(fix.into()))
}

/// The sha256 of a file, as hex.
fn sha256(f: &Path) -> Result<String, String> {
    use sha2::Digest;
    // ponytail: whole file in memory; a face picture or a consent file is small.
    let b = std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?;
    Ok(sha2::Sha256::digest(&b)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// True when a run of this project made this picture: a file beside a `<name>.job.json` of a model row, same bytes.
fn made_here(face_hash: &str) -> bool {
    let Ok(runs) = std::fs::read_dir(".scriptvox/runs") else {
        return false;
    };
    runs.flatten().any(|run| {
        let Ok(files) = std::fs::read_dir(run.path()) else {
            return false;
        };
        files.flatten().any(|f| {
            let name = f.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".job.json") else {
                return false;
            };
            ["png", "jpg", "jpeg", "webp"].iter().any(|ext| {
                let pic = run.path().join(format!("{stem}.{ext}"));
                pic.is_file() && sha256(&pic).is_ok_and(|h| h == face_hash)
            })
        })
    })
}

/// Whose face a picture is, before any work: `generated` (a picture a run of this project made), `own`, or a consent
/// file (kept as its sha256 only). Also used by `presenter` (docs/specs/presenter.md). `Err` is the answer to give.
pub fn consent_of(
    cmd: &str,
    what: &str,
    face: &Path,
    generated: bool,
    own: bool,
    consent: Option<&Path>,
) -> Result<serde_json::Value, Box<Envelope>> {
    let fail =
        |e: Exit, msg: String, fix: &str| Box::new(Envelope::fail(cmd, e, msg, Some(fix.into())));
    let face_hash =
        sha256(face).map_err(|e| fail(Exit::Usage, e, "Give a picture that can be read."))?;
    if generated {
        if !made_here(&face_hash) {
            return Err(fail(
                Exit::Usage,
                "--generated: no run of this project made this picture".into(),
                "Use a picture from a run in .scriptvox/runs (for example a character picture), or say --own or --consent <file>.",
            ));
        }
        return Ok(json!({"kind": "generated", "face_sha256": face_hash}));
    }
    if own {
        return Ok(
            json!({"kind": "own", "face_sha256": face_hash, "statement": "I state that this face is my own."}),
        );
    }
    if let Some(c) = consent {
        let h = sha256(c).map_err(|e| {
            fail(
                Exit::Usage,
                e,
                "Give the consent file of the person in the picture.",
            )
        })?;
        return Ok(json!({"kind": "consent", "face_sha256": face_hash, "proof_sha256": h}));
    }
    let action = format!(
        "Say whose face {} is: --generated (a picture ScriptVox made in this project), --own (your face) or --consent <file> (another person, with their consent).",
        face.display()
    );
    let mut env = fail(
        Exit::NeedsInput,
        format!("{what} needs to know whose face it is"),
        &action,
    );
    env.needs_input = vec![json!({"field": "consent", "kind": "consent", "human_action": action})];
    Err(env)
}

/// The output with no `--out` of `face swap` (`swap`) or `face restore`: a picture in gives a png, a clip an mp4.
/// `--plan` names it too.
pub fn default_out(input: &Path, swap: bool) -> PathBuf {
    let still =
        crate::media_gate::check(input).map(|k| k.kind) == Ok(crate::media_gate::Kind::Picture);
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let tag = if swap { "face" } else { "restored" };
    PathBuf::from("scriptvox-out").join(format!(
        "{stem}-{tag}.{}",
        if still { "png" } else { "mp4" }
    ))
}

/// Whose face `--face` is, before any work (`--plan` checks it too). `Err` is the refusal to give.
pub fn swap_consent(
    face: &Path,
    generated: bool,
    own: bool,
    consent: Option<&Path>,
) -> Result<serde_json::Value, Box<Envelope>> {
    consent_of("face", "a face swap", face, generated, own, consent)
}

pub fn swap(a: Args) -> Envelope {
    for f in [&a.input, &a.face] {
        if !f.is_file() {
            return fail(
                Exit::Usage,
                format!("{} is not a file", f.display()),
                "Give a path that exists.",
            );
        }
    }
    if let Some(env) = crate::media_gate::refuse("face", [&a.input, &a.face]) {
        return env;
    }
    if crate::media_gate::check(&a.face).map(|k| k.kind) != Ok(crate::media_gate::Kind::Picture) {
        return fail(
            Exit::Usage,
            "--face is not a picture",
            "Give a PNG, JPEG, WebP or BMP with one face.",
        );
    }
    let still = match crate::media_gate::check(&a.input).map(|k| k.kind) {
        Ok(crate::media_gate::Kind::Picture) => true,
        Ok(crate::media_gate::Kind::Clip) => false,
        _ => {
            return fail(
                Exit::Usage,
                "the input has no picture",
                "Give a video or a picture.",
            )
        }
    };

    // 1. Whose face: before any work.
    let consent = match swap_consent(&a.face, a.generated, a.own, a.consent.as_deref()) {
        Ok(c) => c,
        Err(env) => return *env,
    };

    // 2. The part is installed.
    if !ready() {
        let action = "Run `scriptvox setup faces` (about 730 MB, once; the models are for non-commercial use only).";
        let mut env = fail(
            Exit::NeedsInput,
            "the face swap part is not installed",
            action,
        );
        env.needs_input =
            vec![json!({"field": "setup", "kind": "install", "human_action": action})];
        return env;
    }
    let ff = match crate::engine_ffmpeg::Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("face", e),
    };
    if !still {
        match ff.video_duration(&a.input) {
            Ok(s) if s <= MAX_S => {}
            Ok(s) => {
                return fail(
                    Exit::Usage,
                    format!("the video is {s:.1} s; a face swap takes up to {MAX_S} s"),
                    "Cut the part you need first: scriptvox edit <video> --cut <from>-<to>.",
                )
            }
            Err(e) => return fail(Exit::Usage, e, "Give a video that plays."),
        }
    }
    let Some((w, h)) = ff.shown_size(&a.input) else {
        return fail(
            Exit::Usage,
            "the input has no picture size",
            "Give a video or a picture that opens.",
        );
    };
    let out = a.out.clone().unwrap_or_else(|| default_out(&a.input, true));
    if crate::engine_ffmpeg::same_file(&out, &a.input) {
        return fail(Exit::Usage, "--out is the input", "Give another --out.");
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
    let note = format!(
        "{LABEL} (consent: {}). AI-altered: the face is not the face that was filmed.",
        consent["kind"].as_str().unwrap_or("")
    );
    let started = std::time::Instant::now();
    let worker_args: Vec<std::ffi::OsString> = vec![
        "--face".into(),
        std::path::absolute(&a.face)
            .unwrap_or(a.face.clone())
            .into(),
    ];
    let (frames, swapped) = match run(
        &ff,
        &a.input,
        &out,
        still,
        (w, h),
        &worker_args,
        Some(&note),
    ) {
        Ok(last) => (
            last["frames"].as_u64().unwrap_or(0),
            last["swapped"].as_u64().unwrap_or(0),
        ),
        Err(e) => {
            // A half result never stays.
            let _ = std::fs::remove_file(crate::engine_ffmpeg::part_path(&out));
            if still {
                let _ = std::fs::remove_file(&out);
            }
            return *e;
        }
    };
    if swapped == 0 {
        let _ = std::fs::remove_file(&out);
        return fail(
            Exit::GateFailed,
            "no face was found in the input",
            "Give a video or picture with a face that faces the camera.",
        );
    }

    // 3. The label and the record, beside the result.
    let record = json!({
        "face_changed": true, "label": note, "consent": consent,
        "input": a.input, "input_sha256": sha256(&a.input).ok(), "output": out, "output_sha256": sha256(&out).ok(),
        "models": PINS.iter().filter_map(|n| p::pin(n)).map(|p| json!({"name": p.name, "sha256": p.sha256, "licence": p.licence})).collect::<Vec<_>>(),
        "licence": LICENCE, "commercial_ok": false, "frames": frames, "frames_with_face": swapped,
        "at": crate::run::now_utc(),
    });
    let rec = record_path(&out);
    if let Err(e) = std::fs::write(
        &rec,
        serde_json::to_string_pretty(&record).unwrap_or_default(),
    ) {
        let _ = std::fs::remove_file(&out);
        return fail(
            Exit::Error,
            format!("{}: {e}", rec.display()),
            "Give an --out in a folder that can be written.",
        );
    }
    let mut env = Envelope::ok("face")
        .with("output", json!(out))
        .with("record", json!(rec))
        .with("face_changed", json!(true))
        .with("consent", consent)
        .with("commercial_ok", json!(false))
        .with("licence", json!(LICENCE));
    artifact(&mut env, &out);
    env.metrics.insert("frames".into(), json!(frames));
    env.metrics
        .insert("frames_with_face".into(), json!(swapped));
    env.metrics.insert(
        "seconds".into(),
        json!((started.elapsed().as_secs_f64() * 10.0).round() / 10.0),
    );
    if swapped < frames {
        env.findings.push(json!({"gate": "face_found", "status": "warn",
            "detail": format!("{} of {frames} frames had no face and are as they were", frames - swapped)}));
    }
    env
}

pub struct RestoreArgs {
    pub input: PathBuf,
    pub out: Option<PathBuf>,
    pub strength: f64,
    pub use_system: bool,
}

/// `face restore`: every face of a picture or a clip through GFPGAN 1.4 on the CPU, the rest of the frame as it was.
pub fn restore(a: RestoreArgs) -> Envelope {
    if !a.input.is_file() {
        return fail(
            Exit::Usage,
            format!("{} is not a file", a.input.display()),
            "Give a path that exists.",
        );
    }
    if let Some(env) = crate::media_gate::refuse("face", [&a.input]) {
        return env;
    }
    let still = match crate::media_gate::check(&a.input).map(|k| k.kind) {
        Ok(crate::media_gate::Kind::Picture) => true,
        Ok(crate::media_gate::Kind::Clip) => false,
        _ => {
            return fail(
                Exit::Usage,
                "the input has no picture",
                "Give a video or a picture.",
            )
        }
    };
    if !(0.0..=1.0).contains(&a.strength) {
        return fail(
            Exit::Usage,
            format!("--strength {} is not 0 to 1", a.strength),
            "Give --strength from 0 (the input) to 1 (the model's face, the default).",
        );
    }
    if !restore_ready() {
        let action = "Run `scriptvox setup face-restore` (GFPGAN 1.4, about 340 MB, once).";
        let mut env = fail(
            Exit::NeedsInput,
            "the face restore part is not installed",
            action,
        );
        env.needs_input =
            vec![json!({"field": "setup", "kind": "install", "human_action": action})];
        env.next
            .push("scriptvox setup face-restore --dry-run".into());
        return env;
    }
    let ff = match crate::engine_ffmpeg::Ffmpeg::locate(a.use_system, true) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("face", e),
    };
    let frames_in = if still {
        1
    } else {
        match ff.video_duration(&a.input) {
            Ok(s) => (s * ff.frame_rate(&a.input).unwrap_or(30.0)).round() as u64,
            Err(e) => return fail(Exit::Usage, e, "Give a video that plays."),
        }
    };
    let estimate = (frames_in as f64 * RESTORE_S_PER_FRAME).round();
    if frames_in > RESTORE_MAX_FRAMES {
        return fail(
            Exit::Usage,
            format!(
                "the clip has about {frames_in} frames, about {:.0} minutes on the CPU; face restore takes up to {RESTORE_MAX_FRAMES} frames in one call",
                estimate / 60.0
            ),
            format!(
                "Cut the part with the face first: scriptvox edit <video> --from <s> --to <s> (up to {RESTORE_MAX_FRAMES} frames, about {:.0} minutes).",
                RESTORE_MAX_FRAMES as f64 * RESTORE_S_PER_FRAME / 60.0
            ),
        );
    }
    let Some((w, h)) = ff.shown_size(&a.input) else {
        return fail(
            Exit::Usage,
            "the input has no picture size",
            "Give a video or a picture that opens.",
        );
    };
    let out = a
        .out
        .clone()
        .unwrap_or_else(|| default_out(&a.input, false));
    if crate::engine_ffmpeg::same_file(&out, &a.input) {
        return fail(Exit::Usage, "--out is the input", "Give another --out.");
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
    if !still {
        eprintln!(
            "scriptvox: face restore of about {frames_in} frames, about {estimate:.0} s on the CPU"
        );
    }
    let note =
        "Faces restored with ScriptVox (GFPGAN 1.4). AI-altered: face detail is made by a model.";
    let worker_args: Vec<std::ffi::OsString> = vec![
        "--restore".into(),
        "--strength".into(),
        a.strength.to_string().into(),
    ];
    let started = std::time::Instant::now();
    let last = match run(&ff, &a.input, &out, still, (w, h), &worker_args, Some(note)) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(crate::engine_ffmpeg::part_path(&out));
            if still {
                let _ = std::fs::remove_file(&out);
            }
            return *e;
        }
    };
    let n = |k: &str| last[k].as_u64().unwrap_or(0);
    let (frames, restored) = (n("frames"), n("restored"));
    if restored == 0 {
        let _ = std::fs::remove_file(&out);
        return fail(
            Exit::GateFailed,
            if n("large") > 0 {
                "every face is larger than the model's 512 px crop; nothing to restore"
            } else {
                "no face was found in the input"
            },
            "Give a picture or a clip with a small or soft face that faces the camera.",
        );
    }
    let mut env = Envelope::ok("face")
        .with("output", json!(out))
        .with("method", json!(RESTORE_MODEL))
        .with("strength", json!(a.strength))
        .with("ai_altered", json!(note))
        .with(
            "models",
            json!(RESTORE_PINS.iter().filter_map(|n| p::pin(n)).map(|p| json!({"name": p.name, "file": p.bins[0], "sha256": p.sha256, "licence": p.licence})).collect::<Vec<_>>()),
        )
        .with("licence", json!(RESTORE_LICENCE));
    artifact(&mut env, &out);
    env.metrics.insert("frames".into(), json!(frames));
    env.metrics
        .insert("frames_with_face".into(), json!(restored));
    env.metrics.insert("faces".into(), json!(n("faces")));
    env.metrics
        .insert("faces_too_large".into(), json!(n("large")));
    env.metrics.insert("estimate_s".into(), json!(estimate));
    env.metrics.insert(
        "seconds".into(),
        json!((started.elapsed().as_secs_f64() * 10.0).round() / 10.0),
    );
    if restored < frames {
        env.findings.push(json!({"gate": "face_found", "status": "warn",
            "detail": format!("{} of {frames} frames had no face to restore and are as they were", frames - restored)}));
    }
    env.findings.push(json!({"gate": "identity", "status": "warn",
        "detail": "the model draws new face detail; the person can look younger, smoother or a little different. Compare a frame with the input, or give --strength 0.5 to keep more of it"}));
    env
}

/// `<out>.face.json`: the record of the change, beside the result.
pub fn record_path(out: &Path) -> PathBuf {
    let mut n = out
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    n.push(".face.json");
    out.with_file_name(n)
}

/// FFmpeg decodes to raw frames, the plugin changes them, FFmpeg encodes: two FFmpeg at most, no frames on disk.
/// `note` goes in a video's `description` tag. The plugin's last stderr line (JSON) is the answer.
fn run(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    input: &Path,
    out: &Path,
    still: bool,
    (w, h): (u32, u32),
    worker_args: &[std::ffi::OsString],
    note: Option<&str>,
) -> Result<serde_json::Value, Box<Envelope>> {
    let err = |m: String| {
        Box::new(fail(
            Exit::Error,
            m,
            "Run the same command again; if it fails again, report it with this message.",
        ))
    };
    let quiet = ["-hide_banner", "-nostdin", "-loglevel", "error", "-y"];
    let gate = |f: &Path| {
        crate::media_gate::input(f)
            .map_err(|e| Box::new(fail(Exit::Usage, e, "Give a plain video or picture.")))
    };
    let mut dec = ff
        .command()
        .args(quiet)
        .args(gate(input)?)
        .args([
            "-map", "0:v:0", "-f", "rawvideo", "-pix_fmt", "bgr24", "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| err(format!("cannot start FFmpeg: {e}")))?;
    let mut worker = plugin_command().map_err(err)?;
    worker
        .arg("--models")
        .arg(dir().join("models"))
        .args(worker_args)
        .arg("--size")
        .arg(format!("{w}x{h}"))
        .stdin(dec.stdout.take().unwrap())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut worker = worker
        .spawn()
        .map_err(|e| err(format!("cannot start the face plugin: {e}")))?;
    let part = if still {
        out.to_path_buf()
    } else {
        crate::engine_ffmpeg::part_path(out)
    };
    let size = format!("{w}x{h}");
    let mut enc_args: Vec<String> = ["-f", "rawvideo", "-pix_fmt", "bgr24", "-s", &size]
        .map(String::from)
        .to_vec();
    if still {
        enc_args.extend(["-i", "pipe:0", "-frames:v", "1"].map(String::from));
    } else {
        let fps = ff.frame_rate(input).unwrap_or(30.0);
        let (enc, _) = ff.pick_encoder().map_err(err)?;
        enc_args.extend([
            "-r".into(),
            format!("{fps:.6}"),
            "-i".into(),
            "pipe:0".into(),
        ]);
        enc_args.extend(gate(input)?);
        enc_args.extend(
            ["-map", "0:v", "-map", "1:a?", "-c:a", "aac", "-b:a", "160k"].map(String::from),
        );
        enc_args.extend(enc.args());
        enc_args.extend(["-pix_fmt", "yuv420p", "-movflags", "+faststart"].map(String::from));
        if let Some(note) = note {
            enc_args.extend(["-metadata".into(), format!("description={note}")]);
        }
        enc_args.extend(["-f".into(), "mp4".into()]);
    }
    enc_args.push(part.to_string_lossy().into_owned());
    let enc = ff
        .command()
        .args(quiet)
        .args(enc_args)
        .stdin(worker.stdout.take().unwrap())
        .stderr(Stdio::piped())
        .output();
    let mut said = String::new();
    if let Some(mut e) = worker.stderr.take() {
        let _ = e.read_to_string(&mut said);
    }
    let ws = worker.wait().map_err(|e| err(e.to_string()))?;
    let _ = dec.kill();
    let _ = dec.wait();
    let last: serde_json::Value = said
        .lines()
        .last()
        .and_then(|l| serde_json::from_str(l).ok())
        .unwrap_or_default();
    if ws.code() == Some(3) {
        return Err(Box::new(fail(
            Exit::Usage,
            "no face in the --face picture",
            "Give a picture with one clear face that faces the camera.",
        )));
    }
    if !ws.success() {
        let line = said
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("no message")
            .to_string();
        return Err(err(format!("the face plugin failed: {line}")));
    }
    match enc {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            return Err(err(format!(
                "FFmpeg failed: {}",
                String::from_utf8_lossy(&o.stderr)
                    .lines()
                    .last()
                    .unwrap_or("")
            )))
        }
        Err(e) => return Err(err(format!("cannot start FFmpeg: {e}"))),
    }
    if !still {
        std::fs::rename(&part, out).map_err(|e| err(e.to_string()))?;
    }
    Ok(last)
}

fn plugin_command() -> Result<Command, String> {
    let d = dir();
    let mut c = p::plugin_command(&d, "scriptvox_faces")?;
    c.env("PYTHONPATH", &d);
    Ok(c)
}

/// The label in a video's `description` tag, for `check`.
pub fn label_of(ff: &crate::engine_ffmpeg::Ffmpeg, video: &Path) -> Option<String> {
    let gate = crate::media_gate::input(video).ok()?;
    let o = Command::new(&ff.ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format_tags=description",
            "-of",
            "json",
        ])
        .args(gate)
        .output()
        .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).ok()?;
    v["format"]["tags"]["description"]
        .as_str()
        .filter(|d| d.starts_with(LABEL))
        .map(String::from)
}

/// (time, face boxes in pixels) every half second of a video.
pub type FacesAt = Vec<(f64, Vec<[f32; 4]>)>;

/// The faces of a video every half second, by YuNet in the faces part (no swap model is loaded): (time, boxes in
/// pixels of the video). For gate `face_text`. Frames go down to 640 wide for the finder.
pub fn detect(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    video: &Path,
    (w, h): (u32, u32),
) -> Result<FacesAt, String> {
    let dw = 640u32.min(w);
    let dh = ((h as f64 * dw as f64 / w.max(1) as f64) / 2.0).round() as u32 * 2;
    let mut dec = ff
        .command()
        .args(["-hide_banner", "-nostdin", "-loglevel", "error"])
        .args(crate::media_gate::input(video)?)
        .args([
            "-vf",
            &format!("fps=2,scale={dw}:{dh}"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgr24",
            "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start FFmpeg: {e}"))?;
    let mut finder = plugin_command()?;
    finder
        .arg("--models")
        .arg(dir().join("models"))
        .arg("--size")
        .arg(format!("{dw}x{dh}"))
        .arg("--detect")
        .stdin(dec.stdout.take().ok_or("no frames")?)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let o = finder
        .output()
        .map_err(|e| format!("cannot start the faces part: {e}"))?;
    let _ = dec.wait();
    if !o.status.success() {
        return Err("the faces part could not read the frames".into());
    }
    let k = w as f32 / dw as f32;
    Ok(String::from_utf8_lossy(&o.stdout)
        .lines()
        .enumerate()
        .map(|(i, l)| {
            let boxes: Vec<Vec<f32>> = serde_json::from_str(l).unwrap_or_default();
            (
                i as f64 / 2.0,
                boxes
                    .iter()
                    .filter(|b| b.len() >= 4)
                    .map(|b| [b[0] * k, b[1] * k, b[2] * k, b[3] * k])
                    .collect(),
            )
        })
        .collect())
}

/// The result as an absolute path in `artifacts` (`image` or `video`), where an agent reads it (agent-first eval, 3 Dec
/// night: it was only in `output`, which can be relative).
fn artifact(env: &mut Envelope, out: &Path) {
    let picture =
        crate::media_gate::check(out).map(|k| k.kind) == Ok(crate::media_gate::Kind::Picture);
    env.artifacts.insert(
        if picture { "image" } else { "video" }.into(),
        json!(std::path::absolute(out).unwrap_or(out.to_path_buf())),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pins_are_there_and_the_record_sits_beside_the_result() {
        for n in PINS.iter().chain(&RESTORE_PINS) {
            let pin = p::pin(n).unwrap_or_else(|| panic!("no pin {n}"));
            assert_eq!(pin.sha256.len(), 64, "{n}");
        }
        assert_eq!(p::pin("faces-gfpgan").unwrap().bins[0], "gfpgan_1.4.onnx");
        assert_eq!(
            record_path(Path::new("scriptvox-out/a-face.mp4")),
            Path::new("scriptvox-out/a-face.mp4.face.json")
        );
    }
}
