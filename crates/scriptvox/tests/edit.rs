//! `scriptvox edit`: cut pauses and crop, on a generated test video.
mod common;
use serde_json::Value;

#[test]
fn cut_silence_removes_the_pause_and_reframe_makes_it_tall() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    // 6 s of picture; sound: 2 s tone, 2 s silence, 2 s tone.
    let st = std::process::Command::new(&ff)
        .current_dir(d.path())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=30:d=6",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=2",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=44100:cl=mono:d=2",
        ])
        .args(["-f", "lavfi", "-i", "sine=f=440:d=2"])
        .args([
            "-filter_complex",
            "[1:a][2:a][3:a]concat=n=3:v=0:a=1[a]",
            "-map",
            "0:v",
            "-map",
            "[a]",
        ])
        .args([
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            "-y",
            "in.mp4",
        ])
        .status()
        .unwrap();
    assert!(st.success());
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "edit",
            "in.mp4",
            "--cut-silence",
            "--reframe",
            "9:16",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let after = v["metrics"]["seconds_after"].as_f64().unwrap();
    assert!((4.0..4.6).contains(&after), "{v}");
    assert_eq!(v["metrics"]["cuts"], 1);
    assert_eq!(v["metrics"]["size"], "1080x1920");
    let out = std::path::Path::new(v["artifacts"]["video"].as_str().unwrap());
    let probe = std::process::Command::new(std::path::Path::new(&ff).with_file_name("ffprobe"))
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(out)
        .output()
        .unwrap();
    let real: f64 = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .parse()
        .unwrap();
    assert!(
        (real - after).abs() < 0.25,
        "file {real} s, reported {after} s"
    );

    // A clip out of the middle; captions need a speech to text key and say so.
    let run = |args: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_DATA", d.path().join("no-data")) // A machine with `setup speech-local` must not answer here.
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
            .env_remove("SCRIPTVOX_SELFHOST_KEY")
            .args(["edit", "in.mp4"])
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    // A name and title at the start, with no speech to text (eval 7 Dec).
    let (code, v) = run(&[
        "--lower-third",
        "Mona Saeed|Head of Water Planning",
        "--out",
        "lt.mp4",
    ]);
    assert_eq!(code, Some(0), "{v}");
    // The whole picture on a plain colour (eval 7 Dec): square, nothing cut; a colour that is not one is refused.
    let (code, v) = run(&["--reframe", "1:1", "--fit", "#ffffff", "--out", "sq.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["size"], "1080x1080", "{v}");
    let (code, v) = run(&["--reframe", "1:1", "--fit", "#zzz"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"].as_str().unwrap().contains("#ffffff"),
        "{v}"
    );
    let (code, v) = run(&["--from", "1", "--to", "4", "--out", "clip.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["seconds_before"], 3.0, "{v}");
    let (code, v) = run(&["--from", "1", "--to", "1.2"]);
    assert_eq!(code, Some(2), "{v}");
    // A logo alone is an edit; a missing logo or a dark accent is refused.
    let png = d.path().join("logo.png");
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=300x100",
            "-frames:v",
            "1",
            "-y",
        ])
        .arg(&png)
        .status()
        .unwrap();
    assert!(st.success());
    let (code, v) = run(&["--logo", "logo.png", "--out", "logo.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["size"], "640x360", "{v}");
    let (code, _) = run(&["--logo", "none.png"]);
    assert_eq!(code, Some(2));
    // The top left corner at a tenth of the width (eval 8 Dec, sentence 34): the red logo is at x 25 to 89, y 18 on.
    let red_at = |file: &str, x: u32, y: u32| {
        let o = std::process::Command::new(&ff)
            .current_dir(d.path())
            .args(["-v", "error", "-ss", "1", "-i", file, "-vf"])
            .arg(format!("crop=2:2:{x}:{y}"))
            .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            .output()
            .unwrap();
        let p = o.stdout;
        p.len() == 12 && p[0] > 180 && p[1] < 90 && p[2] < 90
    };
    // The agent's own centre (eval 8 Dec, sentence 36), with no vision service: a bad centre is refused.
    let (code, v) = run(&["--reframe", "9:16@1.5"]);
    assert_eq!(code, Some(2), "{v}");
    let mk = |at: &str, out: &str| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_DATA", d.path().join("no-data"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
            .args(["edit", "logo.mp4", "--reframe", at, "--out", out, "--json"])
            .output()
            .unwrap();
        assert_eq!(
            o.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&o.stdout)
        );
    };
    mk("9:16@1", "right.mp4");
    mk("9:16@0=0,1=0", "leftside.mp4");
    let (code, v) = run(&["--reframe", "9:16@0.3", "--track"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("--track"),
        "{v}"
    );
    // A progress bar alone is an edit (eval 8 Dec, sentence 37): red (the accent) along the bottom, 4 px high; at
    // x 400 of 640 it is there late in the result and not early.
    let (code, v) = run(&["--progress", "--accent", "#FF0000", "--out", "bar.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    let red_at_t = |file: &str, t: &str| {
        let o = std::process::Command::new(&ff)
            .current_dir(d.path())
            .args([
                "-v",
                "error",
                "-ss",
                t,
                "-i",
                file,
                "-vf",
                "crop=2:2:400:356",
            ])
            .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            .output()
            .unwrap();
        let p = o.stdout;
        p.len() == 12 && p[0] > 180 && p[1] < 90 && p[2] < 90
    };
    // The source may be red there itself: late the bar is red where the source is not; early the two are alike.
    let late = format!(
        "{:.2}",
        v["metrics"]["seconds_after"].as_f64().unwrap() * 0.9
    );
    assert!(
        red_at_t("bar.mp4", &late) && !red_at_t("in.mp4", &late),
        "{v}"
    );
    assert_eq!(red_at_t("bar.mp4", "0.5"), red_at_t("in.mp4", "0.5"));
    // The sound alone to -14 LUFS (eval 8 Dec, sentence 42): an edit of its own.
    let (code, v) = run(&["--loudness", "--out", "loud.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(
        (v["metrics"]["loudness_lufs"].as_f64().unwrap() + 14.0).abs() <= 1.0,
        "{v}"
    );
    // A look alone (eval 8 Dec, sentence 44): `warm` moves the frame's mean colour to red from blue; a wrong name is
    // a usage error.
    let (code, v) = run(&["--look", "warm", "--out", "warm.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    let warmth = |file: &str| {
        let o = std::process::Command::new(&ff)
            .current_dir(d.path())
            .args([
                "-v",
                "error",
                "-ss",
                "1",
                "-i",
                file,
                "-vf",
                "scale=1:1:flags=area",
            ])
            .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            .output()
            .unwrap();
        o.stdout[0] as i32 - o.stdout[2] as i32
    };
    assert!(warmth("warm.mp4") > warmth("in.mp4") + 5);
    let (code, v) = run(&["--look", "nope"]);
    assert_eq!(code, Some(2), "{v}");
    // A look on a part (eval 8 Dec, sentence 55): mono from 1 s to the end; early the frame keeps its colour.
    let (code, v) = run(&["--look", "mono@0:01-end", "--out", "mono.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    // A whole-frame mean mixes complementary bars into grey. Even the raw
    // colour fixture has only 8 levels of spread on some FFmpeg builds.
    let spread = |t: &str| {
        let o = std::process::Command::new(&ff)
            .current_dir(d.path())
            .args([
                "-v",
                "error",
                "-ss",
                t,
                "-i",
                "mono.mp4",
                "-frames:v",
                "1",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-",
            ])
            .output()
            .unwrap();
        assert_eq!(
            o.stdout.len(),
            640 * 360 * 3,
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        o.stdout
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| u64::from(p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2])))
            .sum::<u64>()
            / (640 * 360)
    };
    let (early, late) = (spread("0.5"), spread("2.0"));
    assert!(
        early > 80 && late <= 4,
        "mean pixel spread before {early}, after {late}"
    );
    // Fades to and from black (eval 8 Dec, sentence 54): the mean of the first and last frames is near black, the
    // middle is not; a fade longer than half the result is refused.
    let (code, v) = run(&["--fade", "0.5", "--out", "fade.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    let mean_at = |t: f64| {
        let o = std::process::Command::new(&ff)
            .current_dir(d.path())
            .args([
                "-v",
                "error",
                "-ss",
                &format!("{t:.2}"),
                "-i",
                "fade.mp4",
                "-vf",
                "scale=1:1:flags=area",
            ])
            .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            .output()
            .unwrap();
        o.stdout.iter().map(|&x| x as u32).sum::<u32>()
    };
    let len = v["metrics"]["seconds_after"].as_f64().unwrap();
    assert!(mean_at(0.02) < 60 && mean_at(len - 0.05) < 60 && mean_at(len / 2.0) > 150);
    let (code, v) = run(&["--fade", "40"]);
    assert_eq!(code, Some(2), "{v}");
    // A part muted by its times (eval 8 Dec, sentence 56): no speech to text (this run has no speech row).
    let (code, v) = run(&[
        "--bleep",
        "0:01-0:02",
        "--bleep-with",
        "silence",
        "--out",
        "muted.mp4",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(
        v["bleep"]["replaced"].as_array().map(Vec::len),
        Some(1),
        "{v}"
    );
    // A sideways video turned whole (eval 8 Dec, sentence 57): 640x360 becomes 360x640, no zoom.
    let (code, v) = run(&["--tilt", "90", "--out", "turned.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["size"], "360x640", "{v}");
    let (code, v) = run(&["--logo", "logo.png@left,0.1", "--out", "left.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(red_at("left.mp4", 50, 26) && !red_at("logo.mp4", 50, 26));
    assert!(red_at("logo.mp4", 560, 26) && !red_at("left.mp4", 560, 26));
    // 1080x1920 crops of the 640x360 picture scaled by 16/3: the logo (x 513 to 615, y 18 to 50) is at x 403 to
    // 947, y 96 to 267 of a crop centred at 1, and outside a crop held at 0.
    assert!(red_at("right.mp4", 600, 180) && !red_at("leftside.mp4", 600, 180));
    for bad in ["logo.png@bottom", "logo.png@left,0.9"] {
        let (code, v) = run(&["--logo", bad]);
        assert_eq!(code, Some(2), "{v}");
        assert!(
            v["error"]["fix"].as_str().unwrap().contains("@left,0.1"),
            "{v}"
        );
    }
    let (code, _) = run(&["--logo", "logo.png", "--accent", "#000080"]);
    assert_eq!(code, Some(2));
    // Music: the picture alone stays as it is; a missing file or an unknown level is refused.
    let (code, v) = run(&["--music", "calm", "--out", "bed.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(v["findings"][0]["status"] == "pass", "{v}");
    let (code, _) = run(&["--music", "none.wav"]);
    assert_eq!(code, Some(2));
    let (code, _) = run(&["--music", "calm", "--music-level", "huge"]);
    assert_eq!(code, Some(2));
    // A hook alone needs no speech and no key; emphasis without captions names what it needs.
    let (code, v) = run(&["--hook", "The short version", "--out", "hook.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    // Big text at a time (eval 8 Dec, sentence 51): the hook's line runs from 1 s to 2.5 s.
    let (code, v) = run(&[
        "--hook",
        "Sale ends Friday@0:01-0:02.5",
        "--out",
        "hook2.mp4",
    ]);
    assert_eq!(code, Some(0), "{v}");
    let ass = std::fs::read_to_string(d.path().join(".scriptvox/edit/in/captions.ass")).unwrap();
    assert!(
        ass.contains("Dialogue: 1,0:00:01.00,0:00:02.50,Hook,"),
        "{ass}"
    );
    assert!(
        ass.contains("Sale ends Friday") && !ass.contains("@0:01"),
        "{ass}"
    );
    // Backwards (eval 8 Dec, sentence 67): the same length, marked in the answer; with captions it is refused.
    let (code, v) = run(&["--speed", "reverse", "--out", "rev.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["speed"]["reverse"], true, "{v}");
    let (code, v) = run(&["--speed", "reverse", "--captions"]);
    assert_eq!(code, Some(2), "{v}");
    // A voice-over in place of the sound (eval 8 Dec, sentence 68): the file's 1200 Hz tone, then silence.
    let st = std::process::Command::new(&ff)
        .current_dir(d.path())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=f=1200:d=1",
            "vo.wav",
        ])
        .status()
        .unwrap();
    assert!(st.success());
    let (code, v) = run(&[
        "--music",
        "vo.wav",
        "--music-level",
        "replace",
        "--out",
        "vo.mp4",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["music"]["replaced"], true, "{v}");
    assert!(v["findings"].to_string().contains("voice_length"), "{v}");
    // The last seconds (eval 8 Dec, sentence 69): "@-2" runs from 2 s before the end to the end.
    let (code, v) = run(&["--hook", "my-site.com@-2", "--out", "last.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    let len = v["metrics"]["seconds_after"].as_f64().unwrap();
    let ass = std::fs::read_to_string(d.path().join(".scriptvox/edit/in/captions.ass")).unwrap();
    let line = ass
        .lines()
        .find(|l| l.contains(",Hook,,"))
        .expect("a hook line");
    assert!(line.contains("my-site.com"), "{line}");
    let secs = |t: &str| {
        t.split(':')
            .fold(0.0, |acc, n| acc * 60.0 + n.parse::<f64>().unwrap())
    };
    let f: Vec<&str> = line.split(',').collect();
    let (from, to) = (secs(f[1]), secs(f[2]));
    assert!(
        (to - len).abs() < 0.05 && (to - from - 2.0).abs() < 0.05,
        "{line} len {len}"
    );
    // A countdown (eval 8 Dec, sentence 64): three timed hooks, one line each.
    let (code, v) = run(&["--hook", "3@0-1; 2@1-2; 1@2-3", "--out", "count.mp4"]);
    assert_eq!(code, Some(0), "{v}");
    let ass = std::fs::read_to_string(d.path().join(".scriptvox/edit/in/captions.ass")).unwrap();
    let hooks: Vec<&str> = ass.lines().filter(|l| l.contains(",Hook,,")).collect();
    assert_eq!(hooks.len(), 3, "{ass}");
    for (n, at) in [
        ("3", "0:00:00.00,0:00:01.00"),
        ("2", "0:00:01.00,0:00:02.00"),
        ("1", "0:00:02.00,0:00:03.00"),
    ] {
        assert!(
            hooks
                .iter()
                .any(|l| l.contains(at) && l.ends_with(&format!("}}{n}"))),
            "{n} {ass}"
        );
    }
    let (code, v) = run(&["--emphasis", "word"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--captions"),
        "{v}"
    );
    // With a captions file no --captions is needed (eval 8 Dec, sentence 45): a push in on the marked word.
    std::fs::write(
        d.path().join("imp.srt"),
        "1\n00:00:00,200 --> 00:00:02,600\nThis is really important today\n",
    )
    .unwrap();
    let (code, v) = run(&[
        "--captions-file",
        "imp.srt",
        "--emphasis",
        "important",
        "--zoom-on-emphasis",
        "--out",
        "imp.mp4",
    ]);
    assert_eq!(code, Some(0), "{v}");
    let (code, v) = run(&["--captions", "fancy"]);
    assert_eq!(code, Some(2), "{v}");
    let (code, v) = run(&["--captions"]);
    assert_eq!(
        code,
        Some(10),
        "no speech to text key is a needs-input exit: {v}"
    );
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("scriptvox providers"),
        "{v}"
    );
}

/// A test video: 30 fps picture of `video_s`, a tone of `audio_s` at `db`.
fn av_source(ff: &str, out: &std::path::Path, video_s: f64, audio_s: f64, db: i32) {
    let st = std::process::Command::new(ff)
        .args(["-v", "error", "-f", "lavfi", "-i"])
        .arg(format!("testsrc2=s=320x240:r=30:d={video_s}"))
        .args(["-f", "lavfi", "-i"])
        .arg(format!("sine=f=300:d={audio_s}"))
        .args(["-filter:a", &format!("volume={db}dB")])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac"])
        .arg(out)
        .status()
        .unwrap();
    assert!(st.success());
}

#[test]
fn edit_exits_3_and_keeps_the_file_when_sound_and_picture_drift() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    av_source(&ff, &d.path().join("short.mp4"), 4.0, 2.0, -6);
    av_source(&ff, &d.path().join("even.mp4"), 4.0, 4.0, -6);
    let run = |f: &str| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["edit", f, "--keep", "0-3", "--json"])
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    for (name, gap) in [("trim.mp4", 0.053), ("tail.mp4", 0.9)] {
        av_source(&ff, &d.path().join(name), 3.0, 3.0 - gap, -6);
        let (code, v) = run(name);
        assert_eq!(code, Some(0), "{v}");
        assert!(v["findings"].to_string().contains("audio_pad"), "{v}");
    }
    let (code, v) = rv(&ff, d.path(), &["edit", "trim.mp4", "--layout", "stack"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(
        v["layout"]["panels"].to_string().contains("trim.mp4") && !v.to_string().contains("pad-"),
        "{v}"
    );
    let (code, v) = rv(&ff, d.path(), &["edit", "trim.mp4", "--tilt", "5"]);
    assert_eq!(code, Some(0), "{v}");
    let (code, v) = run("short.mp4");
    assert_eq!(code, Some(3), "{v}");
    assert_eq!(v["ok"], false, "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("av_drift"),
        "{v}"
    );
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("short.mp4 ends 2.0 s early"),
        "{v}"
    );
    assert!(
        v["error"]["fix"].as_str().unwrap().contains("--keep"),
        "{v}"
    );
    let kept = v["artifacts"]["video"].as_str().unwrap();
    assert!(std::path::Path::new(kept).is_file(), "the file stays: {v}");
    let (code, v) = run("even.mp4");
    assert_eq!(code, Some(0), "a clean cut passes: {v}");
}

/// G176: a label too wide for the frame is cut off by it. The gate of `make` says so here too, and the file stays.
#[test]
fn a_label_that_leaves_the_frame_exits_3_and_keeps_the_file() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    av_source(&ff, &d.path().join("in.mp4"), 2.0, 2.0, -6);
    let run = |label: &str, out: &str| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["edit", "in.mp4", "--label", label, "--out", out, "--json"])
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    let (code, v) = run(
        "A label with far too many words to stay inside so small a frame",
        "wide.mp4",
    );
    assert_eq!(code, Some(3), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("text_bounds"),
        "{v}"
    );
    assert!(
        !v["error"]["fix"].as_str().unwrap().contains("resume"),
        "{v}"
    );
    assert!(d.path().join("wide.mp4").is_file(), "the file stays: {v}");
    let (code, v) = run("Short", "short.mp4");
    assert_eq!(code, Some(0), "{v}");
    let found = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "text_bounds");
    assert_eq!(found.unwrap()["status"], "pass", "{v}");
}

/// `master()` writes the sound again under a copied picture: every frame stays, and the sound stops at the last one.
/// Fails with `-shortest` in place of the `atrim`, which is the fault of 5 Nov.
#[test]
fn master_keeps_the_last_frames_of_a_copied_picture() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("cut.mp4");
    // Quiet, so it is mastered at all. The sound ends just before the picture, as a cut on frames can leave it: with
    // `-shortest` this exact source lost 3 frames (video 1.90 s, sound 2.00 s).
    av_source(&ff, &d.path().join("src.mp4"), 2.0, 1.98, -30);
    let st = std::process::Command::new(&ff)
        .args(["-v", "error", "-i"])
        .arg(d.path().join("src.mp4"))
        .args(["-c", "copy"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(st.success());
    let f = scriptvox::engine_ffmpeg::Ffmpeg::locate(false, false).unwrap();
    let before = f.video_duration(&out).unwrap();
    scriptvox::edit::master(&f, &out).expect("the file is mastered");
    let after = f.video_duration(&out).unwrap();
    assert!(
        (before - after).abs() < 0.001,
        "frames lost: {before} to {after}"
    );
    let found = scriptvox::gates::check(&f, &out).unwrap();
    let drift = found.iter().find(|g| g.gate == "av_drift").unwrap();
    assert_eq!(drift.status, "pass", "{}", drift.detail);
}

#[test]
fn edit_with_nothing_to_do_is_a_usage_error() {
    let o = common::bin()
        .args(["edit", "x.mp4", "--json"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn track_without_reframe_is_a_usage_error() {
    let o = common::bin()
        .args(["edit", "x.mp4", "--cut-silence", "--track", "--json"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stdout).contains("--track needs --reframe"));
}

#[test]
fn a_base_video_plays_under_a_new_voice() {
    let Some(ff) = common::ready() else { return };
    let e = common::Env::new(&ff);
    let p = e.dir.path();
    let st = std::process::Command::new(&ff)
        .current_dir(p)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=30:d=8",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=f=500:d=8",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            "-y",
            "src.mp4",
        ])
        .status()
        .unwrap();
    assert!(st.success());
    std::fs::write(
        p.join("b.json"),
        r#"{"script": "A new voice speaks over the old picture.", "base_video": "src.mp4"}"#,
    )
    .unwrap();
    let o = e
        .cmd("ok")
        .args(["make", "--brief", "b.json", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    assert_eq!(v["metrics"]["shots"], 1);
    std::fs::write(
        p.join("c.json"),
        r#"{"script": "x y", "base_video": "src.mp4", "stock": ["sea"]}"#,
    )
    .unwrap();
    let o = e
        .cmd("ok")
        .args(["make", "--brief", "c.json", "--json"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "base_video with stock is refused");
    // The base video's own sound under the voice: keep works offline; a bed with it, or an unknown mode, is refused.
    for (brief, code) in [
        (
            r#"{"script": "The old tone stays under the voice.", "base_video": "src.mp4", "base_sound": "keep"}"#,
            0,
        ),
        (
            r#"{"script": "x y", "base_video": "src.mp4", "base_sound": "keep", "music": "calm"}"#,
            2,
        ),
        (
            r#"{"script": "x y", "base_video": "src.mp4", "base_sound": "loud"}"#,
            2,
        ),
        (r#"{"script": "x y", "base_sound": "keep"}"#, 2),
    ] {
        std::fs::write(p.join("d.json"), brief).unwrap();
        let o = e
            .cmd("ok")
            .args(["make", "--brief", "d.json", "--json"])
            .output()
            .unwrap();
        assert_eq!(
            o.status.code(),
            Some(code),
            "{brief}: {}",
            String::from_utf8_lossy(&o.stdout)
        );
    }
    // Sending the base video's sound to a model is refused offline, before any voice is made.
    std::fs::write(
        p.join("d.json"),
        r#"{"script": "x y", "base_video": "src.mp4", "base_sound": "background"}"#,
    )
    .unwrap();
    let o = e
        .cmd("ok")
        .args(["make", "--brief", "d.json", "--local-only", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(2),
        "background is refused with --local-only"
    );
}

#[test]
fn reframe_refuses_a_scriptvox_video_made_in_another_frame() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let recipe = r#"{"scriptvox":"0.0.1","request":{"aspect":"16:9"}}"#;
    let st = std::process::Command::new(&ff)
        .current_dir(d.path())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=30:d=1",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=1",
            "-pix_fmt",
            "yuv420p",
            "-shortest",
        ])
        .args(["-metadata", &format!("comment={recipe}"), "-y", "made.mp4"])
        .status()
        .unwrap();
    assert!(st.success());
    let run = |extra: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["edit", "made.mp4", "--reframe", "9:16", "--json"])
            .args(extra)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        (o.status.code(), v)
    };
    let (code, v) = run(&[]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("\"aspect\": \"9:16\""),
        "{v}"
    );
    let (code, v) = run(&["--crop-text"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["size"], "1080x1920");
    // `captions: none` with nothing else on the frame has no text to cut (eval 7 Dec); a hook still has.
    for (recipe, code) in [
        (
            r#"{"scriptvox":"0.0.1","request":{"aspect":"16:9","captions":"none"}}"#,
            Some(0),
        ),
        (
            r#"{"scriptvox":"0.0.1","request":{"aspect":"16:9","captions":"none","hook":"Hi"}}"#,
            Some(2),
        ),
    ] {
        let st = std::process::Command::new(&ff)
            .current_dir(d.path())
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=640x360:rate=30:d=1",
            ])
            .args([
                "-f",
                "lavfi",
                "-i",
                "sine=f=440:d=1",
                "-pix_fmt",
                "yuv420p",
                "-shortest",
            ])
            .args(["-metadata", &format!("comment={recipe}"), "-y", "made.mp4"])
            .status()
            .unwrap();
        assert!(st.success());
        let (c, v) = run(&[]);
        assert_eq!(c, code, "{recipe}: {v}");
    }
}

#[test]
fn a_variable_rate_clip_keeps_its_length_after_a_cut() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    // 8 s: 10 fps, then 60 fps, then 20 fps (nominal rate 60), with a pause in the sound. A cut used to squeeze the
    // picture to frames/60 s and `-shortest` the sound with it: 8 s became 2.3 s.
    let st = std::process::Command::new(&ff)
        .current_dir(d.path())
        .args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=180x320:r=60:d=8"])
        .args(["-f", "lavfi", "-i", "sine=f=300:d=8"])
        .args([
            "-filter_complex",
            "[0:v]select='if(lt(t,3),not(mod(n,6)),if(lt(t,5),1,not(mod(n,3))))'[v];[1:a]volume='if(between(t,3,4.5),0,1)':eval=frame[a]",
            "-map", "[v]", "-map", "[a]", "-fps_mode", "vfr", "-pix_fmt", "yuv420p", "-c:a", "aac", "-y", "in.mp4",
        ])
        .status()
        .unwrap();
    assert!(st.success());
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args(["edit", "in.mp4", "--cut-silence", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let after = v["metrics"]["seconds_after"].as_f64().unwrap();
    assert!((6.0..7.5).contains(&after), "{v}");
    // No warning: the file really runs that long.
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["gate"] != "length"),
        "{v}"
    );
    let a = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args(["analyze", "in.mp4", "--json"])
        .output()
        .unwrap();
    let a: Value = serde_json::from_slice(&a.stdout).unwrap();
    assert_eq!(a["metrics"]["variable_rate"], true, "{a}");
    assert!(a["metrics"]["fps"].as_f64().unwrap() < 40.0, "{a}");
}

#[test]
fn like_refuses_to_write_over_a_file() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("in.mp4"), b"x").unwrap();
    std::fs::write(d.path().join("b.json"), b"{}").unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .args(["analyze", "in.mp4", "--like", "b.json", "--json"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(std::fs::read(d.path().join("b.json")).unwrap(), b"{}");
}

#[test]
fn a_scene_voice_must_share_the_engine_and_the_language() {
    let d = tempfile::tempdir().unwrap();
    let plan = |brief: &str| {
        std::fs::write(d.path().join("b.json"), brief).unwrap();
        let o = common::bin()
            .current_dir(d.path())
            .args(["plan", "--brief", "b.json", "--json"])
            .output()
            .unwrap();
        serde_json::from_slice::<Value>(&o.stdout).unwrap()
    };
    let two = |v: &str| {
        format!(
            r#"{{"tts":"edge","scenes":[{{"script":"One two three."}},{{"script":"Four five six.","voice":"{v}"}}]}}"#
        )
    };
    assert_eq!(plan(&two("en-US-AvaNeural"))["ok"], true);
    assert!(plan(&two("nobody"))["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown voice"));
    assert!(plan(&two("af_heart"))["error"]["message"]
        .as_str()
        .unwrap()
        .contains("one engine"));
    assert!(plan(&two("ar-AE-HamdanNeural"))["error"]["message"]
        .as_str()
        .unwrap()
        .contains("does not speak"));
}

#[test]
fn join_keeps_length_and_sound_over_mixed_clips() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let make = |name: &str, size: &str, sound: bool| {
        let mut c = std::process::Command::new(&ff);
        c.current_dir(d.path()).args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc2=s={size}:r=25:d=2"),
        ]);
        if sound {
            c.args(["-f", "lavfi", "-i", "sine=f=300:d=2", "-c:a", "aac"]);
        }
        assert!(c
            .args(["-pix_fmt", "yuv420p", "-y", name])
            .status()
            .unwrap()
            .success());
    };
    make("a.mp4", "180x320", true);
    make("b.mp4", "320x180", false);
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "join",
            "a.mp4",
            "b.mp4",
            "--transition",
            "wipe",
            "--out",
            "j.mp4",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    assert_eq!(v["metrics"]["size"], "180x320", "{v}");
    let secs = v["metrics"]["seconds_after"].as_f64().unwrap();
    assert!((3.5..3.8).contains(&secs), "{v}");
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["status"] == "pass"),
        "{v}"
    );
}

/// A small clip with a tone: `af` shapes the sound (a quiet level, or a hole in its times).
fn tone_clip(ff: &str, dir: &std::path::Path, name: &str, secs: u32, af: &str) {
    assert!(std::process::Command::new(ff)
        .current_dir(dir)
        .args(["-v", "error", "-f", "lavfi", "-i"])
        .arg(format!("testsrc2=s=180x320:r=25:d={secs}"))
        .args(["-f", "lavfi", "-i"])
        .arg(format!("sine=f=300:d={secs}"))
        .args(["-af", af, "-c:a", "aac", "-pix_fmt", "yuv420p", "-y", name])
        .status()
        .unwrap()
        .success());
}

/// The seconds of sound a file really holds: its decoded samples, not the length its header states.
fn sound_secs(ff: &str, file: &std::path::Path) -> f64 {
    let o = std::process::Command::new(ff)
        .args(["-v", "error", "-i"])
        .arg(file)
        .args(["-vn", "-ac", "1", "-ar", "48000", "-f", "s16le", "-"])
        .output()
        .unwrap();
    o.stdout.len() as f64 / 96000.0
}

#[test]
fn join_fills_a_hole_in_the_sound_of_a_clip() {
    // 12 Nov 2026: a clip from `edit` had a hole in its sound times; `join` gave video 24.000 s, sound 23.837 s, exit 3.
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    tone_clip(
        &ff,
        d.path(),
        "hole.mp4",
        4,
        "aselect='not(between(t,1,1.3))'",
    );
    tone_clip(&ff, d.path(), "b.mp4", 3, "anull");
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "join",
            "hole.mp4",
            "b.mp4",
            "--transition",
            "cut",
            "--out",
            "j.mp4",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let secs = v["metrics"]["seconds_after"].as_f64().unwrap();
    assert!(
        (sound_secs(&ff, &d.path().join("j.mp4")) - secs).abs() < 0.05,
        "{v}"
    );
}

#[test]
fn a_cut_of_a_quiet_clip_keeps_all_of_its_sound() {
    // 12 Nov 2026: the loudness step left a hole in the sound at 4 s: the header said 6.88 s, the samples were 6.85 s.
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    tone_clip(&ff, d.path(), "q.mp4", 10, "volume=0.05");
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "edit",
            "q.mp4",
            "--keep",
            "0.5-4.4,6-9",
            "--out",
            "k.mp4",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let got = sound_secs(&ff, &d.path().join("k.mp4"));
    assert!((6.875..6.905).contains(&got), "sound {got} s: {v}");
    // 5 cuts, each placed where a whole decoded frame (21 ms) falls out of the part: on whole frames the
    // sound came out about 0.12 s short of the picture; on frames of 64 samples each cut is exact to 1.3 ms. The
    // limit is 30 ms because the pinned FFmpeg decodes the last AAC frame whole (up to 21 ms more than the header).
    tone_clip(
        &ff,
        d.path(),
        "q48.mp4",
        10,
        "volume=0.05,aformat=sample_rates=48000:channel_layouts=mono",
    );
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "edit",
            "q48.mp4",
            "--keep",
            "0.44-1.32,1.88-2.92,3.32-4.36,4.92-5.8,6.36-7.24,7.8-8.68",
            "--out",
            "k6.mp4",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let secs = v["metrics"]["seconds_after"].as_f64().unwrap();
    let got = sound_secs(&ff, &d.path().join("k6.mp4"));
    assert!(
        (got - secs).abs() < 0.03,
        "sound {got} s, picture {secs} s: {v}"
    );
    // The lengths the file states: whole frames gave "32.0 ms" on this 48 kHz mono clip, under the gate's limit of one frame but not exact.
    let drift = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "av_drift")
        .and_then(|f| {
            f["detail"]
                .as_str()?
                .strip_suffix(" ms")?
                .parse::<f64>()
                .ok()
        })
        .unwrap_or_else(|| panic!("no av_drift in ms: {v}"));
    assert!(drift <= 5.0, "{v}");
}

#[test]
fn detach_refuses_a_bad_brief_at_once() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("b.json"),
        r#"{"scenes":[{"script":"One two.","transition":"wipe"},{"script":"Three."}]}"#,
    )
    .unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .args(["make", "--brief", "b.json", "--detach", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("first scene"),
        "{v}"
    );
    assert!(
        !d.path().join(".scriptvox/runs").exists()
            || std::fs::read_dir(d.path().join(".scriptvox/runs"))
                .unwrap()
                .count()
                == 0
    );
}

#[test]
fn a_still_asks_for_an_image_row() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("b.json"),
        r#"{"scenes":[{"script":"One two three.","generate":{"prompt":"a boat","still":true}}]}"#,
    )
    .unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_CONFIG", d.path())
        .env_remove("SCRIPTVOX_SELFHOST_KEY")
        .args(["plan", "--brief", "b.json", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    let text = v.to_string();
    assert!(text.contains("asks for a still"), "{text}");
}

#[test]
fn export_takes_a_file_and_says_its_terms_are_unknown() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let st = std::process::Command::new(&ff)
        .current_dir(d.path())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=180x320:r=25:d=2",
        ])
        .args(["-pix_fmt", "yuv420p", "-y", "j.mp4"])
        .status()
        .unwrap();
    assert!(st.success());
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args(["export", "j.mp4", "--title", "My title", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let text = std::fs::read_to_string(v["artifacts"]["metadata"].as_str().unwrap()).unwrap();
    let meta: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(meta["title"], "My title");
    // No receipt: terms not known, so null and no note (audit M1).
    assert_eq!(meta["commercial_ok"], serde_json::Value::Null);
    assert!(v["terms_note"].is_null(), "{v}");
    // A plain file has no request, so no cover warning about captions (sentence 48).
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["gate"] != "cover"),
        "{v}"
    );
    // Chapters an agent gives (sentence 29): in the MP4 and metadata.json; under YouTube's rules, a warning.
    let ex = |ch: &str| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["export", "j.mp4", "--chapters", ch, "--json"])
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    let (code, v) = ex("0:00 Start; 0:01 Second part");
    assert_eq!(code, Some(0), "{v}");
    let meta: Value = serde_json::from_str(
        &std::fs::read_to_string(v["artifacts"]["metadata"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(meta["chapters"][1]["title"], "Second part", "{meta}");
    assert_eq!(meta["chapters_in_mp4"], true, "{meta}");
    assert!(v["findings"].to_string().contains("\"chapters\""), "{v}");
    let (code, v) = ex("0:00 Start; 0:05 Too late");
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("after the end"),
        "{v}"
    );
    let (code, v) = ex("0:03 Start");
    assert_eq!(code, Some(2), "{v}");
}

#[test]
fn join_takes_the_shown_shape_of_a_turned_clip_and_keeps_earlier_results() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        assert!(std::process::Command::new(&ff)
            .current_dir(d.path())
            .args(["-v", "error"])
            .args(args)
            .status()
            .unwrap()
            .success())
    };
    run(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=s=320x180:r=25:d=2",
        "-pix_fmt",
        "yuv420p",
        "-y",
        "raw.mp4",
    ]);
    run(&[
        "-display_rotation",
        "90",
        "-i",
        "raw.mp4",
        "-c",
        "copy",
        "-y",
        "rot.mp4",
    ]);
    let join = || {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["join", "rot.mp4", "rot.mp4", "--json"])
            .output()
            .unwrap();
        serde_json::from_slice::<Value>(&o.stdout).unwrap()
    };
    let a = join();
    assert_eq!(a["metrics"]["size"], "180x320", "{a}");
    let b = join();
    assert_ne!(a["artifacts"]["video"], b["artifacts"]["video"], "{b}");
}

#[test]
fn clips_takes_the_agents_own_parts_with_no_service() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    assert!(std::process::Command::new(&ff)
        .current_dir(d.path())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:r=25:d=6"
        ])
        .args(["-pix_fmt", "yuv420p", "-y", "talk.mp4"])
        .status()
        .unwrap()
        .success());
    let run = |args: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["clips", "talk.mp4"])
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    // Eval 8 Dec, sentence 32: no vision service is set here, and the agent's parts are taken as they are.
    let (code, v) = run(&["--parts", "0-2 First hook; 0:03-0:05", "--plan"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["clips"], 2, "{v}");
    let rows = v["clips"]
        .as_array()
        .or(v["parts"].as_array())
        .cloned()
        .unwrap_or_default();
    let all = v.to_string();
    assert!(
        all.contains("First hook") && all.contains("\"from\":3.0"),
        "{v} {rows:?}"
    );
    assert_eq!(run(&["--parts", "0-9"]).0, Some(2));
    assert_eq!(run(&["--parts", "0-2", "--by", "vision"]).0, Some(2));
}

