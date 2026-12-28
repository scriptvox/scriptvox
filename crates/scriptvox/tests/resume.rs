#![cfg(unix)]
//! Chunked render: kill and resume, and the watchdog (RVX-017).
mod common;
use common::*;
use serde_json::Value;
use std::path::Path;

fn json(out: &std::process::Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or(Value::Null)
}

const SCRIPT: &str = "First shot here. Second shot now. Third one comes. And the last.";

#[test]
fn killed_render_resumes_and_matches_a_clean_render() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    with_media(&e);
    std::fs::write(e.dir.path().join("s.txt"), SCRIPT).unwrap();
    let make = |fault: Option<&str>, out: &str| {
        let mut c = e.cmd("ok");
        c.env("SCRIPTVOX_CHUNK_S", "1").args([
            "make", "--script", "s.txt", "--media", "media", "--json", "--out", out,
        ]);
        if let Some(n) = fault {
            c.env("SCRIPTVOX_FAULT_AFTER_CHUNKS", n);
        }
        c.output().unwrap()
    };
    // 3.6 s at 1 s chunks = 4 chunks. Stop after 2, as a kill would.
    let out = make(Some("2"), "a.mp4");
    assert_eq!(out.status.code(), Some(1), "{}", json(&out));
    let out = make(None, "a.mp4");
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(
        (
            v["metrics"]["chunks"].as_u64(),
            v["metrics"]["resumed_from_chunk"].as_u64()
        ),
        (Some(4), Some(2)),
        "{v}"
    );
    // A clean render of the same job (the chunks were removed after success).
    let out = make(None, "b.mp4");
    assert_eq!(json(&out)["metrics"]["resumed_from_chunk"], 0);
    let psnr = std::process::Command::new(&ff)
        .current_dir(e.dir.path())
        .args([
            "-hide_banner",
            "-i",
            "a.mp4",
            "-i",
            "b.mp4",
            "-lavfi",
            "[0:v][1:v]psnr",
            "-f",
            "null",
            "-",
        ])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&psnr.stderr);
    let avg = err
        .split("average:")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .unwrap();
    assert!(
        avg == "inf" || avg.parse::<f64>().unwrap() >= 50.0,
        "PSNR {avg}"
    );
}

/// A kept chunk with the wrong length: the readback refuses the video, the fix line says what to do, and doing it works.
#[test]
fn a_bad_kept_chunk_fails_the_readback_with_a_fix_that_works() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    with_media(&e);
    std::fs::write(e.dir.path().join("s.txt"), SCRIPT).unwrap();
    let make = |fault: Option<&str>| {
        let mut c = e.cmd("ok");
        c.env("SCRIPTVOX_CHUNK_S", "1").args([
            "make", "--script", "s.txt", "--media", "media", "--json", "--out", "a.mp4",
        ]);
        if let Some(n) = fault {
            c.env("SCRIPTVOX_FAULT_AFTER_CHUNKS", n);
        }
        let o = c.output().unwrap();
        (o.status.code(), json(&o))
    };
    assert_eq!(make(Some("2")).0, Some(1));
    // The second kept chunk loses most of its frames, as a file cut short would.
    let chunks = e.dir.path().join(".scriptvox/chunks");
    let key = std::fs::read_dir(&chunks)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let st = std::process::Command::new(&ff)
        .args(["-v", "error", "-i"])
        .arg(key.join("chunk_0001.mp4"))
        .args(["-frames:v", "3", "-y"])
        .arg(key.join("short.mp4"))
        .status()
        .unwrap();
    assert!(st.success());
    std::fs::rename(key.join("short.mp4"), key.join("chunk_0001.mp4")).unwrap();
    let (code, v) = make(None);
    assert_eq!(code, Some(3), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("readback: "),
        "{v}"
    );
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("run the same command again"),
        "{v}"
    );
    // The fix: the same command again.
    let (code, v) = make(None);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["resumed_from_chunk"], 0, "{v}");
}

