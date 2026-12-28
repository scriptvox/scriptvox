//! `scriptvox setup browser` and scene `html` (MILESTONE-RIVALS M2, docs/specs/scene-html.md). An HTML page of the
//! user's becomes a clip with alpha over its scene, through the existing `overlay` path. The browser is an opt-in part:
//! a pinned headless Chrome and a small plugin process (Playwright, Apache-2.0), never in the core binary.
//!
//! The page is untrusted input that runs script, so the plugin serves it only the files of the project, refuses every
//! other request, keeps the browser sandbox on, and owns the clock: time moves one frame at a time, never in real time.

use crate::envelope::Envelope;
use crate::provision as p;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The browser, and three.js (MIT) for the `3d` template: both come with `setup browser`, never in the core binary.
pub const PINS: [&str; 2] = ["chrome-headless-shell", "three"];

/// The plugin sources (Apache-2.0; a separate process for its size and its Python packages).
pub const FILES: &[(&str, &str)] = &[
    (
        "pyproject.toml",
        include_str!("../../../plugins/browser/pyproject.toml"),
    ),
    ("uv.lock", include_str!("../../../plugins/browser/uv.lock")),
    (
        "scriptvox_browser/__init__.py",
        include_str!("../../../plugins/browser/scriptvox_browser/__init__.py"),
    ),
    (
        "scriptvox_browser/__main__.py",
        include_str!("../../../plugins/browser/scriptvox_browser/__main__.py"),
    ),
];

pub const LICENCE: &str = "Chrome headless shell (Chrome for Testing): BSD-3-Clause, with the third-party notices in its LICENSE.headless_shell. Playwright for Python: Apache-2.0. three.js: MIT.";

/// Our own templates for scene `html: "template:<name>"`, fed by scene `html_data` (docs/specs/scene-html.md). Each
/// sets its data as text, never as HTML, and draws from the frame's time only.
pub const TEMPLATES: &[(&str, &str)] = &[
    ("kinetic-title", include_str!("../html/kinetic-title.html")),
    ("counter", include_str!("../html/counter.html")),
    ("bars", include_str!("../html/bars.html")),
    ("lower-third", include_str!("../html/lower-third.html")),
    ("list-reveal", include_str!("../html/list-reveal.html")),
    ("progress-ring", include_str!("../html/progress-ring.html")),
    ("mask-reveal", include_str!("../html/mask-reveal.html")),
    ("stick-figure", include_str!("../html/stick-figure.html")),
    ("lottie", include_str!("../html/lottie.html")),
    ("map", include_str!("../html/map.html")),
    ("3d", include_str!("../html/3d.html")),
    ("page-zoom", include_str!("../html/page-zoom.html")),
    // 3 Dec 2026, motion recipes (docs/specs/motion-recipes.md).
    ("typewriter", include_str!("../html/typewriter.html")),
    ("word-pop", include_str!("../html/word-pop.html")),
    ("slam-title", include_str!("../html/slam-title.html")),
    ("split-title", include_str!("../html/split-title.html")),
    ("glitch-title", include_str!("../html/glitch-title.html")),
    (
        "marker-highlight",
        include_str!("../html/marker-highlight.html"),
    ),
    ("wipe-panel", include_str!("../html/wipe-panel.html")),
    ("iris-reveal", include_str!("../html/iris-reveal.html")),
    ("letterbox", include_str!("../html/letterbox.html")),
    ("countdown", include_str!("../html/countdown.html")),
    ("callout", include_str!("../html/callout.html")),
    ("highlight-box", include_str!("../html/highlight-box.html")),
    ("circle-mark", include_str!("../html/circle-mark.html")),
    ("map-pin", include_str!("../html/map-pin.html")),
    ("split-screen", include_str!("../html/split-screen.html")),
    ("ticker", include_str!("../html/ticker.html")),
    ("sticker", include_str!("../html/sticker.html")),
    ("before-after", include_str!("../html/before-after.html")),
    ("quote-card", include_str!("../html/quote-card.html")),
    ("timeline", include_str!("../html/timeline.html")),
    ("chat-bubbles", include_str!("../html/chat-bubbles.html")),
    ("spotlight", include_str!("../html/spotlight.html")),
    ("logo-reveal", include_str!("../html/logo-reveal.html")),
];
const HEAD: &str = include_str!("../html/_head.html");
pub(crate) const BOOT: &str = include_str!("../html/_boot.js");
/// lottie-web 5.13.0, the light SVG player (MIT, Bodymovin; `html/vendor/lottie_light.min.js.license`), inlined in
/// the `lottie` template only.
const LOTTIE: &str = include_str!("../html/vendor/lottie_light.min.js");