#[test]
fn clips_refuses_bad_ranges_before_any_call() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("talk.mp4"), b"x").unwrap();
    let run = |args: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .args(["clips"])
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    assert_eq!(run(&["none.mp4"]).0, Some(2));
    assert_eq!(run(&["talk.mp4", "--min", "60", "--max", "20"]).0, Some(2));
    assert_eq!(run(&["talk.mp4", "--count", "0"]).0, Some(2));
    assert_eq!(run(&["talk.mp4", "--aspect", "3:2"]).0, Some(2));
    // The caption style flags go through the one check (`caption_style.rs`), before the talk is heard.
    let (code, v) = run(&["talk.mp4", "--caption-outline", "40"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("--caption-outline"),
        "{v}"
    );
    let (code, v) = run(&["talk.mp4", "--captions", "reveal", "--caption-box", "1"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("reveal has no box"),
        "{v}"
    );
}

#[test]
fn a_hook_alone_works_in_a_new_folder_and_a_letter_no_font_has_is_refused() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:d=2",
            "-c:v",
            "libx264",
        ])
        .arg(d.path().join("a.mp4"))
        .status()
        .unwrap();
    assert!(st.success());
    let run = |hook: &str| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["edit", "a.mp4", "--hook", hook, "--json"])
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    let (code, v) = run("\u{1F525}\u{1F525}");
    assert_eq!(code, Some(2), "{v}");
    let (code, v) = run("The short version");
    assert_eq!(code, Some(0), "{v}");
}

