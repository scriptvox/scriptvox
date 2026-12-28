//! Regression checks for CLI parts in an isolated home.
mod common;
use serde_json::Value;
use std::path::Path;
fn cmd(home: &Path) -> assert_cmd::Command {
    let mut c = common::bin();
    c.current_dir(home)
        .env("HOME", home)
        .env("SCRIPTVOX_DATA", home.join("data"))
        .env("SCRIPTVOX_CONFIG", home.join("config"));
    c
}
fn run(home: &Path, args: &[&str]) -> Value {
    let o = cmd(home).args(args).arg("--json").output().unwrap();
    serde_json::from_slice(&o.stdout)
        .unwrap_or_else(|_| panic!("{args:?}: {}", String::from_utf8_lossy(&o.stderr)))
}
#[test]
fn offline_before_network_or_approval() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("a.mp4"), []).unwrap();
    for args in [
        &["fetch", "https://example.invalid/a.mp4"][..],
        &["browse", "https://example.invalid"],
        &["capture", "https://example.invalid", "--out", "shots"],
        &["generate", "--prompt", "a", "--model", "kling-2.6-pro"],
        &["providers", "test", "kling-2.6-pro"],
        &["doctor", "--fix"],
        &["connect", "mine", "--url", "https://example.invalid"],
        &["research", "rain"],
        &["models", "add", "org/model"],
        &["publish", "hf", "r_123456", "--repo", "a/b"],
        &[
            "publish",
            "hf",
            "r_123456",
            "--repo",
            "a/b",
            "--approve",
            "p_test",
        ],
        &["publish", "youtube", "r_123456", "--approve", "p_test"],
        &["publish", "setup", "youtube"],
        &["judge", "a.mp4", "--endpoint", "https://example.invalid/v1"],
        &["media", "search", "ocean"],
    ] {
        let o = cmd(d.path())
            .args(args)
            .args(["--local-only", "--json"])
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(o.status.code(), Some(10), "{args:?} {v}");
        assert!(
            v["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("--local-only")),
            "{v}"
        );
        assert!(!v.to_string().contains("--approve"));
    }
}
#[test]
fn local_preview_and_rust_default() {
    let d = tempfile::tempdir().unwrap();
    let preview = ["voices", "--preview", "af_heart", "--plan"];
    assert!(run(d.path(), &preview)
        .to_string()
        .contains("setup voice-local"));
    for name in scriptvox::kokoro_rust::PINS {
        let p = scriptvox::provision::pin(name).unwrap();
        for bin in p.bins {
            let file = d
                .path()
                .join("data/tools")
                .join(&p.name)
                .join(&p.version)
                .join(bin);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, []).unwrap();
        }
    }
    std::fs::write(d.path().join("s.txt"), "This is a test of the local voice.").unwrap();
    for args in [
        &preview[..],
        &["plan", "--script", "s.txt", "--local-only"],
        &["plan", "--script", "s.txt"],
    ] {
        let v = run(d.path(), args);
        assert!(
            v["ok"] == true && v.to_string().contains("kokoro-rust"),
            "{v}"
        );
    }
}

#[test]
fn reads_leave_no_project_state() {
    let d = tempfile::tempdir().unwrap();
    for args in [&["status"][..], &["wait", "r_missing", "--timeout", "0"]] {
        run(d.path(), args);
        assert!(!d.path().join(".scriptvox").exists());
    }
}
#[test]
fn mcp_preserves_data_location() {
    let d = tempfile::tempdir().unwrap();
    for (client, file) in [("cursor", "c.json"), ("codex", "c.toml")] {
        let v = run(
            d.path(),
            &["setup", "mcp", "--client", client, "--config", file],
        );
        assert_eq!(
            v["entry"]["env"]["SCRIPTVOX_DATA"],
            d.path().join("data").to_str().unwrap(),
            "{v}"
        );
        assert!(std::fs::read_to_string(d.path().join(file))
            .unwrap()
            .contains("SCRIPTVOX_DATA"));
    }
}

#[test]
fn keys_require_one_line_and_uninstall_explains_removal() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(run(d.path(), &["keys", "remove", "nope"])["ok"], false);
    for input in ["", "a b\nc", "a\nb", "a\0b", "\u{feff}a"] {
        cmd(d.path())
            .args(["keys", "set", "pexels", "--stdin"])
            .write_stdin(input)
            .assert()
            .code(2);
    }
    let file = d.path().join("config/keys.toml");
    assert!(!file.exists());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "pexels = ''\nfal = ''\n").unwrap();
    let v = run(d.path(), &["uninstall", "--purge"]);
    for s in [
        "keys remove",
        "serve-tokens.toml",
        "generators.toml",
        "skills",
        "MCP",
    ] {
        assert!(v.to_string().contains(s), "{v}");
    }
    assert_eq!(
        run(d.path(), &["keys", "remove", "pexels"])["removed"],
        true
    );
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains("fal") && !text.contains("pexels"));
}