/// The whole page of a template, or None for an unknown name.
pub fn template(name: &str) -> Option<String> {
    TEMPLATES.iter().find(|(n, _)| *n == name).map(|(_, body)| {
        format!(
            "{HEAD}{}",
            body.replace("/*BOOT*/", BOOT).replace("/*LOTTIE*/", LOTTIE)
        )
    })
}

/// `template:<name>` in a scene's `html`: the name.
pub fn template_name(html: &Path) -> Option<&str> {
    html.to_str()?.strip_prefix("template:")
}

/// The longest HTML scene, and the most frames one scene may take.
pub const MAX_S: f64 = 60.0;
const MAX_FRAMES: u32 = 3600;

pub fn dir() -> PathBuf {
    p::data_dir().join("plugins").join("browser").join(format!(
        "{}-{:016x}",
        env!("CARGO_PKG_VERSION"),
        p::fnv(FILES)
    ))
}

/// The pinned browser, when `setup browser` has run.
pub fn chrome() -> Option<PathBuf> {
    let pin = p::pin(PINS[0])?;
    p::installed(&pin).map(|b| b[0].clone())
}

pub fn ready() -> bool {
    dir().join(".scriptvox-ready").is_file() && chrome().is_some() && three().is_some()
}

/// three.js's two module files, when `setup browser` has run.
pub fn three() -> Option<Vec<PathBuf>> {
    p::installed(&p::pin(PINS[1])?)
}

/// What `plan` and `make` say when a brief has `html` and the part is not set up.
pub const NOT_READY: &str =
    "A scene has `html`, and the browser part is not set up. Run `scriptvox setup browser` one time (a pinned headless Chrome, about 130 MB, and its plugin).";