#[test]
fn dub_lines_start_on_their_own_times() {
    let Some(ff) = common::ready() else { return };
    let e = common::Env::new(&ff);
    let p = e.dir.path();
    let st = std::process::Command::new(&ff)
        .current_dir(p)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=30:d=12",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=f=500:d=12",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            "-y",
            "src.mp4",
        ])
        .status()
        .unwrap();
    assert!(st.success());
    std::fs::write(
        p.join("b.json"),
        r#"{"base_video": "src.mp4", "lines": [
            {"start": 1.0, "end": 5.0, "text": "The first line of the new voice."},
            {"start": 7.0, "end": 11.0, "text": "The second line waits for its own time."}]}"#,
    )
    .unwrap();
    let o = e
        .cmd("ok")
        .args(["make", "--brief", "b.json", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    assert_eq!(v["metrics"]["lines"][1]["start"], 7.0, "{v}");
    assert!(
        (v["metrics"]["duration_s"].as_f64().unwrap() - 12.0).abs() < 0.2,
        "{v}"
    );
    for brief in [
        r#"{"lines": [{"start": 1, "end": 2, "text": "no video"}]}"#,
        r#"{"base_video": "src.mp4", "script": "x", "lines": [{"start": 1, "end": 2, "text": "both"}]}"#,
        r#"{"base_video": "src.mp4", "lines": [{"start": 1, "end": 3, "text": "a"}, {"start": 2, "end": 4, "text": "b"}]}"#,
        r#"{"base_video": "src.mp4", "lines": [{"start": 11, "end": 20, "text": "past the end"}]}"#,
    ] {
        std::fs::write(p.join("d.json"), brief).unwrap();
        let o = e
            .cmd("ok")
            .args(["make", "--brief", "d.json", "--json"])
            .output()
            .unwrap();
        assert_eq!(
            o.status.code(),
            Some(2),
            "{brief}: {}",
            String::from_utf8_lossy(&o.stdout)
        );
    }
}

#[test]
fn dub_of_a_scriptvox_video_warns_about_its_burned_captions() {
    let Some(ff) = common::ready() else { return };
    let e = common::Env::new(&ff);
    let p = e.dir.path();
    std::fs::write(p.join("s.txt"), "One short line for a small video.").unwrap();
    let run = |args: &[&str]| {
        let o = e.cmd("ok").args(args).output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        (o.status.code(), v)
    };
    let (code, v) = run(&["make", "--script", "s.txt", "--out", "made.mp4", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    // The sheet says it first, with no speech to text, and points to the recipe (eval 7 Dec).
    let (code, v) = run(&["dub", "made.mp4", "--plan", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["findings"][0]["gate"], "base_text", "{v}");
    assert_eq!(v["next"][0], "scriptvox explain made.mp4 --json", "{v}");
    // A video from a script: the fix does not send the agent to scenes it does not have.
    let fix = v["findings"][0]["fix"].as_str().unwrap();
    assert!(
        fix.contains("its `script` (or each scene's `script`)"),
        "{fix}"
    );
    std::fs::write(
        p.join("l.json"),
        r#"{"lines": [{"start": 0.2, "end": 2.0, "text": "A new line."}]}"#,
    )
    .unwrap();
    let (code, v) = run(&[
        "dub", "made.mp4", "--lines", "l.json", "--out", "d.mp4", "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["gate"] == "base_text" && f["status"] == "warn"),
        "{v}"
    );
}

/// `dub --voice-sample`: the sample takes the open voice (`--tts selfhost`), and nothing goes out before it is ready.
#[test]
fn dub_with_a_voice_sample_stops_for_consent_first() {
    let Some(ff) = common::ready() else { return };
    let e = common::Env::new(&ff);
    let p = e.dir.path();
    let st = std::process::Command::new(&ff)
        .current_dir(p)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=30:d=4",
            "-f",
            "lavfi",
            "-i",
            "sine=f=500:d=4",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            "-y",
            "src.mp4",
        ])
        .status()
        .unwrap();
    assert!(st.success());
    std::fs::write(
        p.join("l.json"),
        r#"{"lines": [{"start": 0.5, "end": 3.5, "text": "A new line."}]}"#,
    )
    .unwrap();
    std::fs::copy(p.join("voice.mp3"), p.join("me.mp3")).unwrap();
    let o = e
        .cmd("ok")
        .args([
            "dub",
            "src.mp4",
            "--lines",
            "l.json",
            "--lang",
            "en",
            "--voice-sample",
            "me.mp3",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    // This home has no service of its own: the stop names it, so the sample chose the open voice. With a service,
    // the next stop is the consent record (`make` test `a_voice_sample_needs_the_open_voice_and_a_consent_record`).
    assert_eq!(o.status.code(), Some(10), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("your own GPU service"),
        "{v}"
    );
}

#[test]
fn dub_runs_lines_as_one_make_and_keeps_the_source_size() {
    let Some(ff) = common::ready() else { return };
    let e = common::Env::new(&ff);
    let p = e.dir.path();
    let st = std::process::Command::new(&ff)
        .current_dir(p)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=30:d=8",
            "-f",
            "lavfi",
            "-i",
            "sine=f=500:d=8",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            "-y",
            "src.mp4",
        ])
        .status()
        .unwrap();
    assert!(st.success());
    // The sheet form: `room_s` is ignored, and the source has no words here, so only its form is tested.
    std::fs::write(
        p.join("l.json"),
        r#"{"lines": [{"start": 1.0, "end": 6.0, "room_s": 7.0, "text": "A new line on its own time."}]}"#,
    )
    .unwrap();
    let run = |args: &[&str]| {
        let o = e.cmd("ok").args(args).output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        (o.status.code(), v)
    };
    let (code, v) = run(&["dub", "src.mp4", "--json"]);
    assert_eq!(code, Some(2), "neither --plan nor --lines: {v}");
    std::fs::write(p.join("none.json"), "[]").unwrap();
    let (code, v) = run(&["dub", "src.mp4", "--lines", "none.json", "--json"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("no lines"),
        "{v}"
    );
    // A second caption line: one entry per sentence of the lines, checked before any voice.
    std::fs::write(p.join("two.txt"), "Une.\nDeux.\n").unwrap();
    let (code, v) = run(&[
        "dub",
        "src.mp4",
        "--lines",
        "l.json",
        "--captions-second",
        "two.txt",
        "--json",
    ]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v.to_string()
            .contains("has 2 entries, the script has 1 sentences: 1. A new line on its own time."),
        "{v}"
    );
    std::fs::write(p.join("one.txt"), "Une nouvelle ligne.\n").unwrap();
    let (code, v) = run(&[
        "dub",
        "src.mp4",
        "--lines",
        "l.json",
        "--captions-second",
        "one.txt",
        "--plan",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    // The caption style flags become the three brief fields; a bad one stops with the flag in its fix line.
    let (code, v) = run(&[
        "dub",
        "src.mp4",
        "--lines",
        "l.json",
        "--caption-size",
        "huge",
        "--plan",
        "--json",
    ]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("--caption-size"),
        "{v}"
    );
    let (code, v) = run(&[
        "dub",
        "src.mp4",
        "--lines",
        "l.json",
        "--caption-size",
        "120%",
        "--caption-box",
        "0",
        "--caption-outline",
        "4",
        "--plan",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    let styled_id = v["plan_id"].clone();
    let path = p.join(".scriptvox/dub/src-brief.json");
    let old = std::fs::read_to_string(&path).unwrap();
    assert!(!old.contains("120%"));
    let (code, v) = run(&["dub", "src.mp4", "--lines", "l.json", "--plan", "--json"]);
    assert_ne!(styled_id, v["plan_id"]);
    assert_eq!(old, std::fs::read_to_string(path).unwrap());
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["command"], "dub");
    assert!(v["plan_id"].is_string(), "{v}");
    let (code, v) = run(&[
        "dub",
        "src.mp4",
        "--lines",
        "l.json",
        "--base-sound",
        "none",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    let gate = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "source_size")
        .unwrap();
    assert_eq!(gate["status"], "pass", "{v}");
    assert!(gate["detail"].as_str().unwrap().contains("640x360"), "{v}");
    assert_eq!(v["metrics"]["lines"][0]["start"], 1.0, "{v}");
}

/// G069: `--duration` sets the speed from the kept length, and refuses outside 0.5 to 2.
#[test]
fn duration_sets_the_speed_within_its_limits() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    av_source(&ff, &d.path().join("t.mp4"), 4.0, 4.0, -6);
    let run = |args: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["edit", "t.mp4", "--json"])
            .args(args)
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    let (code, v) = run(&["--duration", "3"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(
        (v["metrics"]["seconds_after"].as_f64().unwrap() - 3.0).abs() < 0.05,
        "{v}"
    );
    let (code, v) = run(&["--duration", "10"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("0.40x"),
        "{v}"
    );
    let (code, _) = run(&["--duration", "3", "--speed", "1.2"]);
    assert_eq!(code, Some(2));
}

/// G081: captions with `--speed` are heard on the sped-up sound, so their times are the result's; a VTT sits beside the SRT.
#[test]
fn speed_with_captions_is_allowed_now() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    av_source(&ff, &d.path().join("t.mp4"), 2.0, 2.0, -6);
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "edit",
            "t.mp4",
            "--speed",
            "1.5",
            "--captions",
            "karaoke",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    // No speech row in the test data folder: the refusal is about the row now, not about --speed.
    assert!(
        !v.to_string().contains("does not mix with --captions"),
        "{v}"
    );
}

#[test]
fn captions_second_goes_under_each_sentence_and_a_wrong_count_is_refused() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let st = std::process::Command::new(&ff)
        .args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:d=4"])
        .args([
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=44100:cl=mono:d=4",
            "-shortest",
        ])
        .args(["-c:v", "libx264", "-c:a", "aac"])
        .arg(d.path().join("a.mp4"))
        .status()
        .unwrap();
    assert!(st.success());
    let srt = "1\n00:00:00,200 --> 00:00:01,800\nRain falls.\n\n2\n00:00:02,000 --> 00:00:03,600\nDrains work!\n";
    std::fs::write(d.path().join("a.srt"), srt).unwrap();
    let run = |second: &str| {
        std::fs::write(d.path().join("s.txt"), second).unwrap();
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args([
                "edit",
                "a.mp4",
                "--captions-file",
                "a.srt",
                "--captions-second",
                "s.txt",
            ])
            .args(["--out", "b.mp4", "--json"])
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    let (code, v) = run("يسقط المطر.\n");
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v.to_string()
            .contains("1 lines, the captions have 2 sentences: 1. Rain falls. | 2. Drains work!"),
        "{v}"
    );
    let (code, v) = run("يسقط المطر.\n\nالمصارف تعمل!\n");
    assert_eq!(code, Some(2), "{v}");
    assert!(!d.path().join("b.mp4").exists());
    let (code, v) = run("يسقط المطر.\nالمصارف تعمل!\n");
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["captions"]["second_lines"], 2, "{v}");
    let ass = std::fs::read_to_string(d.path().join(".scriptvox/edit/a/captions.ass"))
        .unwrap_or_default();
    assert!(
        ass.is_empty() || ass.matches(",Cap2,").count() == 2,
        "{ass}"
    );
}

fn clip(ff: &str, dir: &std::path::Path, name: &str) {
    let st = std::process::Command::new(ff)
        .current_dir(dir)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:r=25:d=3",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=3",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
        ])
        .args(["-c:a", "aac", "-shortest", "-y", name])
        .status()
        .unwrap();
    assert!(st.success());
}

fn rv(ff: &str, dir: &std::path::Path, args: &[&str]) -> (Option<i32>, Value) {
    let o = common::bin()
        .current_dir(dir)
        .env("SCRIPTVOX_FFMPEG", ff)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    (o.status.code(), serde_json::from_slice(&o.stdout).unwrap())
}

#[cfg(unix)]
#[test]
fn an_out_that_reaches_the_input_is_refused_and_the_input_stays() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    clip(&ff, d.path(), "a.mp4");
    clip(&ff, d.path(), "b.mp4");
    std::os::unix::fs::symlink("a.mp4", d.path().join("link.mp4")).unwrap();
    let before = std::fs::read(d.path().join("a.mp4")).unwrap();
    for args in [
        vec![
            "edit",
            "a.mp4",
            "--from",
            "1",
            "--to",
            "2",
            "--out",
            "sub/../a.mp4",
        ],
        vec![
            "edit", "a.mp4", "--from", "1", "--to", "2", "--out", "link.mp4",
        ],
        vec![
            "edit", "a.mp4", "--from", "1", "--to", "2", "--out", "a.mp4",
        ],
        vec!["join", "b.mp4", "a.mp4", "--out", "sub/../a.mp4"],
        vec!["join", "b.mp4", "a.mp4", "--out", "link.mp4"],
        vec!["dub", "a.mp4", "--lines", "l.txt", "--out", "a.mp4"],
        vec!["dub", "a.mp4", "--lines", "l.txt", "--out", "link.mp4"],
    ] {
        let (code, v) = rv(&ff, d.path(), &args);
        assert_eq!(code, Some(2), "{args:?}: {v}");
        assert!(v.to_string().contains("--out is"), "{args:?}: {v}");
        assert!(
            std::fs::read(d.path().join("a.mp4")).unwrap() == before,
            "{args:?}"
        );
    }
}

/// Security review, 28 Dec 2026: caption text from a shared project went through a link to a file outside it.
#[cfg(unix)]
#[test]
fn an_edit_does_not_write_through_a_link_in_its_work_folder() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("project");
    std::fs::create_dir_all(p.join(".scriptvox/edit/a")).unwrap();
    clip(&ff, &p, "a.mp4");
    std::fs::write(
        p.join("late.srt"),
        "1\n00:00:00,500 --> 00:00:01,000\nhello\n",
    )
    .unwrap();
    let victim = d.path().join("victim");
    std::fs::write(&victim, "keep").unwrap();
    let args = ["edit", "a.mp4", "--captions-file", "late.srt@sync"];
    let work = p.join(".scriptvox/edit/a/synced.srt");
    std::os::unix::fs::symlink(&victim, &work).unwrap();
    let (code, v) = rv(&ff, &p, &args);
    assert_eq!(code, Some(2), "{v}");
    std::fs::remove_file(&work).unwrap();
    std::fs::create_dir_all(p.join("scriptvox-out")).unwrap();
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
    let outside = d.path().join("absent");
    let out = "scriptvox-out/a-edit.mp4";
    let named = [&args[..], &["--out", out]].concat();
    for ext in ["synced.srt", "mp4", "srt", "vtt"] {
        let link = p.join(out).with_extension(ext);
        for target in [&victim, &outside] {
            std::os::unix::fs::symlink(target, &link).unwrap();
            for (flags, explicit) in [(&named[..], true), (&args[..], false)] {
                let (code, v) = rv(&ff, &p, flags);
                assert_eq!(std::fs::read(&victim).unwrap(), b"keep", "{ext}: {v}");
                assert!(outside.symlink_metadata().is_err(), "{ext}: {v}");
                assert_eq!(std::fs::read_link(&link).unwrap(), *target, "{ext}: {v}");
                if explicit {
                    assert_eq!(code, Some(2), "{ext}: {v}");
                } else {
                    assert!(matches!(code, Some(0 | 2)), "{ext}: {v}");
                    if ext != "mp4" {
                        assert!(p.join(out).symlink_metadata().is_err(), "{ext}: {v}");
                    }
                }
            }
            std::fs::remove_file(link.as_path()).unwrap();
        }
    }
}

#[test]
fn export_of_the_video_in_its_own_folder_keeps_it() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let x = d.path().join("x");
    std::fs::create_dir(&x).unwrap();
    clip(&ff, &x, "video.mp4");
    let before = std::fs::read(x.join("video.mp4")).unwrap();
    let (code, v) = rv(&ff, d.path(), &["export", "x/video.mp4", "--dir", "x"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(std::fs::read(x.join("video.mp4")).unwrap() == before);
    // A converted copy that would land on the input is refused too.
    std::fs::rename(x.join("video.mp4"), x.join("video.webm")).unwrap();
    let (code, v) = rv(
        &ff,
        d.path(),
        &["export", "x/video.webm", "--dir", "x", "--format", "webm"],
    );
    assert_eq!(code, Some(2), "{v}");
    assert!(std::fs::read(x.join("video.webm")).unwrap() == before);
}

#[test]
fn export_refuses_a_file_that_is_not_a_video() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("fake.mp4"), "hello\n").unwrap();
    let (code, v) = rv(&ff, d.path(), &["export", "fake.mp4"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(!d.path().join("scriptvox-out/fake-export").exists(), "{v}");
}

#[test]
fn edit_keeps_the_caption_file_it_read_beside_its_out() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    clip(&ff, d.path(), "v.mp4");
    let srt = "1\n00:00:00,200 --> 00:00:02,800\n<i>Rain</i> falls on the road, and the drains work well today.\n";
    std::fs::write(d.path().join("x.srt"), srt).unwrap();
    let (code, v) = rv(
        &ff,
        d.path(),
        &[
            "edit",
            "v.mp4",
            "--captions-file",
            "x.srt",
            "--out",
            "x.mp4",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(
        std::fs::read_to_string(d.path().join("x.srt")).unwrap(),
        srt
    );
    assert!(
        v["artifacts"]["sidecar_srt"]
            .as_str()
            .unwrap()
            .ends_with("x-2.srt"),
        "{v}"
    );
    assert!(d.path().join("x-2.srt").is_file());
}

#[test]
fn snapshot_at_names_a_value_it_cannot_read() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    clip(&ff, d.path(), "v.mp4");
    for at in ["abc", "1,abc"] {
        let (code, v) = rv(
            &ff,
            d.path(),
            &["snapshot", "v.mp4", "--at", at, "--out", "s.png"],
        );
        assert_eq!(code, Some(2), "{at}: {v}");
        assert!(v.to_string().contains("\\\"abc\\\""), "{at}: {v}");
        assert!(!d.path().join("s.png").exists(), "{at}");
    }
    let (code, v) = rv(
        &ff,
        d.path(),
        &["snapshot", "v.mp4", "--at", "1,2.5", "--out", "s.png"],
    );
    assert_eq!(code, Some(0), "{v}");
}

#[test]
fn a_hard_link_to_the_input_is_the_input() {
    let d = tempfile::tempdir().unwrap();
    let (a, b, c) = (d.path().join("a"), d.path().join("b"), d.path().join("c"));
    std::fs::write(&a, "x").unwrap();
    std::fs::write(&c, "x").unwrap();
    std::fs::hard_link(&a, &b).unwrap();
    assert!(scriptvox::engine_ffmpeg::same_file(&b, &a));
    assert!(!scriptvox::engine_ffmpeg::same_file(&c, &a));
}

fn small_clip(ff: &str, out: &std::path::Path) {
    let st = std::process::Command::new(ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=30:d=3",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=3",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-y",
        ])
        .arg(out)
        .status()
        .unwrap();
    assert!(st.success());
}

#[test]
fn edit_never_writes_over_its_music_file() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    small_clip(&ff, &d.path().join("a.mp4"));
    let m = d.path().join("m.m4a");
    std::fs::write(&m, "my song").unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .args([
            "edit", "a.mp4", "--music", "m.m4a", "--out", "m.m4a", "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(2), "{v}");
    assert_eq!(std::fs::read_to_string(&m).unwrap(), "my song", "{v}");
}

/// The gates cannot read the result: edit, join and make say so, exit 3.
#[test]
#[cfg(unix)]
fn a_failed_gate_read_is_not_a_clean_pass() {
    use std::os::unix::fs::PermissionsExt;
    let Some(ff) = common::ready() else { return };
    let e = common::Env::new(&ff);
    let p = e.dir.path();
    small_clip(&ff, &p.join("a.mp4"));
    small_clip(&ff, &p.join("b.mp4"));
    let bin = p.join("fakebin");
    std::fs::create_dir(&bin).unwrap();
    let wrap = bin.join("ffmpeg");
    std::fs::write(
        &wrap,
        format!("#!/bin/sh\ncase \"$*\" in *blackdetect*) echo boom >&2; exit 1;; esac\nexec \"{ff}\" \"$@\"\n"),
    )
    .unwrap();
    std::fs::set_permissions(&wrap, std::fs::Permissions::from_mode(0o755)).unwrap();
    let probe = std::path::Path::new(&ff).with_file_name("ffprobe");
    std::os::unix::fs::symlink(probe, bin.join("ffprobe")).unwrap();
    std::fs::write(p.join("s.txt"), "A short line for the gate.").unwrap();
    let cases: [&[&str]; 3] = [
        &[
            "edit", "a.mp4", "--from", "0", "--to", "2", "--out", "c.mp4", "--json",
        ],
        &["join", "a.mp4", "b.mp4", "--out", "d.mp4", "--json"],
        &["make", "--script", "s.txt", "--out", "f.mp4", "--json"],
    ];
    for args in cases {
        let o = e
            .cmd("ok")
            .env("SCRIPTVOX_FFMPEG", &wrap)
            .args(args)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(o.status.code(), Some(3), "{args:?}: {v}");
    }
}

// "Make the subtitles bigger and put them at the top" (eval 8 Dec, sentence 61): `--caption-size large@top` places
// the captions as brief `caption_at` does. On a black clip the top band gets the light text and the bottom stays dark.
#[test]
fn caption_size_at_top_puts_the_captions_at_the_top() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=640x360:d=3",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=44100:cl=mono:d=3",
            "-shortest",
        ])
        .args(["-c:v", "libx264", "-c:a", "aac"])
        .arg(d.path().join("a.mp4"))
        .status()
        .unwrap();
    assert!(st.success());
    let srt = "1\n00:00:00,100 --> 00:00:02,900\nRain falls hard today.\n";
    std::fs::write(d.path().join("a.srt"), srt).unwrap();
    let run = |size: &str, out: &str| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args([
                "edit",
                "a.mp4",
                "--captions-file",
                "a.srt",
                "--caption-size",
                size,
            ])
            .args(["--out", out, "--json"])
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    let (code, v) = run("large@top", "t.mp4");
    assert_eq!(code, Some(0), "{v}");
    // The brightest value in a band of the frame at 1.5 s.
    let peak = |y: u32| {
        let o = std::process::Command::new(&ff)
            .current_dir(d.path())
            .args(["-v", "error", "-ss", "1.5", "-i", "t.mp4"])
            .args(["-vf", &format!("crop=640:120:0:{y}"), "-frames:v", "1"])
            .args(["-f", "rawvideo", "-pix_fmt", "gray", "-"])
            .output()
            .unwrap();
        o.stdout.into_iter().max().unwrap_or(0)
    };
    assert!(
        peak(0) > 150 && peak(240) < 60,
        "top {} bottom {}",
        peak(0),
        peak(240)
    );
    let (code, v) = run("large@side", "x.mp4");
    assert_eq!(code, Some(2), "{v}");
}

