mod common;
use assert_cmd::Command;
use serde_json::Value;

fn rvx() -> Command {
    let mut c = common::bin();
    for v in scriptvox::agent_mode::VARS
        .iter()
        .chain(scriptvox::redact::KEY_VARS.iter())
    {
        c.env_remove(v);
    }
    c
}

fn last_envelope(stdout: &[u8]) -> Value {
    let s = String::from_utf8_lossy(stdout);
    let line = s.lines().last().expect("stdout has a line");
    let v: Value = serde_json::from_str(line).expect("last stdout line is JSON");
    assert_eq!(v["schema"], "scriptvox.result/v1");
    v
}

#[test]
fn every_subcommand_is_agent_safe() {
    // A temp cwd: some commands (demo) write files where they run.
    let cwd = tempfile::tempdir().unwrap();
    for sub in scriptvox::cli::tree().get_subcommands() {
        let name = sub.get_name().to_string();
        if name == "mcp" {
            // A protocol server: stdout carries JSON-RPC only. With no input it must end at once, quietly.
            let out = rvx().current_dir(cwd.path()).arg("mcp").output().unwrap();
            assert!(
                out.status.success() && out.stdout.is_empty(),
                "mcp with empty stdin"
            );
            continue;
        }
        if name == "serve" {
            // A server: it runs until stopped. Its first line is an envelope with the address; then it is stopped.
            use std::io::BufRead;
            let mut child = common::std_bin()
                .env("CLAUDECODE", "1")
                .current_dir(cwd.path())
                .args(["serve", "--port", "0"])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let mut line = String::new();
            std::io::BufReader::new(child.stdout.take().unwrap())
                .read_line(&mut line)
                .unwrap();
            let _ = child.kill();
            let _ = child.wait();
            let v: serde_json::Value = serde_json::from_str(&line).unwrap();
            assert!(
                v["ok"] == true
                    && v["url"]
                        .as_str()
                        .is_some_and(|u| u.starts_with("http://127.0.0.1:")),
                "{line}"
            );
            continue;
        }
        let out = rvx()
            .env("CLAUDECODE", "1")
            .current_dir(cwd.path())
            .arg(&name)
            .output()
            .unwrap();
        for stream in [&out.stdout, &out.stderr] {
            assert!(!stream.contains(&0x1b), "{name}: ANSI escape in output");
        }
        last_envelope(&out.stdout);
    }
}

#[test]
fn claudecode_switches_agent_mode_on() {
    let out = rvx().env("CLAUDECODE", "1").arg("status").output().unwrap();
    assert_eq!(last_envelope(&out.stdout)["agent_mode"], true);
}

#[test]
fn no_tty_alone_is_not_agent_mode() {
    let out = rvx().arg("status").output().unwrap();
    assert_eq!(last_envelope(&out.stdout)["agent_mode"], false);
}

#[test]
fn ci_run_stays_quiet_on_stderr() {
    let out = rvx().env("CI", "1").arg("status").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).lines().count() <= 15);
}

#[test]
fn key_values_are_redacted() {
    let key = "pexels-0123456789abcdef";
    let out = rvx()
        .env("PEXELS_API_KEY", key)
        .args([key, "--json"])
        .output()
        .unwrap();
    let all = [out.stdout, out.stderr].concat();
    assert!(!String::from_utf8_lossy(&all).contains(key), "key leaked");
    assert!(String::from_utf8_lossy(&all).contains("***"));
}

