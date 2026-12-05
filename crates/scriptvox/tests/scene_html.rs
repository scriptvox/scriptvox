//! Scene `html` and the browser part (docs/specs/scene-html.md).
mod common;
use serde_json::{json, Value};

fn run(dir: &std::path::Path, data: Option<std::path::PathBuf>, args: &[&str]) -> (i32, Value) {
    let mut c = common::bin();
    c.current_dir(dir).args(args).arg("--json");
    if let Some(d) = data {
        c.env("SCRIPTVOX_DATA", d);
    }
    if let Some(ff) = common::ffmpeg_only() {
        c.env("SCRIPTVOX_FFMPEG", ff);
    }
    common::shared_uv(&mut c);
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        serde_json::from_slice(&o.stdout).unwrap_or(Value::Null),
    )
}

const PAGE: &str = "<!doctype html><html><head><meta charset=\"utf-8\"><style>html,body{margin:0;background:transparent}\
.t{position:absolute;left:10vw;top:20vh;font:800 12vw 'Noto Sans';color:#fff;animation:a 1s both}\
@keyframes a{from{opacity:0}to{opacity:1}}</style></head><body><div class=\"t\">Hello</div></body></html>";

fn brief(d: &std::path::Path, scene: Value) {
    std::fs::write(d.join("p.html"), PAGE).unwrap();
    let b = json!({"aspect": "9:16", "tts": "none", "music": "none",
        "scenes": [scene, {"script": "Then a plain scene follows here."}]});
    std::fs::write(d.join("b.json"), b.to_string()).unwrap();
}

/// No browser part: one setup step, exit 10. `html` with `overlay`: exit 2. Both before any work.
#[test]
fn html_needs_the_part_and_is_one_layer() {
    let d = tempfile::tempdir().unwrap();
    brief(
        d.path(),
        json!({"script": "A page draws over this scene now.", "html": "p.html"}),
    );
    let (code, v) = run(
        d.path(),
        None,
        &["plan", "--brief", "b.json", "--local-only"],
    );
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["field"], "setup.browser", "{v}");
    brief(
        d.path(),
        json!({"script": "A page draws over this scene now.", "html": "p.html", "overlay": "p.html"}),
    );
    let (code, v) = run(
        d.path(),
        None,
        &["plan", "--brief", "b.json", "--local-only"],
    );
    assert_eq!(code, 2, "{v}");
}

/// With the part set up on this machine: a real render, the layer over its scene, gate `html_text`.
#[test]
fn an_html_scene_renders_over_its_scene() {
    if common::ready().is_none() || !scriptvox::browser::ready() {
        eprintln!("skipped: needs FFmpeg, uv and `scriptvox setup browser` on this machine");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    brief(
        d.path(),
        json!({"script": "A page draws over this scene now.", "html": "p.html"}),
    );
    let data = scriptvox::provision::data_dir();
    let (code, v) = run(
        d.path(),
        Some(data),
        &["make", "--brief", "b.json", "--local-only"],
    );
    assert_eq!(code, 0, "{v}");
    let f = v["findings"].as_array().unwrap();
    assert!(
        f.iter()
            .any(|x| x["gate"] == "html_text" && x["status"] == "pass"),
        "{v}"
    );
    let run_id = v["run_id"].as_str().unwrap();
    assert!(d
        .path()
        .join(".scriptvox/runs")
        .join(run_id)
        .join("scene1.html.mov")
        .is_file());
}