// Licence backlog row 22: an SRT 1.5 s late is fitted to the speech of its video with `@sync`, no speech to text.
#[test]
fn captions_file_at_sync_fits_a_late_file() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let spans = [
        (1.0, 2.5),
        (4.0, 4.8),
        (7.0, 9.2),
        (11.0, 11.6),
        (13.5, 16.0),
    ];
    let on: Vec<String> = spans
        .iter()
        .map(|(a, b)| format!("between(t\\,{a}\\,{b})"))
        .collect();
    let src = format!(
        "aevalsrc=0.3*sin(2*PI*300*t)*({}):s=48000:d=18",
        on.join("+")
    );
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=320x240:d=18",
            "-f",
            "lavfi",
            "-i",
            &src,
        ])
        .args(["-shortest", "-c:v", "libx264", "-c:a", "aac"])
        .arg(d.path().join("a.mp4"))
        .status()
        .unwrap();
    assert!(st.success());
    let clock = |t: f64| {
        let ms = (t * 1000.0).round() as u64;
        format!("00:00:{:02},{:03}", ms / 1000, ms % 1000)
    };
    let srt: Vec<String> = spans
        .iter()
        .enumerate()
        .map(|(i, (a, b))| {
            format!(
                "{}\n{} --> {}\nLine {}\n",
                i + 1,
                clock(a + 1.5),
                clock(b + 1.5),
                i + 1
            )
        })
        .collect();
    std::fs::write(d.path().join("late.srt"), srt.join("\n")).unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "edit",
            "a.mp4",
            "--captions-file",
            "late.srt@sync",
            "--out",
            "b.mp4",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let s = &v["captions_sync"];
    assert_eq!(s["shifts_s"].as_array().map(Vec::len), Some(1), "{v}");
    assert!(
        (s["shifts_s"][0].as_f64().unwrap() + 1.5).abs() < 0.06,
        "{v}"
    );
    assert!(s["on_speech_after"].as_f64().unwrap() > 0.95, "{v}");
    let fixed = std::fs::read_to_string(d.path().join("b.synced.srt")).unwrap();
    assert!(fixed.contains("00:00:01,000 --> 00:00:02,500"), "{fixed}");
}

