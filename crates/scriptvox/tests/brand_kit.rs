//! Brief `brand` (docs/specs/brand-kit.md), end to end with no voice: the kit fills the run's request, the brief
//! wins, and a kit outside the project or with a field it may not hold is a usage error with a fix.
mod common;
use common::*;
use serde_json::Value;
use std::path::Path;

fn make(p: &Path, ff: &str, brief: &str) -> (Option<i32>, Value) {
    std::fs::write(p.join("b.json"), brief).unwrap();
    let o = common::bin()
        .current_dir(p)
        .env("SCRIPTVOX_DATA", p.join("data"))
        .env("SCRIPTVOX_CONFIG", p.join("cfg"))
        .env("SCRIPTVOX_FFMPEG", ff)
        .args(["make", "--brief", "b.json", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    (o.status.code(), v)
}

fn request(p: &Path, v: &Value) -> Value {
    let run = v["run_id"].as_str().unwrap();
    let f = p.join(".scriptvox/runs").join(run).join("request.json");
    serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap()
}

#[test]
fn a_brand_kit_fills_the_request_and_the_brief_wins() {
    let Some(ff) = ffmpeg_only() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::create_dir_all(p.join("kit")).unwrap();
    std::fs::write(
        p.join("kit/brand.json"),
        r##"{"accent": "#40C0FF", "caption_size": "large", "caption_box": 0}"##,
    )
    .unwrap();
    let (code, v) = make(
        p,
        &ff,
        r#"{"script": "Hi there.", "tts": "none", "brand": "kit/brand.json"}"#,
    );
    assert_eq!(code, Some(0), "{v}");
    let r = request(p, &v);
    assert_eq!(r["accent"], "#40C0FF");
    assert_eq!(r["caption_size"], "large");
    assert_eq!(r["caption_box"], 0.0);

    let (code, v) = make(
        p,
        &ff,
        r##"{"script": "Hi there.", "tts": "none", "brand": "kit/brand.json", "accent": "#FF8040"}"##,
    );
    assert_eq!(code, Some(0), "{v}");
    let r = request(p, &v);
    assert_eq!(r["accent"], "#FF8040", "the brief wins");
    assert_eq!(r["caption_size"], "large", "the kit fills the rest");

    // A field one video owns is not a kit field.
    std::fs::write(p.join("kit/brand.json"), r#"{"script": "no"}"#).unwrap();
    let (code, v) = make(
        p,
        &ff,
        r#"{"script": "Hi.", "tts": "none", "brand": "kit/brand.json"}"#,
    );
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("Drop that field"),
        "{v}"
    );

    // A kit outside the project folder.
    let far = tempfile::tempdir().unwrap();
    std::fs::write(far.path().join("brand.json"), "{}").unwrap();
    let brief =
        serde_json::json!({"script": "Hi.", "tts": "none", "brand": far.path().join("brand.json")});
    let (code, v) = make(p, &ff, &brief.to_string());
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("outside this project folder"),
        "{v}"
    );
}