#[test]
fn doctor_reports_install_failure() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("data")).unwrap();
    std::fs::write(d.path().join("data/downloads"), []).unwrap();
    let o = cmd(d.path())
        .env("PATH", "")
        .env_remove("SCRIPTVOX_FFMPEG")
        .env_remove("SCRIPTVOX_UV")
        .args(["doctor", "--offline", "--fix", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("downloads"),
        "{v}"
    );
    assert_ne!(v["error"]["fix"], "scriptvox doctor --fix");
}
#[test]
fn missing_inputs_have_fixes() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("s.txt"),
        "This is a test of the media folder.",
    )
    .unwrap();
    for args in [
        &["make", "--script", "no.txt"][..],
        &["media", "add", "no.png"],
        &["make", "--script", "s.txt", "--media", "missing"],
        &["serve", "--projects", "missing"],
        &["serve", "token", "revoke", "k_nope"],
        &["review", "--out", "s.txt/x.html"],
        &["demo", "--out", "s.txt/a.mp4"],
    ] {
        let o = cmd(d.path()).args(args).arg("--json").output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert!(
            v["error"]["fix"].as_str().is_some_and(|s| !s.is_empty()),
            "{args:?} {v}"
        );
        if matches!(args[0], "media" | "make") {
            assert_eq!(o.status.code(), Some(2), "{v}");
        }
    }
}
#[test]
fn current_help_and_next_steps() {
    let d = tempfile::tempdir().unwrap();
    for command in ["fetch", "browse", "capture", "publish", "mcp"] {
        let o = cmd(d.path()).args([command, "--help"]).output().unwrap();
        assert!(
            String::from_utf8_lossy(&o.stdout).contains("--local-only"),
            "{command}"
        );
    }
    assert!(
        !run(d.path(), &["voices", "--preview", "af_heart", "--plan"])
            .to_string()
            .contains("run without --local-only")
    );
    let make = run(d.path(), &["make"]).to_string();
    assert!(make.contains("scriptvox write") && !make.contains("v0.1"));
    assert!(!run(
        d.path(),
        &["voices", "--preview", "en-US-AvaNeural", "--local-only"]
    )
    .to_string()
    .contains("v0.1"));
    assert!(run(d.path(), &["voices", "--lang", "xx"])["next"][0].is_string());
    for part in [
        "speech-large",
        "speakers",
        "mcp",
        "presenter",
        "face-restore",
    ] {
        let o = cmd(d.path()).args(["setup", "--help"]).output().unwrap();
        assert!(String::from_utf8_lossy(&o.stdout).contains(part));
    }
    assert!(
        run(d.path(), &["setup", "nonsense", "--dry-run"])["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("setup --help")
    );
    let o = cmd(d.path()).args(["schema", "--help"]).output().unwrap();
    assert!(!String::from_utf8_lossy(&o.stdout).contains("planned HTTP"));
}
#[test]
fn speech_template_and_duplicate_provider() {
    let d = tempfile::tempdir().unwrap();
    let v = run(d.path(), &["providers", "template", "openai-speech"]);
    assert!(
        v["template"]
            .as_str()
            .is_some_and(|s| s.contains("kind = \"tts\"")),
        "{v}"
    );
    let args = [
        "providers",
        "add",
        "my-tts",
        "--gateway",
        "openai-speech",
        "--kind",
        "tts",
        "--base",
        "https://speech.example.invalid",
        "--t2v",
        "tts-1",
    ];
    let v = run(d.path(), &args);
    assert_eq!(v["ok"], true, "{v}");
    let file = d.path().join("config/generators.toml");
    let old = std::fs::read(&file).unwrap();
    assert_eq!(run(d.path(), &args)["ok"], false);
    assert_eq!(old, std::fs::read(file).unwrap());
}

#[test]
fn batch_plan_and_existing_outputs() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(
        p.join("b.json"),
        r#"{"script":"Hello {{name}}.","tts":"none"}"#,
    )
    .unwrap();
    let args = [
        "batch",
        "--brief",
        "b.json",
        "--rows",
        r#"[{"name":"A"},{"name":"B"}]"#,
    ];
    let v = run(p, &[&args[..], &["--plan"]].concat());
    assert_eq!(v["ok"], true, "{v}");
    let next = v["next"][0].as_str().unwrap();
    assert!(
        next.contains("scriptvox batch --brief")
            && next.contains(args[4])
            && !next.contains("--plan"),
        "{next}"
    );
    assert!(v["rows"][1]["plan_id"].is_string(), "{v}");
    assert!(!p.join("scriptvox-out").exists() && !p.join(".scriptvox").exists());
    std::fs::create_dir(p.join("scriptvox-out")).unwrap();
    for i in 1..=2 {
        std::fs::write(p.join(format!("scriptvox-out/b-{i}.mp4")), "keep").unwrap();
    }
    let v = run(p, &args);
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(
        std::fs::read_to_string(p.join("scriptvox-out/b-1.mp4")).unwrap(),
        "keep"
    );
}