// Licence backlog row 9: `--keep ...@copy` copies between keyframes and checks the join; an open-GOP source falls back.
#[test]
fn keep_at_copy_copies_and_falls_back() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    for (name, params) in [
        ("closed.mp4", "keyint=30:bframes=2"),
        ("open.mp4", "keyint=30:bframes=3:open-gop=1"),
    ] {
        let st = std::process::Command::new(&ff)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=320x240:r=30:d=8",
                "-f",
                "lavfi",
                "-i",
                "sine=d=8",
            ])
            .args([
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-x264-params",
                params,
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(d.path().join(name))
            .status()
            .unwrap();
        assert!(st.success());
    }
    let run = |name: &str| -> Value {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args([
                "edit",
                name,
                "--keep",
                "1.3-6.5@copy",
                "--out",
                &format!("cut-{name}"),
                "--json",
            ])
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(o.status.code(), Some(0), "{v}");
        v
    };
    let v = run("closed.mp4");
    let s = &v["smart_cut"];
    assert_eq!(s["used"], true, "{v}");
    assert_eq!(s["frames"], 156, "{v}");
    assert!(s["copied_s"].as_f64().unwrap() >= 3.9, "{v}");
    assert!(
        (v["metrics"]["seconds_after"].as_f64().unwrap() - 5.2).abs() < 0.1,
        "{v}"
    );
    let v = run("open.mp4");
    assert_eq!(v["smart_cut"]["used"], false, "{v}");
    assert!(
        (v["metrics"]["seconds_after"].as_f64().unwrap() - 5.2).abs() < 0.1,
        "{v}"
    );
    // A quote in the name stays one path in the join list.
    std::fs::copy(d.path().join("closed.mp4"), d.path().join("it's.mp4")).unwrap();
    assert_eq!(run("it's.mp4")["smart_cut"]["used"], true);
    // A playlist is refused by the media gate before ffprobe or FFmpeg opens it.
    std::fs::write(d.path().join("list.m3u8"), "#EXTM3U\nclosed.mp4\n").unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args(["edit", "list.m3u8", "--keep", "1-5@copy", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    assert!(String::from_utf8_lossy(&o.stdout).contains("not a media file"));
    // An invalid fade value is still refused.
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "edit",
            "closed.mp4",
            "--keep",
            "1-5@copy",
            "--fade",
            "in",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn copy_then_edit_pairs_change_the_kept_frames() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    common::ffmpeg(&ff, p, &[
        "-f","lavfi","-i","color=c=red:s=320x240:r=30:d=8,drawbox=c=lime:t=fill:enable='between(t,2,4)',drawbox=c=blue:t=fill:enable='between(t,4,6)'",
        "-f","lavfi","-i","sine=d=8","-c:v","libx264","-g","30","-bf","2","-c:a","aac","pair.mp4"
    ]);
    for (flags, t) in [
        (&["--look", "mono"][..], 1.0),
        (&["--fade", "0.5"], 0.0),
        (&["--duration", "6"], 2.4),
        (&["--speed", "0-2@0.5"], 2.4),
        (&["--speed", "reverse"], 1.0),
        (&["--lower-third", "Mona|Editor"], 1.0),
        (&["--progress"], 1.0),
    ] {
        let base = [
            "edit", "pair.mp4", "--keep", "2-6@copy", "--out", "both.mp4",
        ];
        let (code, v) = rv(&ff, p, &[&base[..], flags].concat());
        assert_eq!(code, Some(0), "{flags:?} {v}");
        assert_eq!(v["smart_cut"]["used"], true, "{flags:?} {v}");
        assert_eq!(v["smart_cut"]["frames"], 120, "{v}");
        let frame = common::frame(&ff, &p.join("both.mp4"), t, (320, 240));
        let [r, g, b, _] = frame[320 * 20 + 20];
        match flags[0] {
            "--look" => assert!(r > 80 && r.abs_diff(g) < 5 && g.abs_diff(b) < 5),
            "--fade" => assert!(r.max(g).max(b) < 10),
            "--speed" if flags[1] == "reverse" => assert!(b > 200 && g < 30),
            "--progress" => assert!(
                g > 200
                    && frame[239 * 320..239 * 320 + 60]
                        .iter()
                        .any(|px| px[0] > 200)
            ),
            "--lower-third" => assert!(
                g > 200
                    && frame[120 * 320..]
                        .iter()
                        .filter(|px| px[1] < 200 || px[0] > 100)
                        .count()
                        > 100
            ),
            _ => assert!(g > 200 && b < 30, "{flags:?} {v}"),
        }
    }
}

// Licence backlog row 11: `--caption-size large@auto` works on the input as it is, and needs the face finder.
#[test]
fn caption_auto_is_refused_where_it_cannot_work() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=s=320x240:d=3",
            "-f",
            "lavfi",
            "-i",
            "sine=d=3",
        ])
        .args(["-shortest", "-c:v", "libx264", "-c:a", "aac"])
        .arg(d.path().join("a.mp4"))
        .status()
        .unwrap();
    assert!(st.success());
    std::fs::write(
        d.path().join("a.srt"),
        "1\n00:00:00,500 --> 00:00:02,000\nHello there\n",
    )
    .unwrap();
    let run = |extra: &[&str]| -> Value {
        let mut args = vec![
            "edit",
            "a.mp4",
            "--captions-file",
            "a.srt",
            "--caption-size",
            "large@auto",
            "--json",
        ];
        args.extend_from_slice(extra);
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_DATA", d.path().join("data"))
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(
            o.status.code(),
            Some(2),
            "{}",
            String::from_utf8_lossy(&o.stdout)
        );
        serde_json::from_slice(&o.stdout).unwrap()
    };
    let v = run(&["--speed", "1.5"]);
    assert!(
        v["error"]["message"].as_str().unwrap().contains("as it is"),
        "{v}"
    );
    let v = run(&[]);
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("setup face-restore"),
        "{v}"
    );
}

