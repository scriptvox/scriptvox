//! `scriptvox packs` and `pack:` in a brief (docs/specs/packs.md). No network, no browser: add, list, refusals and
//! the brief checks. The render is the real run of the spec.
mod common;
use serde_json::{json, Value};
use std::path::Path;

fn run(dir: &Path, args: &[&str]) -> (i32, Value) {
    let o = common::bin()
        .current_dir(dir)
        .env("SCRIPTVOX_DATA", dir.join("data"))
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        serde_json::from_slice(&o.stdout).unwrap_or(Value::Null),
    )
}

fn pack(d: &Path, files: &str) {
    std::fs::create_dir_all(d.join("p/anim")).unwrap();
    std::fs::write(
        d.join("p/card.html"),
        "<!doctype html><html><body><script>/*BOOT*/</script></body></html>",
    )
    .unwrap();
    std::fs::write(
        d.join("p/anim/ball.json"),
        r#"{"v":"5.7.0","fr":30,"ip":0,"op":30,"w":100,"h":100,"layers":[]}"#,
    )
    .unwrap();
    std::fs::write(d.join("p/notes.txt"), "not listed").unwrap();
    std::fs::write(
        d.join("p/pack.toml"),
        format!("name = \"demo\"\nlicence = \"CC0-1.0\"\nsource = \"https://example.org/demo\"\nauthor = \"Someone\"\nfiles = [{files}]\n"),
    )
    .unwrap();
}

#[test]
fn a_pack_is_added_listed_and_named_in_a_brief() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    pack(d, "\"card.html\", \"anim/ball.json\"");
    let (code, v) = run(d, &["packs", "add", "p"]);
    assert_eq!(code, 0, "{v}");
    let kept = d.join("data/packs/demo");
    assert!(kept.join("card.html").is_file() && kept.join("anim/ball.json").is_file());
    assert!(!kept.join("notes.txt").exists(), "only the listed files");
    let (code, v) = run(d, &["packs", "list"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["packs"][0]["name"], "demo", "{v}");
    assert_eq!(v["packs"][0]["licence"], "CC0-1.0", "{v}");
    assert!(
        v["packs"][0]["use"][0]
            .as_str()
            .unwrap()
            .contains("pack:demo/card.html"),
        "{v}"
    );

    // A brief that names a file the pack does not have: exit 2 before any work.
    let brief = |html: &str, data: Value| {
        let b = json!({"aspect": "9:16", "tts": "none", "music": "none",
            "scenes": [{"script": "A pack scene.", "html": html, "html_data": data}]});
        std::fs::write(d.join("b.json"), b.to_string()).unwrap();
    };
    brief("pack:demo/nope.html", json!({}));
    let (code, v) = run(d, &["plan", "--brief", "b.json", "--local-only"]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("no file"),
        "{v}"
    );
    brief("template:lottie", json!({"file": "pack:other/x.json"}));
    let (code, v) = run(d, &["plan", "--brief", "b.json", "--local-only"]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("no pack"),
        "{v}"
    );
    // A good one passes the brief checks (then needs the browser part: exit 10 here).
    brief("pack:demo/card.html", json!({}));
    let (code, v) = run(d, &["plan", "--brief", "b.json", "--local-only"]);
    assert_eq!(code, 10, "{v}");
}

#[test]
fn a_pack_cannot_reach_outside_its_folder() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    for files in [
        "\"../x.html\"",
        "\"/etc/x.html\"",
        "\"run.exe\"",
        "\".env.json\"",
        "\"missing.html\"",
    ] {
        pack(d, files);
        let (code, v) = run(d, &["packs", "add", "p"]);
        assert_eq!(code, 2, "{files}: {v}");
    }
    #[cfg(unix)]
    {
        std::fs::write(d.join("secret.json"), "{}").unwrap();
        pack(d, "\"link.json\"");
        std::os::unix::fs::symlink(d.join("secret.json"), d.join("p/link.json")).unwrap();
        let (code, v) = run(d, &["packs", "add", "p"]);
        assert_eq!(code, 2, "{v}");
    }
    assert!(!d.join("data/packs/demo").exists());
}

/// The pack of the real run (`fixtures/packs/svx-shapes`, CC0): it adds, and a brief with its template and its Lottie
/// file passes the brief checks (then needs the browser part: exit 10 here; packs.md has the render).
#[test]
fn the_fixture_pack_adds_and_its_brief_is_good() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let fx = common::root().join("fixtures/packs/svx-shapes");
    let (code, v) = run(d, &["packs", "add", fx.to_str().unwrap()]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["pack"]["licence"], "CC0-1.0", "{v}");
    let b = json!({"aspect": "9:16", "tts": "none", "music": "none", "scenes": [
        {"script": "A badge.", "html": "pack:svx-shapes/badge.html", "html_data": {"text": "Pack badge"}},
        {"script": "A tile.", "html": "template:lottie", "html_data": {"file": "pack:svx-shapes/tile.json"}}]});
    std::fs::write(d.join("b.json"), b.to_string()).unwrap();
    let (code, v) = run(d, &["plan", "--brief", "b.json", "--local-only"]);
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["field"], "setup.browser", "{v}");
}