#[test]
fn plans_stop_before_writers() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    for args in [
        &["demo"][..],
        &["uninstall", "--purge"],
        &["publish", "setup", "youtube"],
        &["keys", "remove", "fal"],
    ] {
        let v = run(p, &[args, &["--plan"]].concat());
        assert_eq!(v["ok"], false, "{v}");
    }
    let v = run(
        p,
        &[
            "--max-spend",
            "1",
            "plan",
            "--brief",
            r#"{"tts":"none","script":"hello world"}"#,
        ],
    );
    assert_eq!(v["command"], "plan", "{v}");
    assert!(!p.join("scriptvox-out").exists() && !p.join(".scriptvox").exists());
}

#[test]
fn plan_checks_voice_output_and_searches() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let help = cmd(p).args(["recipes", "--help"]).output().unwrap();
    assert!(String::from_utf8_lossy(&help.stdout).contains("2.2 GB"));
    let v = run(
        p,
        &[
            "plan",
            "--brief",
            r#"{"script":"!!! ??? ...","tts":"edge","lang":"en"}"#,
        ],
    );
    assert!(v.to_string().contains("words or digits"), "{v}");
    let v = run(
        p,
        &["plan", "--brief", r#"{"script":"hello"}"#, "--out", "x.avi"],
    );
    assert!(v.to_string().contains("video.mp4"), "{v}");
    let v = run(
        p,
        &[
            "plan",
            "--brief",
            r#"{"tts":"none","scenes":[{"seconds":2,"open_image":"camel"},{"seconds":2,"stock":"dunes"}]}"#,
        ],
    );
    for term in ["stock.video", "Openverse"] {
        assert!(v["stages"].to_string().contains(term), "{v}");
    }
    let v = run(
        p,
        &[
            "persona",
            "add",
            "z",
            "--picture",
            "p.png",
            "--voice",
            "nope:zz",
        ],
    );
    assert!(v.to_string().contains("engine:id"), "{v}");
    let v = run(
        p,
        &[
            "plan",
            "--brief",
            r#"{"tts":"none","character":{"prompt":"A baker"},"scenes":[{"script":"hello","generate":{"still":true,"prompt":"Baking bread"}}]}"#,
        ],
    );
    assert!(v.to_string().contains("reference picture"), "{v}");
}

#[test]
fn old_run_keeps_recorded_voice_or_edge_when_local_becomes_ready() {
    let Some(ff) = common::ready() else { return };
    let e = common::Env::new(&ff);
    let p = e.dir.path();
    let (code, v) = e.make(
        "The speaker must stay the same.",
        "ok",
        &["--until", "voice"],
    );
    assert_eq!(code, 0, "{v}");
    let id = v["run_id"].as_str().unwrap();
    let dir = p.join(".scriptvox/runs").join(id);
    for name in scriptvox::kokoro_rust::PINS {
        let pin = scriptvox::provision::pin(name).unwrap();
        for bin in pin.bins {
            let f = p
                .join("data/tools")
                .join(&pin.name)
                .join(&pin.version)
                .join(bin);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, []).unwrap();
        }
    }
    let mut a: Value =
        serde_json::from_slice(&std::fs::read(dir.join("request.json")).unwrap()).unwrap();
    assert_eq!(a["tts"], "edge");
    assert_eq!(a["voice"], "en-US-AndrewNeural");
    a["tts"] = Value::Null;
    a["voice"] = Value::Null;
    std::fs::write(dir.join("request.json"), serde_json::to_vec(&a).unwrap()).unwrap();
    let args = ["resume", id, "--plan"];
    let v = run(p, &args);
    assert!(v.to_string().contains("TTS edge"), "{v}");
    std::fs::write(
        dir.join("receipt.json"),
        r#"{"voice":{"engine":"edge","id":"en-US-AvaNeural"}}"#,
    )
    .unwrap();
    let v = run(p, &args);
    assert!(v.to_string().contains("TTS edge en-US-AvaNeural"), "{v}");
    assert_eq!(
        run(p, &["resume", id, "--plan", "--local-only"])["ok"],
        false
    );
}

#[test]
fn unknown_3d_shape_lists_supported_shapes() {
    let d = tempfile::tempdir().unwrap();
    let v = run(
        d.path(),
        &[
            "plan",
            "--brief",
            r#"{"tts":"none","scenes":[{"script":"The shape.","html":"template:3d","html_data":{"shape":"cube"}}]}"#,
        ],
    );
    assert!(
        v.to_string().contains("knot, torus, box, sphere or card"),
        "{v}"
    );
}