// Licence backlog row 21: `--stabilize` steadies a picture shaken by a moving crop, and works alone.
#[test]
fn stabilize_steadies_a_shaken_picture() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let ok = |args: &[&str]| {
        std::process::Command::new(&ff)
            .args(args)
            .current_dir(d.path())
            .status()
            .unwrap()
            .success()
    };
    // A natural picture: a test pattern's repeating grid matches itself at many shifts. The photo is tool-made.
    let photo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/photos/made-face-clean.jpg");
    std::fs::copy(&photo, d.path().join("p.jpg")).unwrap();
    assert!(ok(&[
        "-v",
        "error",
        "-loop",
        "1",
        "-t",
        "4",
        "-i",
        "p.jpg",
        "-f",
        "lavfi",
        "-i",
        "sine=d=4",
        "-vf",
        "scale=800:800,crop=640:360:'60+20*sin(n*1.7)+12*sin(n*3.1)':'200+14*sin(n*2.3)',fps=30,format=yuv420p",
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-c:a",
        "aac",
        "-shortest",
        "shaky.mp4",
    ]));
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "edit",
            "shaky.mp4",
            "--stabilize",
            "--out",
            "steady.mp4",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let (before, after) = (
        v["stabilize"]["shake_before_pct"].as_f64().unwrap(),
        v["stabilize"]["shake_after_pct"].as_f64().unwrap(),
    );
    assert!(before > 1.0 && after < before / 2.0, "{v}");
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args(["edit", "shaky.mp4", "--stabilize", "--tilt", "2", "--json"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}

// Licence backlog row 26: `--format webm@85` searches the CRF, keeps the plain copy apart, and scores the result.
#[test]
fn export_format_at_a_vmaf_target() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    clip(&ff, d.path(), "a.mp4");
    let (code, v) = rv(
        &ff,
        d.path(),
        &["export", "a.mp4", "--dir", "o", "--format", "webm@85,webm"],
    );
    assert_eq!(code, Some(0), "{v}");
    let m: Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("o/metadata.json")).unwrap())
            .unwrap();
    let f = m["formats"].as_array().unwrap();
    assert_eq!(f.len(), 2, "{m}");
    let q = &f[0]["quality"];
    assert_eq!(f[0]["file"], "video.q85.webm", "{m}");
    assert!(
        q["probes"].as_array().unwrap().len() <= 6 && q["vmaf"].as_f64().is_some(),
        "{q}"
    );
    assert!(d.path().join("o/video.webm").exists() && !d.path().join("o/.probe.webm").exists());
    for bad in ["prores@90", "webm@120"] {
        let (code, v) = rv(
            &ff,
            d.path(),
            &["export", "a.mp4", "--dir", "o2", "--format", bad],
        );
        assert_eq!(code, Some(2), "{bad}: {v}");
    }
}