#[test]
fn help_shows_money_flags_only_where_they_count() {
    let help = |cmd: &str| {
        let out = rvx().args([cmd, "--help"]).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    assert!(!help("check").contains("--approve"));
    assert!(help("make").contains("--approve"));
    assert!(help("resume").contains("--max-spend"));
    // Still accepted, so a command written from the top-level help never fails on them.
    let out = rvx()
        .args(["check", "--approve", "x", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success());
}

#[test]
fn a_wrong_flag_is_named_with_the_right_one() {
    let o = common::bin()
        .args(["snapshot", "x", "--sheets", "9", "--json"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let m = v["error"]["message"].as_str().unwrap();
    assert!(m.contains("'--sheets'") && m.contains("'--sheet'"), "{m}");
}

/// Agent-first eval 3 Dec night: with a global flag first, the usage error named `--use-system` as the command and gave the top help.
#[test]
fn a_usage_error_after_a_global_flag_names_the_command() {
    let o = common::bin()
        .args(["--use-system", "presenter", "in.png", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["command"], "presenter", "{v}");
    // The fix names the usage line, so the required `--audio` shows (eval 5 Dec).
    assert_eq!(
        v["error"]["fix"],
        "Its usage: `scriptvox presenter [OPTIONS] --audio <AUDIO> <PICTURE>`. Run `scriptvox presenter --help` for the options.",
        "{v}"
    );
    // A global flag with a value before the command: still the command's usage.
    let o = common::bin()
        .args(["--max-spend", "5", "presenter", "in.png", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .starts_with("Its usage: `scriptvox presenter "),
        "{v}"
    );
    // A nested command gets its own usage, not the one of its parent.
    let o = common::bin()
        .args(["serve", "token", "add", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        v["error"]["fix"],
        "Its usage: `scriptvox serve token add [OPTIONS] --scope <SCOPE>`. Run `scriptvox serve token add --help` for the options.",
        "{v}"
    );
}

/// A 1x1 PNG: the media check reads the bytes, and the part check comes before FFmpeg.
const PNG: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

/// Agent-first eval 3 Dec night: `--plan upscale` wrote the picture. A command that runs a model on the CPU only plans with `--plan`.
#[test]
fn plan_on_a_local_model_command_runs_nothing() {
    let d = tempfile::tempdir().unwrap();
    let data = d.path().join("data");
    let plan = |args: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_DATA", &data)
            // No FFmpeg: the size is "not checked", and nothing is downloaded.
            .env_remove("SCRIPTVOX_FFMPEG")
            .arg("--plan")
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        (o.status.code(), v)
    };
    // A missing input is exit 2, as in the command.
    let (code, v) = plan(&["upscale", "in.png"]);
    assert_eq!(code, Some(2), "{v}");
    std::fs::write(d.path().join("in.png"), PNG).unwrap();
    std::fs::write(d.path().join("a.wav"), b"RIFF\0\0\0\0WAVEfmt ").unwrap();
    for args in [
        vec!["upscale", "in.png", "--out", "big.png"],
        vec![
            "edit-image",
            "in.png",
            "--prompt",
            "red sky",
            "--out",
            "e.png",
        ],
        vec!["presenter", "in.png", "--audio", "a.wav", "--own"],
        vec!["depth", "in.png"],
        vec!["face", "restore", "in.png"],
    ] {
        let (code, v) = plan(&args);
        assert_eq!(code, Some(0), "{args:?}: {v}");
        assert_eq!(v["plan"]["cost_usd"], 0, "{v}");
        // The output path, absolute, from the command's own default (eval 3 Dec night).
        let out = std::path::Path::new(v["plan"]["output"].as_str().unwrap());
        let want = match args[0] {
            "upscale" => "big.png",
            "edit-image" => "e.png",
            "presenter" => "scriptvox-out/in-presenter.mp4",
            "depth" => "scriptvox-out/depth",
            _ => "scriptvox-out/in-restored.png",
        };
        assert!(out.is_absolute() && out.ends_with(want), "{args:?}: {v}");
        assert!(
            v["plan"]["size"]
                .as_str()
                .unwrap()
                .starts_with("not checked"),
            "{v}"
        );
        assert_eq!(v["plan"]["network"], false, "{v}");
        assert!(v["next"].to_string().contains("without --plan"), "{v}");
        if args[0] != "upscale" {
            assert!(v["next"].to_string().contains("--dry-run"), "{args:?}: {v}");
        }
    }
    let made = std::fs::read_dir(d.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| !["data", "in.png", "a.wav"].contains(&e.file_name().to_str().unwrap()))
        .count();
    assert_eq!(made, 0, "nothing is written");
}

/// Agent-first eval 3 Dec night (open item, closed 4 Dec): `--plan` did not check whose face it is. `presenter` and
/// `face swap` now give, in the plan, the refusal of the real run (same exit, error and next), from the same function.
#[test]
fn plan_checks_whose_face_as_the_command_does() {
    let d = tempfile::tempdir().unwrap();
    let data = d.path().join("data");
    let run = |plan: bool, args: &[&str]| {
        let mut c = common::bin();
        c.current_dir(d.path())
            .env("SCRIPTVOX_DATA", &data)
            .env_remove("SCRIPTVOX_FFMPEG");
        if plan {
            c.arg("--plan");
        }
        let o = c.args(args).arg("--json").output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        (o.status.code(), v)
    };
    std::fs::write(d.path().join("in.png"), PNG).unwrap();
    std::fs::write(d.path().join("face.png"), PNG).unwrap();
    std::fs::write(d.path().join("a.wav"), b"RIFF\0\0\0\0WAVEfmt ").unwrap();
    // A file that is not media is refused first, as in the run.
    std::fs::write(d.path().join("list.m3u"), b"#EXTM3U\n").unwrap();
    let bad = ["presenter", "face.png", "--audio", "list.m3u", "--own"];
    let (code, planned) = run(true, &bad);
    let (real_code, real) = run(false, &bad);
    assert_eq!((code, real_code), (Some(2), Some(2)), "{planned} {real}");
    assert_eq!(planned["error"], real["error"]);
    for args in [
        vec!["presenter", "face.png", "--audio", "a.wav"],
        vec!["face", "swap", "in.png", "--face", "face.png"],
    ] {
        // No word of whose face: exit 10, the consent question.
        let (code, planned) = run(true, &args);
        assert_eq!(code, Some(10), "{args:?}: {planned}");
        assert_eq!(planned["needs_input"][0]["kind"], "consent", "{planned}");
        let (real_code, real) = run(false, &args);
        assert_eq!(real_code, code, "{args:?}: {real}");
        for k in ["error", "needs_input", "next"] {
            assert_eq!(planned[k], real[k], "{args:?} {k}");
        }
        // --generated with no run of this project that made it: exit 2 in both.
        let generated = [args.as_slice(), &["--generated"]].concat();
        let (code, planned) = run(true, &generated);
        let (real_code, real) = run(false, &generated);
        assert_eq!((code, real_code), (Some(2), Some(2)), "{planned} {real}");
        assert_eq!(planned["error"], real["error"]);
        // With consent the plan passes, and says what it was.
        let own = [args.as_slice(), &["--own"]].concat();
        let (code, v) = run(true, &own);
        assert_eq!(code, Some(0), "{own:?}: {v}");
        assert_eq!(v["plan"]["consent"]["kind"], "own", "{v}");
    }
    let made = std::fs::read_dir(d.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            !["data", "in.png", "face.png", "a.wav", "list.m3u"]
                .contains(&e.file_name().to_str().unwrap())
        })
        .count();
    assert_eq!(made, 0, "nothing is written");
    assert!(!data.join("tools").exists(), "nothing is downloaded");
}

/// Agent-first eval 3 Dec night: exit 10 for a part not set up had no `next` for `depth` and `presenter`; it is now the dry run.
#[test]
fn a_part_not_set_up_names_its_dry_run_in_next() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("in.png"), PNG).unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_DATA", d.path().join("data"))
        .args(["depth", "in.png", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(10), "{v}");
    assert_eq!(v["next"][0], "scriptvox setup depth --dry-run", "{v}");
}

/// Agent-first eval 5 Dec: the plan of a depth turn named only `setup depth`, and the run then stopped on image-local.
#[test]
fn the_plan_of_a_depth_turn_names_both_parts() {
    let d = tempfile::tempdir().unwrap();
    // A real picture: the plan reads its size with FFprobe, and some FFprobe builds refuse the 1x1 PNG of `PNG`.
    let pic = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/media/02-fractal.jpg");
    std::fs::copy(pic, d.path().join("in.jpg")).unwrap();
    let o = rvx()
        .current_dir(d.path())
        .env("SCRIPTVOX_DATA", d.path().join("data"))
        .args([
            "--plan",
            "edit-image",
            "in.jpg",
            "--angle",
            "from_left",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    assert_eq!(v["next"][0], "scriptvox setup image-local --dry-run", "{v}");
    assert_eq!(v["next"][1], "scriptvox setup depth --dry-run", "{v}");
}

/// Agent-first eval 5 Dec: a `generate` scene with no key for any video row was exit 10 with only "keys set fal" (for
/// the person) and an empty `next`. The fix names the free local path an agent can take itself (a still with
/// `image-local`), and `next` its dry run.
#[test]
fn a_clip_with_no_key_names_the_free_local_still() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("b.json"),
        r#"{"scenes":[{"script":"The old harbour at dawn.","generate":{"prompt":"dhows at dawn"}}]}"#,
    )
    .unwrap();
    let o = rvx()
        .current_dir(d.path())
        .env("SCRIPTVOX_DATA", d.path().join("data"))
        .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
        .args(["plan", "--brief", "b.json", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(10), "{v}");
    let fix = v["error"]["fix"].as_str().unwrap();
    assert!(
        fix.contains("\"still\": true") && fix.contains("keys set"),
        "{v}"
    );
    assert_eq!(v["next"][0], "scriptvox setup image-local --dry-run", "{v}");
}

/// A run folder can come from another person: a video its result.json names outside the project is not read.
#[test]
fn snapshot_reads_no_result_video_outside_the_project() {
    let outside = tempfile::tempdir().unwrap();
    let pic = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/media/01-testcard.mp4");
    let far = outside.path().join("far.mp4");
    std::fs::copy(pic, &far).unwrap();
    let d = tempfile::tempdir().unwrap();
    let run = d.path().join(".scriptvox/runs/r_abc123");
    std::fs::create_dir_all(&run).unwrap();
    let result = serde_json::json!({"ok": true, "artifacts": {"video": far.display().to_string()}});
    std::fs::write(run.join("result.json"), result.to_string()).unwrap();
    let o = rvx()
        .current_dir(d.path())
        .env("SCRIPTVOX_DATA", d.path().join("data"))
        .args(["snapshot", "r_abc123", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["error"]["code"], "SVX_USAGE", "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("not a video file"),
        "{v}"
    );
}