/// `setup browser`: the notice, the pinned browser (checked by sha256), the plugin files and its Python packages.
pub fn setup(dry_run: bool, pending: Vec<p::Pin>) -> Envelope {
    let done = || {
        Envelope::ok("setup")
            .with("browser", json!("installed"))
            .with("licence", json!(LICENCE))
    };
    if ready() {
        return done();
    }
    let (Some(pin), Some(three)) = (p::pin(PINS[0]), p::pin(PINS[1])) else {
        return Envelope::fail(
            "setup",
            crate::exit::Exit::Usage,
            format!(
                "no browser build is pinned for this machine ({})",
                p::target()
            ),
            Some("Use a scene `overlay` made by another tool, or a card.".into()),
        );
    };
    if dry_run {
        let pins: Vec<p::Pin> = pending.into_iter().chain([pin, three]).collect();
        return crate::doctor::setup_dry_run(&pins)
            .with("licence", json!(LICENCE))
            .with(
                "note",
                json!("The Python packages of the plugin come on top, through uv (about 45 MB)."),
            );
    }
    eprintln!("scriptvox: {LICENCE}");
    let run = || -> Result<(), String> {
        p::install(&pin, &|m| eprintln!("scriptvox: {m}"))?;
        p::install(&three, &|m| eprintln!("scriptvox: {m}"))?;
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

/// One HTML scene to a ProRes 4444 clip with alpha at `out`. Returns the text boxes of the last frame (for the
/// gates). `fonts`: the run's fonts.conf, so the page draws with the run's fonts.
#[allow(clippy::too_many_arguments)]
pub fn render(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    html: &Path,
    root: &Path,
    (w, h): (u32, u32),
    fps: u32,
    seconds: f64,
    out: &Path,
    fonts: Option<&Path>,
    data: Option<&Value>,
) -> Result<Value, String> {
    let chrome = chrome().ok_or(NOT_READY)?;
    let seconds = seconds.clamp(0.1, MAX_S);
    if (seconds * f64::from(fps)).round() as u32 > MAX_FRAMES {
        return Err(format!("an HTML scene takes at most {MAX_FRAMES} frames"));
    }
    // The frames sit next to the clip until it is encoded, then go.
    let frames = out.with_extension("frames");
    let _ = std::fs::remove_dir_all(&frames);
    std::fs::create_dir_all(&frames).map_err(|e| e.to_string())?;
    let done = render_frames(
        ff,
        html,
        root,
        (w, h),
        fps,
        seconds,
        out,
        fonts,
        &chrome,
        &frames,
        data,
    );
    let _ = std::fs::remove_dir_all(&frames);
    done
}

#[allow(clippy::too_many_arguments)]
fn render_frames(
    ff: &crate::engine_ffmpeg::Ffmpeg,
    html: &Path,
    root: &Path,
    (w, h): (u32, u32),
    fps: u32,
    seconds: f64,
    out: &Path,
    fonts: Option<&Path>,
    chrome: &Path,
    frames: &Path,
    data: Option<&Value>,
) -> Result<Value, String> {
    let job = json!({
        "html": std::path::absolute(html).map_err(|e| e.to_string())?,
        "root": root.canonicalize().map_err(|e| e.to_string())?,
        "width": w, "height": h, "fps": fps, "seconds": seconds,
        "out": std::path::absolute(frames).map_err(|e| e.to_string())?, "chrome": chrome,
        // Twice real time per second of video, at least 2 minutes.
        "max_s": (seconds * 20.0).max(120.0),
        "data": data,
    });
    let d = dir();
    let mut c = p::plugin_command(&d, "scriptvox_browser")?;
    c.env("PYTHONPATH", &d);
    if let Some(f) = fonts {
        c.env("FONTCONFIG_FILE", f);
    }
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start the browser plugin: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("no stdin")?
        .write_all(job.to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    let o = child.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        let tail: String = String::from_utf8_lossy(&o.stderr)
            .lines()
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(format!("the HTML scene did not render: {tail}"));
    }
    let said: Value = String::from_utf8_lossy(&o.stdout)
        .lines()
        .last()
        .and_then(|l| serde_json::from_str(l).ok())
        .ok_or("the browser plugin gave no answer")?;
    let pattern = frames.join("%06d.png");
    // The frames are the plugin's own PNGs: the demuxer is named, so the input gate lets the pattern through.
    let args: Vec<String> = [
        "-f".to_string(),
        "image2".into(),
        "-framerate".into(),
        fps.to_string(),
        "-i".into(),
        pattern.display().to_string(),
        "-c:v".into(),
        "prores_ks".into(),
        "-profile:v".into(),
        "4444".into(),
        "-pix_fmt".into(),
        "yuva444p10le".into(),
        "-alpha_bits".into(),
        "16".into(),
        std::path::absolute(out)
            .map_err(|e| e.to_string())?
            .display()
            .to_string(),
    ]
    .into();
    ff.run(Path::new("."), &args, None)
        .map_err(|e| format!("the HTML scene's frames did not encode: {e}"))?;
    Ok(said["boxes"].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_3_dec_templates_read_the_fields_the_brief_lists() {
        // The fields `html_data` documents for each (brief.rs); a renamed field would leave the scene empty.
        for (n, fields) in [
            (
                "before-after",
                &["before", "after", "before_label", "after_label"][..],
            ),
            ("quote-card", &["text", "author"]),
            ("timeline", &["items", "each"]),
            ("chat-bubbles", &["messages", "each"]),
            ("spotlight", &["points", "labels", "r", "each"]),
            ("logo-reveal", &["image", "title", "subtitle"]),
        ] {
            let page = template(n).unwrap();
            for f in fields {
                assert!(page.contains(&format!("D.{f}")), "{n} does not read {f}");
            }
            let doc = include_str!("brief.rs");
            assert!(
                doc.contains(&format!("{n} {{")),
                "{n} is not in the html_data doc"
            );
        }
    }

    #[test]
    fn every_template_is_a_whole_page_with_the_boot_and_no_html_from_data() {
        assert!(template("3d").unwrap().contains("z-index:1"));
        assert!(template("3d")
            .unwrap()
            .contains("-webkit-text-stroke:.08em #111"));
        assert!(template("counter").unwrap().contains("background:rgba"));
        assert!(template("wipe-panel").unwrap().contains("lum > .179"));
        for (n, _) in TEMPLATES {
            let page = template(n).unwrap();
            assert!(
                page.starts_with("<!doctype html>") && page.ends_with("</html>\n"),
                "{n}"
            );
            assert!(
                page.contains("const D = window.scriptvoxData") && !page.contains("/*BOOT*/"),
                "{n}"
            );
            assert!(!page.contains("/*LOTTIE*/"), "{n}");
        }
        // Our own sources (not the bundled Lottie player): data reaches the page only as text, and no outside address.
        for (n, body) in TEMPLATES.iter().chain([&("boot", BOOT), &("head", HEAD)]) {
            assert!(
                !body.contains("innerHTML") && !body.contains("insertAdjacentHTML"),
                "{n}"
            );
            assert!(
                !body.contains("http://") && !body.contains("https://"),
                "{n}: no outside address"
            );
            // Drawn from the frame's time only: the same frames on every render.
            for clock in [
                "Math.random",
                "Date",
                "requestAnimationFrame",
                "@keyframes",
                "animation:",
                "transition:",
            ] {
                assert!(!body.contains(clock), "{n}: {clock}");
            }
        }
        assert!(template("nope").is_none());
        assert_eq!(template_name(Path::new("template:bars")), Some("bars"));
        assert_eq!(template_name(Path::new("bars.html")), None);
    }
}