// Licence backlog row 17 (G092): `clips --by signals` finds the loud moving part of footage with no speech, no service.
#[test]
fn clips_by_signals_finds_the_loud_moving_part() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let ok = std::process::Command::new(&ff)
        .current_dir(d.path())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=0x335577:s=320x180:d=6,noise=alls=8:allf=t",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:d=6",
            "-f",
            "lavfi",
            "-i",
            "color=c=0x775533:s=320x180:d=6,noise=alls=8:allf=t",
            "-f",
            "lavfi",
            "-i",
            "anoisesrc=a=0.01:d=6",
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=6,volume=0.6",
            "-f",
            "lavfi",
            "-i",
            "anoisesrc=a=0.01:d=6",
            "-filter_complex",
            "[0:v][3:a][1:v][4:a][2:v][5:a]concat=n=3:v=1:a=1[v][a]",
            "-map",
            "[v]",
            "-map",
            "[a]",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "foot.mp4",
        ])
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let (code, v) = rv(
        &ff,
        d.path(),
        &[
            "clips", "foot.mp4", "--by", "signals", "--count", "1", "--min", "4", "--max", "7",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    let c = &v["clips"][0];
    assert!(
        (c["from"].as_f64().unwrap() - 6.0).abs() < 0.3
            && (c["to"].as_f64().unwrap() - 12.0).abs() < 0.3,
        "{c}"
    );
    assert!(c["why"].as_str().unwrap().contains("loud"), "{c}");
}

// Licence backlog row 10 (G063): `media find` on a project with no index says what fills it.
#[test]
fn media_find_with_no_index_says_what_fills_it() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let (code, v) = rv(&ff, d.path(), &["media", "find", "drone beach"]);
    assert_eq!(code, Some(10), "{v}");
    assert!(
        v["error"]["fix"].as_str().unwrap().contains("analyze"),
        "{v}"
    );
}

