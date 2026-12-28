//! G223. All media are generated in a disposable folder.
mod common;
use serde_json::{json, Value};
use std::{fs, path::Path};

fn analyze(dir: &Path, code: i32) -> Value {
    let result = common::bin()
        .current_dir(dir)
        .args(["analyze", ".", "--json"])
        .assert()
        .code(code);
    if code == 0 {
        assert!(String::from_utf8_lossy(&result.get_output().stderr).contains("analyze clip 1/"));
    }
    serde_json::from_slice(&result.get_output().stdout).unwrap()
}

#[test]
fn analyze_folder_inventory_and_mcp() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let raw = tmp.path().join("raw");
    let project = tmp.path().join("project");
    fs::create_dir(&raw).unwrap();
    fs::create_dir(&project).unwrap();
    common::ffmpeg(
        &ff,
        &raw,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=black:s=160x90:r=8:d=1",
            "-f",
            "lavfi",
            "-i",
            "smptebars=s=160x90:r=8:d=2",
            "-filter_complex",
            "[0][1]concat=n=2:v=1:a=0",
            "-metadata",
            "creation_time=2020-01-01T00:00:00Z",
            "z.mp4",
        ],
    );
    common::ffmpeg(
        &ff,
        &raw,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x90:r=8:d=1",
            "-f",
            "lavfi",
            "-i",
            "sine=d=1",
            "-metadata",
            "creation_time=2021-01-01T00:00:00Z",
            "a.mp4",
        ],
    );
    common::ffmpeg(
        &ff,
        &raw,
        &[
            "-display_rotation",
            "90",
            "-i",
            "a.mp4",
            "-c",
            "copy",
            "-map_metadata",
            "-1",
            "fallback.MOV",
        ],
    );
    fs::write(
        raw.join("broken.mp4"),
        "ffconcat version 1.0\nfile '../outside.mp4'",
    )
    .unwrap();
    fs::copy(raw.join("a.mp4"), tmp.path().join("outside.mp4")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("../outside.mp4", raw.join("link.mp4")).unwrap();
    let count = fs::read_dir(&raw).unwrap().count();
    let v = analyze(&raw, 0);
    let clips = &v["clips"];
    assert_eq!(clips.as_array().unwrap().len(), count, "{v}");
    assert_eq!(clips[0]["path"], "z.mp4", "{v}");
    assert_eq!(clips[0]["shots"].as_array().unwrap().len(), 2, "{v}");
    assert_eq!(clips[0]["fps"], 8.0);
    assert_eq!(clips[0]["speech"], "no");
    for (reason, start, end) in [("dark", 0.0, 1.0), ("frozen", 1.0, 3.0)] {
        assert!(
            clips[0]["unusable"]
                .as_array()
                .unwrap()
                .iter()
                .any(|span| span["reason"] == reason
                    && span["from"] == start
                    && span["to"] == end
                    && span["value"].is_number()),
            "{v}"
        );
    }
    assert_eq!(clips[1]["path"], "a.mp4");
    assert_eq!(clips[1]["has_audio"], true);
    assert_eq!(clips[1]["speech"], "not_checked");
    assert_eq!(clips[2]["time_source"], "file_modified");
    assert_eq!(clips[2]["rotation"], 90);
    assert_eq!(v["findings"].as_array().unwrap().len(), count - 3);
    assert_eq!(clips[3]["path"], "broken.mp4");
    #[cfg(unix)]
    assert!(clips[4]["finding"].as_str().unwrap().contains("link"));

    let call = |folder: &Path| {
        let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"scriptvox_analyze","arguments":{"input":folder}}});
        let out = common::bin()
            .current_dir(&project)
            .args(["mcp", "--read-root"])
            .arg(&raw)
            .arg("--write-root")
            .arg(&project)
            .write_stdin(format!("{request}\n"))
            .assert()
            .success();
        let reply: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
        reply["result"].clone()
    };
    let reply = call(&raw);
    let mcp: Value = serde_json::from_str(reply["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(mcp["clips"], *clips, "{reply}");
    assert_eq!(call(tmp.path())["isError"], true);
    assert_eq!(fs::read_dir(&raw).unwrap().count(), count);
}

#[test]
fn analyze_folder_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    if let Some(ff) = common::ffmpeg_only() {
        common::ffmpeg(
            &ff,
            dir,
            &[
                "-f",
                "lavfi",
                "-i",
                "color=black:s=32x32:r=1/7201",
                "-frames:v",
                "1",
                "long.mp4",
            ],
        );
        assert!(analyze(dir, 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("7200"));
    }
    for i in 0..201 {
        fs::write(dir.join(format!("{i}.mp4")), []).unwrap();
    }
    assert!(analyze(dir, 2)["error"]["message"]
        .as_str()
        .unwrap()
        .contains("200"));
}

#[test]
fn analyze_folder_detail_and_motion() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    for (name, src) in [
        ("steady.mp4", "testsrc2=s=1280x720:r=25:d=3"),
        ("blurred.mp4", "color=gray:s=160x90:r=8:d=2"),
        (
            "shaky.mp4",
            "testsrc2=s=360x180:r=4:d=2,crop=320:180:x='20*mod(n,2)':y=0",
        ),
    ] {
        common::ffmpeg(&ff, tmp.path(), &["-f", "lavfi", "-i", src, name]);
    }
    let v = analyze(tmp.path(), 0);
    for clip in v["clips"].as_array().unwrap() {
        let reason = clip["path"].as_str().unwrap().trim_end_matches(".mp4");
        if reason == "steady" {
            assert!(
                clip["unusable"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|s| s["reason"] != "shaky"),
                "{v}"
            );
            continue;
        }
        assert!(
            clip["unusable"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["reason"] == reason),
            "{v}"
        );
    }
}

#[test]
fn analyze_folder_keeps_a_clip_with_one_bad_frame() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    common::ffmpeg(
        &ff,
        dir.path(),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x90:r=8:d=2",
            "-c:v",
            "mjpeg",
            "clip.avi",
        ],
    );
    let path = dir.path().join("clip.avi");
    let mut bytes = fs::read(&path).unwrap();
    let start = bytes
        .windows(3)
        .enumerate()
        .filter(|(_, w)| *w == [255, 216, 255])
        .nth(4)
        .unwrap()
        .0;
    let end = bytes[start..]
        .windows(2)
        .position(|w| w == [255, 217])
        .unwrap();
    bytes[start..start + end + 2].fill(0);
    fs::write(path, bytes).unwrap();
    let v = analyze(dir.path(), 0);
    assert!(v["clips"][0]["shots"].is_array(), "{v}");
}

#[cfg(unix)]
#[test]
fn analyze_folder_stops_a_stalled_decoder() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    common::ffmpeg(
        &ff,
        dir.path(),
        &["-f", "lavfi", "-i", "testsrc2=s=160x90:r=8:d=1", "clip.mp4"],
    );
    let (wrapper, _) = common::record(&ff, dir.path());
    fs::write(&wrapper, "#!/bin/sh\nexec sleep 5\n").unwrap();
    let result = common::bin()
        .current_dir(dir.path())
        .env("SCRIPTVOX_FFMPEG", wrapper)
        .env("SCRIPTVOX_WATCHDOG_S", "0.2")
        .args(["analyze", ".", "--json"])
        .assert()
        .success();
    let v: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert!(
        v["clips"][0]["finding"]
            .as_str()
            .unwrap()
            .contains("no progress"),
        "{v}"
    );
}