/// A fake ffmpeg in `fakebin/`: the render pass (the only one with -progress) runs `render`, a shell body that ends
/// by itself in at most 60 s; every other call is the real FFmpeg.
fn fake_ffmpeg(e: &Env, ff: &str, render: &str) -> std::path::PathBuf {
    let fake = e.dir.path().join("fakebin");
    std::fs::create_dir_all(&fake).unwrap();
    let script = format!("#!/bin/sh\nfor a in \"$@\"; do [ \"$a\" = \"-progress\" ] && {{ {render}\n exit 0; }}; done\nexec '{ff}' \"$@\"\n");
    std::fs::write(fake.join("ffmpeg"), script).unwrap();
    std::os::unix::fs::symlink(
        Path::new(&ff).with_file_name("ffprobe"),
        fake.join("ffprobe"),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(fake.join("ffmpeg"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(e.dir.path().join("s.txt"), "Hello there.").unwrap();
    fake.join("ffmpeg")
}

/// `make` with a fake ffmpeg and the watchdog limits `stall` (s) and `wall_x`: exit 7, the message, and the time it took.
fn watched(render: &str, stall: &str, wall_x: &str, says: &str) {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let fake = fake_ffmpeg(&e, &ff, render);
    let t0 = std::time::Instant::now();
    let out = e
        .cmd("ok")
        .env("SCRIPTVOX_FFMPEG", fake)
        .env("SCRIPTVOX_WATCHDOG_S", stall)
        .env("SCRIPTVOX_WALL_X", wall_x)
        .args(["make", "--script", "s.txt", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(7), "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains(says),
        "{v}"
    );
    assert!(v["error"]["fix"].as_str().unwrap().contains("resumes"));
    assert!(
        t0.elapsed().as_secs() < 55,
        "the watchdog acted, not the fake's 60 s"
    );
}

#[test]
fn watchdog_kills_a_stalled_render_with_exit_7() {
    // Silent: no progress block at all.
    watched("sleep 60", "2", "60", "no progress for 2 s");
}

/// The orphan FFmpeg of a `make` render (ran for days): FFmpeg 9.0.1 prints a progress block every half second even
/// when no frame moves.
#[test]
fn watchdog_kills_a_render_whose_progress_blocks_do_not_move() {
    watched(
        "i=0; while [ $i -lt 300 ]; do i=$((i+1)); printf 'frame=10\\nout_time_us=333333\\nprogress=continue\\n'; sleep 0.2; done",
        "2",
        "60",
        "no progress for 2 s",
    );
}

/// Frames move, but far slower than the length allows: the wall limit (10 s + 0.5 x the length) stops it. A stall
/// limit of 10 s keeps a slow beat on a busy machine from firing first.
#[test]
fn watchdog_kills_a_render_over_its_wall_time() {
    watched(
        "i=0; while [ $i -lt 300 ]; do i=$((i+1)); printf 'frame=%d\\nprogress=continue\\n' $i; sleep 0.2; done",
        "10",
        "0.5",
        "longer than the limit",
    );
}

/// A `scriptvox` killed with SIGKILL during the render leaves no FFmpeg behind (Linux: PR_SET_PDEATHSIG).
#[cfg(target_os = "linux")]
#[test]
fn a_killed_parent_leaves_no_ffmpeg() {
    use std::time::{Duration, Instant};
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let pid_file = e.dir.path().join("ff.pid");
    let fake = fake_ffmpeg(
        &e,
        &ff,
        &format!("echo $$ > '{}'; exec sleep 60", pid_file.display()),
    );
    let mut c = common::std_bin();
    c.args(["make", "--script", "s.txt", "--json"])
        .current_dir(e.dir.path())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    for (k, v) in e.cmd("ok").get_envs() {
        if let Some(v) = v {
            c.env(k, v);
        }
    }
    c.env("SCRIPTVOX_FFMPEG", fake);
    let mut child = c.spawn().unwrap();
    let t0 = Instant::now();
    let pid = loop {
        if let Some(p) = std::fs::read_to_string(&pid_file)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
        {
            break p;
        }
        if t0.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            panic!("the render pass never started");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let proc = Path::new("/proc").join(pid.to_string());
    assert!(proc.exists(), "the fake ffmpeg runs");
    child.kill().unwrap();
    child.wait().unwrap();
    let t0 = Instant::now();
    // A zombie waits for init to reap it: gone or zombie both mean the process ended.
    let ended = || {
        std::fs::read_to_string(proc.join("stat")).map_or(true, |s| {
            s.rsplit(')')
                .next()
                .is_some_and(|r| r.trim_start().starts_with('Z'))
        })
    };
    while !ended() {
        assert!(
            t0.elapsed() < Duration::from_secs(5),
            "ffmpeg {pid} still runs after its parent was killed"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Many looped stills, one per scene, in the chunked render: every input has its length, and the render ends.
#[test]
fn many_looped_stills_render_and_end() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let media = e.dir.path().join("media");
    std::fs::create_dir_all(&media).unwrap();
    let still = root().join("fixtures/media/04-cells.jpg");
    for i in 0..12 {
        std::fs::copy(&still, media.join(format!("p{i:02}.jpg"))).unwrap();
    }
    let script: String = (1..=12)
        .map(|i| format!("Shot number {i} here. "))
        .collect();
    std::fs::write(e.dir.path().join("s.txt"), script).unwrap();
    let t0 = std::time::Instant::now();
    let out = e
        .cmd("ok")
        .env("SCRIPTVOX_CHUNK_S", "1")
        .env("SCRIPTVOX_WATCHDOG_S", "30")
        .args(["make", "--script", "s.txt", "--media", "media", "--json"])
        .timeout(std::time::Duration::from_secs(300))
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert!(v["metrics"]["chunks"].as_u64().unwrap() > 1, "{v}");
    assert!(t0.elapsed().as_secs() < 300);
}

#[test]
fn only_scene_cuts_one_scene_from_the_cache_with_no_new_run() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let p = e.dir.path();
    let brief = serde_json::json!({"tts": "none", "aspect": "9:16", "scenes": [
        {"script": "One short scene to start with here.", "card": {"kind": "title", "text": "First"}},
        {"script": "A second scene that the agent fixes now.", "card": {"kind": "title", "text": "Second"}},
        {"script": "And a third one to end the short video.", "card": {"kind": "title", "text": "Third"}},
    ]});
    std::fs::write(p.join("b.json"), brief.to_string()).unwrap();
    let v = json(
        &e.cmd("ok")
            .args(["make", "--brief", "b.json", "--out", "a.mp4", "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(v["status"], "ok", "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let runs = || {
        std::fs::read_dir(p.join(".scriptvox/runs"))
            .unwrap()
            .count()
    };
    let before = runs();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--only-scene", "2", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["metrics"]["cost_usd"], 0.0, "{v}");
    assert_eq!(runs(), before, "no new run: nothing was planned or called");
    let clip = v["artifacts"]["video"].as_str().unwrap().to_string();
    let dur = |f: &str| -> f64 {
        let o = std::process::Command::new(Path::new(&ff).with_file_name("ffprobe"))
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration",
                "-of",
                "csv=p=0",
                f,
            ])
            .output()
            .unwrap();
        String::from_utf8_lossy(&o.stdout).trim().parse().unwrap()
    };
    let (start, end) = (
        v["metrics"]["start_s"].as_f64().unwrap(),
        v["metrics"]["end_s"].as_f64().unwrap(),
    );
    assert!(start > 0.0 && end > start, "{v}");
    assert!(
        (dur(&clip) - (end - start)).abs() < 0.2,
        "{} {start} {end}",
        dur(&clip)
    );
    assert!(dur(&clip) < dur(p.join("a.mp4").to_str().unwrap()) - 1.0);
    // --range: any stretch in seconds, the same path. Frame-exact: re-encoded, so the length is the asked one.
    let before_range = runs();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--range", "0.5:2.25", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["metrics"]["cost_usd"], 0.0, "{v}");
    assert_eq!(runs(), before_range, "no new run");
    let part = v["artifacts"]["video"].as_str().unwrap().to_string();
    assert!(part.ends_with("a.range0.5-2.25.mp4"), "{v}");
    assert!((dur(&part) - 1.75).abs() < 0.1, "{}", dur(&part));
    for bad in ["5:2", "0:999", "x:2", "-1:2"] {
        let out = e
            .cmd("ok")
            .args(["resume", &run, "--range", bad, "--json"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{bad} {}", json(&out));
    }
    // Out of range and a run with no scenes say so.
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--only-scene", "9", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", json(&out));
    assert!(json(&out)["error"]["message"]
        .as_str()
        .unwrap()
        .contains("3 scenes"));
    // A changed title makes a new run through the normal path, and cuts from that.
    std::fs::write(
        p.join("p.json"),
        serde_json::json!({"hook": "New hook"}).to_string(),
    )
    .unwrap();
    let out = e
        .cmd("ok")
        .args([
            "resume",
            &run,
            "--only-scene",
            "1",
            "--patch",
            "p.json",
            "--json",
        ])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(runs(), before + 1, "{v}");
    assert!(
        std::path::Path::new(v["artifacts"]["scene_video"].as_str().unwrap()).is_file(),
        "{v}"
    );
    // --range with a change follows the same path: a new run, then the cut from it.
    let out = e
        .cmd("ok")
        .args([
            "resume", &run, "--range", "0.5:1.5", "--patch", "p.json", "--json",
        ])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    let part = v["artifacts"]["scene_video"].as_str().unwrap().to_string();
    assert!((dur(&part) - 1.0).abs() < 0.1, "{v}");
    // `--plan` shows the plan of the child and starts no run (skills test, 11 Nov 2026: it started one).
    let now = runs();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--patch", "p.json", "--plan", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert!(v["plan_id"].is_string() && v["stages"].is_array(), "{v}");
    assert_eq!(v["patched"][0], "hook", "{v}");
    // Its step is the same resume without --plan, not `make` (eval 7 Dec).
    assert_eq!(
        v["next"][0],
        format!("scriptvox resume {run} --patch p.json --json"),
        "{v}"
    );
    assert_eq!(runs(), now, "{v}");
    // A number where the brief takes one (`music_from: 5`, `caption_size: 115`) fits a patch too (eval 7 Dec).
    // The JSON itself works as well as a file (an MCP client may not write files; eval 7 Dec).
    let out = e
        .cmd("ok")
        .args([
            "resume",
            &run,
            "--patch",
            r#"{"caption_size": "large"}"#,
            "--plan",
            "--json",
        ])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["patched"][0], "caption_size", "{v}");
    // A look in a patch (row 12): it brings every one of its values, so it replaces an earlier look's.
    let out = e
        .cmd("ok")
        .args([
            "resume",
            &run,
            "--patch",
            r#"{"captions": "punch"}"#,
            "--plan",
            "--json",
        ])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    for k in [
        "captions",
        "caption_size",
        "caption_outline",
        "caption_box",
        "caption_colour",
        "accent",
        "caption_case",
    ] {
        assert!(
            v["patched"].as_array().unwrap().iter().any(|p| p == k),
            "{k}: {v}"
        );
    }
    std::fs::write(e.dir.path().join("num.json"), r#"{"caption_size": 115}"#).unwrap();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--patch", "num.json", "--plan", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    // This run has no music file, so the cut is refused, but for that reason, not the number's type.
    std::fs::write(e.dir.path().join("num.json"), r#"{"music_from": 5}"#).unwrap();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--patch", "num.json", "--plan", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("this brief has none"),
        "{v}"
    );
    // A patch keeps the brief's rule: captions at the top with a hook is refused, as in a brief (eval 7 Dec).
    std::fs::write(
        e.dir.path().join("top.json"),
        r#"{"hook": "A hook", "caption_at": "top"}"#,
    )
    .unwrap();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--patch", "top.json", "--plan", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("caption_at"),
        "{v}"
    );
    // `caption_at: auto` in a patch: refused with the two calls, not taken as the bottom.
    std::fs::write(e.dir.path().join("auto.json"), r#"{"caption_at": "auto"}"#).unwrap();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--patch", "auto.json", "--plan", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(2), "{v}");
    assert!(
        v["error"]["fix"].as_str().unwrap().contains("large@auto"),
        "{v}"
    );
    // later-1: a cut that fails after the run stays a finding. The run id and the video are not lost.
    let out = e
        .cmd("ok")
        .args([
            "resume",
            &run,
            "--only-scene",
            "9",
            "--patch",
            "p.json",
            "--json",
        ])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert!(v["run_id"].as_str().unwrap().contains(&run), "{v}");
    assert!(
        std::path::Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file(),
        "{v}"
    );
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["gate"] == "only_scene" && f["status"] == "warn"),
        "{v}"
    );
}

/// make-8: a resume of a run that a live supervisor still works on is refused.
#[test]
fn resume_refuses_a_parent_that_is_still_running() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let p = e.dir.path();
    let (code, v) = e.make("A short video to resume.", "ok", &[]);
    assert_eq!(code, 0, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    // The state of a live supervisor: no result yet, and a live pid (this test) on the run.
    std::fs::remove_file(p.join(".scriptvox/runs").join(&run).join("result.json")).unwrap();
    let db = rusqlite::Connection::open(p.join(".scriptvox/state.db")).unwrap();
    db.execute(
        "UPDATE runs SET pid = ?1 WHERE id = ?2",
        rusqlite::params![std::process::id(), run],
    )
    .unwrap();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--wait", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("still running"),
        "{v}"
    );
}

/// make-2: new words drop the parent's scenes and cards, in a brief and in a patch. The same words keep them.
#[test]
fn new_words_drop_the_parents_scenes_and_the_same_words_keep_them() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let p = e.dir.path();
    let write = |n: &str, v: serde_json::Value| std::fs::write(p.join(n), v.to_string()).unwrap();
    write(
        "b.json",
        serde_json::json!({"tts": "none", "aspect": "9:16", "scenes": [
            {"script": "One short scene to start with here.", "card": {"kind": "title", "text": "OLD ONE"}},
            {"script": "A second scene that ends it all now.", "card": {"kind": "title", "text": "OLD TWO"}},
        ]}),
    );
    let v = json(
        &e.cmd("ok")
            .args(["make", "--brief", "b.json", "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(v["status"], "ok", "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let scenes = |how: &str, file: &str| {
        let v = json(
            &e.cmd("ok")
                .args(["resume", &run, how, file, "--wait", "--json"])
                .output()
                .unwrap(),
        );
        assert_eq!(v["status"], "ok", "{v}");
        let req = p
            .join(".scriptvox/runs")
            .join(v["run_id"].as_str().unwrap())
            .join("request.json");
        let req: Value = serde_json::from_str(&std::fs::read_to_string(req).unwrap()).unwrap();
        req["scenes"].as_array().map_or(0, Vec::len)
    };
    let new = "A totally new script that has other words in it, and it runs for a while.";
    write(
        "new.json",
        serde_json::json!({"tts": "none", "aspect": "9:16", "script": new}),
    );
    assert_eq!(scenes("--brief", "new.json"), 0, "a brief with new words");
    write("p.json", serde_json::json!({"script": new}));
    assert_eq!(scenes("--patch", "p.json"), 0, "a patch with new words");
    let same = "One short scene to start with here. A second scene that ends it all now.";
    write("same.json", serde_json::json!({"script": same}));
    assert_eq!(
        scenes("--patch", "same.json"),
        2,
        "the same words keep the scenes"
    );
}

/// make-3: a file changed in place after a failed render does not reuse the chunks of the old file.
#[test]
fn a_media_file_changed_in_place_starts_the_render_over() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    with_media(&e);
    std::fs::write(e.dir.path().join("s.txt"), SCRIPT).unwrap();
    let make = |fault: Option<&str>| {
        let mut c = e.cmd("ok");
        c.env("SCRIPTVOX_CHUNK_S", "1")
            .args(["make", "--script", "s.txt", "--media", "media", "--json"]);
        if let Some(n) = fault {
            c.env("SCRIPTVOX_FAULT_AFTER_CHUNKS", n);
        }
        json(&c.output().unwrap())
    };
    let v = make(Some("2"));
    assert_eq!(v["ok"], false, "{v}");
    // Same path, new bytes (a JPEG decoder stops at its end marker, so the picture still opens).
    let photo = e.dir.path().join("media/02-fractal.jpg");
    let mut bytes = std::fs::read(&photo).unwrap();
    bytes.push(0);
    std::fs::write(&photo, bytes).unwrap();
    let v = make(None);
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["metrics"]["resumed_from_chunk"], 0, "{v}");
}

/// make-8: a running child blocks a sister resume, which would share the parent's folders and jobs.
#[test]
fn resume_refuses_while_a_child_of_the_run_is_running() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let p = e.dir.path();
    let (code, v) = e.make("A short video to resume.", "ok", &[]);
    assert_eq!(code, 0, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--wait", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    let child = v["run_id"].as_str().unwrap().to_string();
    std::fs::remove_file(p.join(".scriptvox/runs").join(&child).join("result.json")).unwrap();
    let db = rusqlite::Connection::open(p.join(".scriptvox/state.db")).unwrap();
    db.execute(
        "UPDATE runs SET pid = ?1 WHERE id = ?2",
        rusqlite::params![std::process::id(), child],
    )
    .unwrap();
    let out = e
        .cmd("ok")
        .args(["resume", &run, "--wait", "--json"])
        .output()
        .unwrap();
    let v = json(&out);
    assert_eq!(out.status.code(), Some(2), "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains(&child),
        "{v}"
    );
}

/// docs/specs/resume-scene-voice.md: `resume --patch` with new words in scene 2 voices scene 2 alone. Scenes 1 and 3
/// come from the voice cache at the parent's pace, with the same samples, and scene 1 keeps its start time.
#[test]
fn a_change_in_one_scene_voices_that_scene_alone_and_keeps_the_pace() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let p = e.dir.path();
    let scenes = |second: &str| {
        serde_json::json!([
            {"script": "One short scene to start with here."},
            {"script": second},
            {"script": "And a third one to end the short video."},
        ])
    };
    // Three reads of 3 s and two breaths are about 9.6 s: 9 s needs a tempo change.
    let brief = serde_json::json!({"aspect": "9:16", "duration": 9, "scenes": scenes("A second scene that the agent fixes now.")});
    std::fs::write(p.join("b.json"), brief.to_string()).unwrap();
    let parent = json(
        &e.cmd("ok")
            .args(["make", "--brief", "b.json", "--out", "a.mp4", "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(parent["status"], "ok", "{parent}");
    assert_ne!(parent["metrics"]["voice_tempo"], 1.0, "{parent}");
    let run = parent["run_id"].as_str().unwrap().to_string();
    let patch = serde_json::json!({"scenes": scenes("Other words for the scene in the middle.")});
    std::fs::write(p.join("p.json"), patch.to_string()).unwrap();
    let plan = json(
        &e.cmd("ok")
            .args(["resume", &run, "--patch", "p.json", "--plan", "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(plan["voiced_again"], serde_json::json!([2]), "{plan}");
    let explain = plan["stages"][0]["explain"].as_str().unwrap_or_default();
    assert!(
        explain.contains("voiced again: scene 2; voice kept: scene 1, 3"),
        "{plan}"
    );
    // The kept pace may miss `duration`: a `fit` warn with its fix, and the fix command in `next`.
    let fix = format!("scriptvox resume {run} --patch p.json --duration 9");
    let fit = plan["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "fit")
        .unwrap_or_else(|| panic!("no fit finding: {plan}"));
    assert_eq!(fit["status"], "warn", "{plan}");
    assert!(fit["fix"].as_str().unwrap().contains(&fix), "{plan}");
    assert_eq!(plan["next"][0], fix.as_str(), "{plan}");
    let child = json(
        &e.cmd("ok")
            .args(["resume", &run, "--patch", "p.json", "--wait", "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(child["status"], "ok", "{child}");
    assert_eq!(
        child["metrics"]["voice_tempo"], parent["metrics"]["voice_tempo"],
        "{child}"
    );
    let dir = |id: &str| p.join(".scriptvox/runs").join(id);
    let (old, new) = (dir(&run), dir(child["run_id"].as_str().unwrap()));
    // Parts 00, 02 and 04 are the scenes; 01 and 03 are the breaths between them.
    for part in ["seg_00", "seg_04"] {
        assert_eq!(
            std::fs::read(old.join(part).join("trimmed.wav")).unwrap(),
            std::fs::read(new.join(part).join("trimmed.wav")).unwrap(),
            "{part}: the same samples"
        );
        // The stub writes rate.txt on each call: none here, the part came from the cache.
        assert!(
            !new.join(part).join("rate.txt").exists(),
            "{part} was voiced again"
        );
    }
    assert!(
        new.join("seg_02/rate.txt").exists(),
        "scene 2 was not voiced"
    );
    let starts = |d: &Path| -> Vec<f64> {
        serde_json::from_str(&std::fs::read_to_string(d.join("scenes.json")).unwrap()).unwrap()
    };
    assert_eq!(
        starts(&old)[..2],
        starts(&new)[..2],
        "scenes 1 and 2 start where they did"
    );
    // The child's captions are beside the child's video, and the result says where.
    for ext in ["srt", "vtt"] {
        let at = child["artifacts"][format!("sidecar_{ext}")]
            .as_str()
            .unwrap_or_default();
        assert!(
            at.ends_with(&format!("a.1.{ext}")) && Path::new(at).is_file(),
            "{child}"
        );
    }
}

/// 2 Dec 2026 eval: a `timeline --text` edit with more words kept the parent's pace and ignored `duration`, so a 20 s
/// video came out 22 s. New words of another word count are fitted to the request's `duration` again (all scenes
/// voiced again), as `resume --duration`; `--keep-pace` keeps the old way.
#[test]
fn a_timeline_text_edit_with_more_words_fits_the_duration_again() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let p = e.dir.path();
    let brief = serde_json::json!({"aspect": "9:16", "duration": 9, "scenes": [
        {"script": "One short scene to start with here."},
        {"script": "A second scene that the agent fixes now."},
        {"script": "And a third one to end the short video."}]});
    std::fs::write(p.join("b.json"), brief.to_string()).unwrap();
    let parent = json(
        &e.cmd("ok")
            .args(["make", "--brief", "b.json", "--out", "a.mp4", "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(parent["status"], "ok", "{parent}");
    let run = parent["run_id"].as_str().unwrap().to_string();
    // Agent-first eval 3 Dec night: `next` offers edits that fit this run (3 scenes, no clip to trim).
    let shown = json(
        &e.cmd("ok")
            .args(["timeline", &run, "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(
        shown["next"],
        serde_json::json!([
            format!("scriptvox timeline {run} --order 3,1,2 --json"),
            format!("scriptvox timeline {run} --text 1=\"New words\" --json")
        ]),
        "{shown}"
    );
    let edit = |extra: &[&str]| {
        let mut c = e.cmd("ok");
        c.args([
            "timeline",
            &run,
            "--text",
            "2=Many more new words for the scene in the middle of this video.",
            "--wait",
            "--json",
        ])
        .args(extra);
        json(&c.output().unwrap())
    };
    let req = |child: &Value| -> Value {
        let id = child["run_id"].as_str().unwrap();
        serde_json::from_str(
            &std::fs::read_to_string(p.join(".scriptvox/runs").join(id).join("request.json"))
                .unwrap(),
        )
        .unwrap()
    };
    let seg = |child: &Value, part: &str| {
        p.join(".scriptvox/runs")
            .join(child["run_id"].as_str().unwrap())
            .join(part)
            .join("rate.txt")
            .exists()
    };
    // `--keep-pace --plan`: the length may miss 9 s, a `fit` warn whose fix carries the edited brief, first in `next`.
    let plan = json(
        &e.cmd("ok")
            .args([
                "timeline",
                &run,
                "--text",
                "2=Many more new words for the scene in the middle of this video.",
                "--keep-pace",
                "--plan",
                "--json",
            ])
            .output()
            .unwrap(),
    );
    assert_eq!(plan["command"], "timeline", "{plan}");
    let fix = format!("scriptvox resume {run} --brief ./scriptvox-edit.json --duration 9");
    let fit = plan["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "fit" && f["status"] == "warn")
        .unwrap_or_else(|| panic!("no fit warn: {plan}"));
    assert!(fit["fix"].as_str().unwrap().contains(&fix), "{plan}");
    assert_eq!(plan["next"][0], fix.as_str(), "{plan}");
    let saved = p.join("scriptvox-edit.json");
    let brief: Value = serde_json::from_slice(&std::fs::read(&saved).unwrap()).unwrap();
    assert_eq!(
        brief["scenes"][1]["script"],
        "Many more new words for the scene in the middle of this video."
    );
    std::fs::write(&saved, "keep my changes").unwrap();
    // Default: the child's request asks for 9 s again, with no kept pace, and the video is 9 s.
    let fit = edit(&[]);
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), "keep my changes");
    assert_eq!(fit["status"], "ok", "{fit}");
    assert_eq!(req(&fit)["duration"], 9.0, "{fit}");
    assert!(req(&fit)["pace"].is_null(), "{fit}");
    assert!(
        (fit["metrics"]["duration_s"].as_f64().unwrap() - 9.0).abs() < 0.2,
        "{fit}"
    );
    // --keep-pace: the parent's pace, so the length follows the words (9.6 s here), with the `fit` warn.
    let kept = edit(&["--keep-pace"]);
    assert_eq!(kept["status"], "ok", "{kept}");
    assert!(!req(&kept)["pace"].is_null(), "{kept}");
    assert!(
        kept["metrics"]["duration_s"].as_f64().unwrap() > 9.3,
        "{kept}"
    );
    assert!(!seg(&kept, "seg_00"), "{kept}");
}

/// 2 Dec 2026 eval: `make` runs in the foreground unless `--detach`; `resume` and `timeline` in the background unless
/// `--wait`. Every start in the background says so the same way: `status: "running"` and `next` that starts with
/// `scriptvox wait <run>`.
#[test]
fn every_background_start_says_running_and_wait_first() {
    let Some(ff) = ready() else { return };
    let e = Env::new(&ff);
    let p = e.dir.path();
    let brief = serde_json::json!({"aspect": "9:16", "scenes": [
        {"script": "One short scene to start with here."},
        {"script": "And a second one to end the short video."}]});
    std::fs::write(p.join("b.json"), brief.to_string()).unwrap();
    let started = |args: &[&str]| -> String {
        let v = json(&e.cmd("ok").args(args).output().unwrap());
        assert_eq!(v["status"], "running", "{args:?}: {v}");
        let id = v["run_id"].as_str().unwrap().to_string();
        assert!(
            v["next"][0]
                .as_str()
                .unwrap_or_default()
                .starts_with(&format!("scriptvox wait {id}")),
            "{args:?}: {v}"
        );
        let done = json(
            &e.cmd("ok")
                .args(["wait", &id, "--timeout", "120", "--json"])
                .output()
                .unwrap(),
        );
        assert_eq!(done["status"], "ok", "{done}");
        id
    };
    let run = started(&["make", "--brief", "b.json", "--detach", "--json"]);
    started(&["resume", &run, "--brief", "b.json", "--json"]);
    started(&["timeline", &run, "--order", "2,1", "--json"]);
}