// Licence backlog row 12 (G061): `--captions <look>` in edit; an unknown name lists the looks.
#[test]
fn edit_caption_look_and_unknown_name() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    clip(&ff, d.path(), "a.mp4");
    let (code, v) = rv(
        &ff,
        d.path(),
        &["edit", "a.mp4", "--captions", "glitter", "--plan"],
    );
    assert_eq!(code, Some(2), "{v}");
    assert!(v["error"]["fix"].as_str().unwrap().contains("punch"), "{v}");
    let (code, v) = rv(&ff, d.path(), &["clips", "a.mp4", "--captions", "glitter"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(v["error"]["fix"].as_str().unwrap().contains("punch"), "{v}");
}

#[test]
fn edit_plan_names_and_hook_times() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    av_source(&ff, &p.join("in.mp4"), 2., 2., -6);
    let run = |flags: &[&str]| rv(&ff, p, &[&["edit", "in.mp4"][..], flags].concat());
    for flags in [
        &["--look", "mono", "--plan"][..],
        &["--keep", "0-1@copy", "--plan"],
        &["--tilt", "5", "--plan"],
        &["--layout", "stack", "--plan"],
        &["--look", "mono", "--out", "nested/out.mp4", "--plan"],
        &["--keep", "0-1", "--plan"],
    ] {
        let (code, v) = run(flags);
        assert_eq!(code, Some(0), "{v}");
        assert_eq!(
            v["plan"]["stages"][0],
            flags[0].trim_start_matches("--"),
            "{v}"
        );
        for dir in ["scriptvox-out", ".scriptvox", "nested"] {
            assert!(
                !p.join(dir).exists(),
                "{flags:?} created {dir}: {:?}",
                std::fs::read_dir(p.join(dir)).unwrap().collect::<Vec<_>>()
            );
        }
    }
    for flags in [
        &["--hook", "Buy now@1-2.1", "--plan"][..],
        &["--hook", "Buy now@1-2.1", "--out", "tail.mp4"],
        &["--hook", "First@0-1;Last@1-3", "--out", "list.mp4"],
    ] {
        let (code, v) = run(flags);
        assert_eq!(code, Some(0), "{v}");
        assert!(
            v["findings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["gate"] == "hook_end" && f["status"] == "warn"),
            "{v}"
        );
    }
    let (code, v) = run(&["--look", "mono", "--plan", "--out", "nested/../in.mp4"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(!p.join("nested").exists());
    for hook in [
        "No time;Second@0-1;Last@-1",
        "Buy now@99-101",
        "Start@2-3",
        "First@0-1;Late@3-5",
    ] {
        let (code, v) = run(&["--hook", hook]);
        assert_eq!(code, Some(2), "{v}");
        assert!(
            v["error"]["message"].as_str().unwrap().contains("--hook"),
            "{v}"
        );
    }
    for flags in [
        &["--stabilize", "--look", "mono"][..],
        &["--tilt", "5", "--progress"],
        &["--loop", "2", "--loudness"],
    ] {
        let (code, v) = run(flags);
        assert_eq!(code, Some(2), "{v}");
        assert!(
            v["error"]["message"].as_str().unwrap().contains(flags[0]),
            "{v}"
        );
    }
    for (flags, name) in [
        (["--look", "mono"], "in-edit.mp4"),
        (["--tilt", "5"], "in-edit-1.mp4"),
    ] {
        let (code, v) = run(&flags);
        assert_eq!(code, Some(0), "{v}");
        assert!(p.join("scriptvox-out").join(name).is_file(), "{v}");
    }
}

#[test]
fn edit_reports_bad_inputs_before_rendering() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    common::ffmpeg(
        &ff,
        p,
        &["-f", "lavfi", "-i", "color=s=320x180:d=2", "in.mp4"],
    );
    common::ffmpeg(&ff, p, &["-f", "lavfi", "-i", "sine=d=1", "sound.wav"]);
    std::fs::write(p.join("bad.srt"), "no timing here").unwrap();
    for (flags, word) in [
        (&["--captions"][..], "no sound"),
        (&["--cut-silence"], "no sound"),
        (&["--captions-file", "missing.srt"], "missing.srt"),
        (&["--captions-file", "bad.srt"], "bad.srt"),
        (&["--sfx", "pop@50"], "after the end"),
        (&["--cut-fillers"], "no sound"),
        (&["--loudness"], "no sound"),
        (&["--keep", "3-4"], "after the end"),
        (&["--keep", "3-4@copy"], "after the end"),
        (&["--hook", ""], "--hook"),
        (&["--lower-third", " "], "--lower-third"),
        (&["--logo", "sound.wav"], "--logo"),
        (&["--logo", "in.mp4"], "in.mp4 is a video"),
        (&["--logo", "missing.png"], "--logo"),
        (&["--duration", "10"], "speed stays"),
        (&["--look", "mono", "--out", "in.mp4/sub.mp4"], "--out"),
        (&[], "--stabilize"),
    ] {
        let (code, v) = rv(&ff, p, &[&["edit", "in.mp4"][..], flags].concat());
        assert_eq!(code, Some(2), "{v}");
        let (plan_code, plan) = rv(&ff, p, &[&["edit", "in.mp4", "--plan"][..], flags].concat());
        assert_eq!(plan_code, code, "{plan}");
        assert_eq!(plan["error"], v["error"], "{plan}");
        assert!(v["error"].to_string().contains(word), "{v}");
    }
    let args = [
        "edit",
        "in.mp4",
        "--reframe",
        "9:16",
        "--track",
        "--local-only",
    ];
    let (code, v) = rv(&ff, p, &args);
    assert_eq!(code, Some(10), "{v}");
    let (preview, plan) = rv(&ff, p, &[&args[..], &["--plan"]].concat());
    assert_eq!(preview, code, "{plan}");
    assert_eq!(plan["error"], v["error"]);
}

#[cfg(unix)]
#[test]
fn edit_and_join_refuse_a_read_only_output_folder() {
    use std::os::unix::fs::PermissionsExt;
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    clip(&ff, p, "one.mp4");
    clip(&ff, p, "two.mp4");
    let dir = p.join("locked");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A privileged test process can write even with all write bits cleared.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    for args in [
        &["edit", "one.mp4", "--look", "mono", "--plan"][..],
        &["edit", "one.mp4", "--look", "mono"],
        &["join", "one.mp4", "two.mp4", "--transition", "cut"],
    ] {
        let (code, v) = rv(&ff, p, &[args, &["--out", "locked/sub/out.mp4"]].concat());
        assert_eq!(code, Some(2), "{v}");
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap()
                .contains("locked/sub/out.mp4"),
            "{v}"
        );
        assert!(
            v["error"]["fix"].as_str().unwrap().contains("writable"),
            "{v}"
        );
        assert!(!dir.join("sub").exists());
    }
}

#[test]
fn missing_media_folder_and_snapshot_range_have_fixes() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    for (args, word) in [
        (&["analyze", "."][..], "clips"),
        (&["analyze", ".", "--beats"], "--beats"),
        (&["analyze", ".", "--transcript"], "--transcript"),
        (&["media", "add", "missing"], "folder"),
    ] {
        let (code, v) = rv(&ff, p, args);
        assert_eq!(code, Some(2), "{v}");
        assert!(
            v["error"]["fix"].is_string() && v["error"].to_string().contains(word),
            "{v}"
        );
    }
    clip(&ff, p, "in.mp4");
    let (code, v) = rv(&ff, p, &["media", "add", "in.mp4"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("in.mp4 is a file"),
        "{v}"
    );
    assert!(
        v["error"]["fix"].as_str().unwrap().contains("folder"),
        "{v}"
    );
    for extra in [&["--plan"][..], &[]] {
        let (code, v) = rv(
            &ff,
            p,
            &[&["edit", "in.mp4", "--look", "mono@50-60"][..], extra].concat(),
        );
        assert_eq!(code, Some(0), "{v}");
        assert!(
            v["findings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["gate"] == "look_time" && f["status"] == "warn"),
            "{v}"
        );
    }
    let (code, v) = rv(&ff, p, &["snapshot", "in.mp4", "--at", "3"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["frames"][0]["t"], 2.96);
    common::ffmpeg(
        &ff,
        p,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=320x240:r=60:d=1,drawbox=c=blue:t=fill:enable='eq(n,59)'",
            "last.mp4",
        ],
    );
    let (code, v) = rv(&ff, p, &["snapshot", "last.mp4", "--at", "1"]);
    assert_eq!(code, Some(0), "{v}");
    let image = p.join(v["artifacts"]["image"].as_str().unwrap());
    assert!(common::frame(&ff, &image, 0., (360, 270))[0][2] > 200);
    for at in ["--at=-3", "--at=3.001", "--at=99", "--at=0,99"] {
        let (code, v) = rv(&ff, p, &["snapshot", "in.mp4", at]);
        assert_eq!(code, Some(2), "{v}");
        assert!(v["error"].to_string().contains("--at"), "{v}");
    }
    let (code, v) = rv(
        &ff,
        p,
        &[
            "check",
            "in.mp4",
            "--hear",
            "--script",
            "Welcome to the show",
        ],
    );
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("--script <file>"),
        "{v}"
    );
}
