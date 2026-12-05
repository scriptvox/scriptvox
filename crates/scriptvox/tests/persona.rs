//! `scriptvox persona` (docs/specs/persona.md), with no voice and no network: save, list, show, use in a brief by
//! name (character and scene media), the request carries the persona, a change to it changes the plan id, remove.
mod common;
use common::*;
use serde_json::Value;
use std::path::Path;

fn run(p: &Path, data: &Path, ff: &str, args: &[&str]) -> (Option<i32>, Value) {
    let o = common::bin()
        .current_dir(p)
        .env("SCRIPTVOX_DATA", data)
        .env("SCRIPTVOX_CONFIG", p.join("cfg"))
        .env("SCRIPTVOX_FFMPEG", ff)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| {
        panic!("{}", String::from_utf8_lossy(&o.stderr));
    });
    (o.status.code(), v)
}

#[test]
fn a_saved_persona_is_used_by_name_and_its_hash_moves_the_plan_id() {
    let Some(ff) = ffmpeg_only() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    // The data folder is outside the project, as on a real machine.
    let data_dir = tempfile::tempdir().unwrap();
    let data = data_dir.path();
    ffmpeg(
        &ff,
        p,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=96x96",
            "-frames:v",
            "1",
            "a.png",
        ],
    );
    ffmpeg(
        &ff,
        p,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=96x96",
            "-frames:v",
            "1",
            "b.png",
        ],
    );
    let sv = |args: &[&str]| run(p, data, &ff, args);

    // Names are checked, and a picture must be inside the project.
    assert_eq!(
        sv(&["persona", "add", "../x", "--picture", "a.png"]).0,
        Some(2)
    );
    let far = tempfile::tempdir().unwrap();
    std::fs::copy(p.join("a.png"), far.path().join("a.png")).unwrap();
    let out = far.path().join("a.png");
    let (code, v) = sv(&["persona", "add", "maya", "--picture", out.to_str().unwrap()]);
    assert_eq!(code, Some(2), "{v}");
    std::fs::write(p.join("fake.png"), "#EXTM3U\n").unwrap();
    assert_eq!(
        sv(&["persona", "add", "maya", "--picture", "fake.png"]).0,
        Some(2)
    );

    let (code, v) = sv(&[
        "persona",
        "add",
        "maya",
        "--picture",
        "a.png",
        "--picture",
        "b.png",
        "--look",
        "mono",
        "--about",
        "a woman with short black hair",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["replaced"], false);
    // The hint names the scene field that shows the picture with no image row (eval 3 Dec).
    assert!(v["next"].to_string().contains("persona:maya"), "{v}");
    let hash1 = v["persona"]["sha256"].as_str().unwrap().to_string();
    let (_, v) = sv(&["persona", "list"]);
    assert_eq!(v["personas"][0]["name"], "maya", "{v}");
    assert_eq!(v["personas"][0]["pictures"].as_array().unwrap().len(), 2);

    // A brief uses it by name: the character and a scene picture.
    let brief = r#"{"tts": "none", "character": {"persona": "maya"},
        "scenes": [{"seconds": 1, "media": "persona:maya"}, {"seconds": 1, "media": "persona:maya:2"}]}"#;
    std::fs::write(p.join("b.json"), brief).unwrap();
    let (code, v) = sv(&["plan", "--brief", "b.json"]);
    assert_eq!(code, Some(0), "{v}");
    let id1 = v["plan_id"].as_str().unwrap().to_string();
    let character_warn = |v: &Value| {
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["gate"] == "character")
    };
    assert!(!character_warn(&v), "the scenes show her: {v}");
    // The character alone, no scene shows or makes her: a plan finding (eval 3 Dec evening).
    std::fs::write(
        p.join("c.json"),
        r#"{"tts": "none", "character": {"persona": "maya"}, "scenes": [{"seconds": 1}]}"#,
    )
    .unwrap();
    let (code, v) = sv(&["plan", "--brief", "c.json"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(character_warn(&v), "{v}");

    let (code, v) = sv(&["make", "--brief", "b.json"]);
    assert_eq!(code, Some(0), "{v}");
    let run = v["run_id"].as_str().unwrap();
    let req: Value = serde_json::from_slice(
        &std::fs::read(p.join(".scriptvox/runs").join(run).join("request.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(req["character"]["persona"], "maya", "{req}");
    assert_eq!(req["character"]["persona_sha256"], hash1.as_str());
    assert_eq!(req["character"]["prompt"], "a woman with short black hair");
    assert_eq!(req["look"], "mono", "the persona fills the look");

    // The same name again replaces it, and the plan id moves. Only the about words change: no other field of the
    // plan id shows them, so this checks the persona hash itself.
    let (code, v) = sv(&[
        "persona",
        "add",
        "maya",
        "--picture",
        "a.png",
        "--picture",
        "b.png",
        "--look",
        "mono",
        "--about",
        "a woman with short black hair and round glasses",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["replaced"], true);
    assert_ne!(v["persona"]["sha256"].as_str().unwrap(), hash1);
    let (_, v) = sv(&["plan", "--brief", "b.json"]);
    assert_ne!(v["plan_id"].as_str().unwrap(), id1, "{v}");

    // A stored picture that changed on disk is refused when the brief loads.
    let (_, v) = sv(&["persona", "show", "maya"]);
    let pic = v["persona"]["pictures"][1]["file"]
        .as_str()
        .unwrap()
        .to_string();
    std::fs::write(&pic, b"changed").unwrap();
    let (code, v) = sv(&["plan", "--brief", "b.json"]);
    assert_eq!(code, Some(2), "{v}");

    // A hand-edited persona.json that points out of its folder, with an empty hash, fails closed.
    let folder = data.join("personas/maya");
    std::fs::write(data.join("personas/x"), b"outside").unwrap();
    std::fs::write(
        folder.join("persona.json"),
        r#"{"name": "maya", "pictures": [{"file": "../x", "sha256": ""}]}"#,
    )
    .unwrap();
    let (code, v) = sv(&["plan", "--brief", "b.json"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("picture name"),
        "{v}"
    );

    // Remove, then the brief names a persona that is not saved: exit 2 with the fix.
    assert_eq!(sv(&["persona", "remove", "maya"]).0, Some(0));
    let (code, v) = sv(&["plan", "--brief", "b.json"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"].as_str().unwrap().contains("persona list"),
        "{v}"
    );
    assert_eq!(sv(&["persona", "show", "maya"]).0, Some(2));
}

/// Under MCP roots that do not hold the data folder, the child gets `SCRIPTVOX_PERSONA_OFF`, and `Brief::load` refuses
/// any persona, whatever the brief file looks like (5,000 leading spaces, a BOM, any name). The gate is only the first
/// line.
#[test]
fn personas_are_off_under_roots_that_do_not_hold_them() {
    let Some(ff) = ffmpeg_only() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path().canonicalize().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let data = data_dir.path();
    ffmpeg(
        &ff,
        &p,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=96x96",
            "-frames:v",
            "1",
            "a.png",
        ],
    );
    let (code, v) = run(
        &p,
        data,
        &ff,
        &["persona", "add", "maya", "--picture", "a.png"],
    );
    assert_eq!(code, Some(0), "{v}");
    let brief = r#"{"tts": "none", "character": {"persona": "maya"}, "scenes": [{"seconds": 1, "media": "persona:maya"}]}"#;
    std::fs::write(p.join("b.txt"), format!("{}{brief}", " ".repeat(5000))).unwrap();
    std::fs::write(p.join("bom.txt"), format!("\u{feff}{brief}")).unwrap();

    // No roots: the brief with the spaces works.
    let (code, v) = run(&p, data, &ff, &["plan", "--brief", "b.txt"]);
    assert_eq!(code, Some(0), "{v}");
    // The guard itself, on the binary: reading and removing are both off.
    for args in [["plan", "--brief", "b.txt"], ["persona", "remove", "maya"]] {
        let o = common::bin()
            .current_dir(&p)
            .env("SCRIPTVOX_DATA", data)
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_PERSONA_OFF", "1")
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(o.status.code(), Some(2), "{v}");
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap()
                .contains("personas are off"),
            "{v}"
        );
    }

    // Through `scriptvox mcp` with the project as the only root.
    let calls = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"scriptvox_plan","arguments":{"brief":"b.txt"}}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"scriptvox_plan","arguments":{"brief":"bom.txt"}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"scriptvox_persona","arguments":{"args":["--json","remove","maya"]}}}"#,
    ];
    let root = p.to_str().unwrap();
    let mut child = common::std_bin()
        .current_dir(&p)
        .env("SCRIPTVOX_DATA", data)
        .env("SCRIPTVOX_CONFIG", p.join("cfg"))
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args(["mcp", "--read-root", root, "--write-root", root])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().unwrap();
        stdin
            .write_all((calls.join("\n") + "\n").as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let answers: Vec<Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    for id in [2, 3, 4] {
        let a = answers
            .iter()
            .find(|a| a["id"] == id)
            .unwrap_or_else(|| panic!("no answer {id}"));
        assert_eq!(a["result"]["isError"], true, "call {id}: {a}");
    }
    let a = answers.iter().find(|a| a["id"] == 2).unwrap().to_string();
    assert!(a.contains("personas are off"), "the child refused it: {a}");
    // The persona is still saved: the remove under roots did nothing.
    assert_eq!(run(&p, data, &ff, &["persona", "show", "maya"]).0, Some(0));
}
