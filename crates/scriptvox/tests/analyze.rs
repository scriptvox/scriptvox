//! `scriptvox analyze` on a test video with one hard cut.
mod common;
use serde_json::Value;

#[test]
fn finds_the_cut_and_reports_pace() {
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
            "testsrc2=size=360x640:rate=24:d=3",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "mandelbrot=size=360x640:rate=24",
            "-f",
            "lavfi",
            "-i",
            "sine=f=300:d=6",
        ])
        .args([
            "-filter_complex",
            "[1:v]trim=duration=3,setpts=PTS-STARTPTS[b];[0:v][b]concat=n=2:v=1:a=0[v]",
        ])
        .args([
            "-map",
            "[v]",
            "-map",
            "2:a",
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
        .args(["analyze", "in.mp4", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    assert_eq!(v["metrics"]["shots"], 2, "{v}");
    let cut = v["shot_list"][1]["start"].as_f64().unwrap();
    assert!((cut - 3.0).abs() <= 0.3, "cut at {cut}");
    assert!(std::path::Path::new(v["artifacts"]["shots_image"].as_str().unwrap()).is_file());
}

#[test]
fn beats_gives_the_tempo_of_a_click_track_and_none_for_a_tone() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let make = |name: &str, sound: &str| {
        let st = std::process::Command::new(&ff)
            .current_dir(d.path())
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x180:rate=25:d=12",
            ])
            .args(["-f", "lavfi", "-i", sound])
            .args([
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
                "-y",
                name,
            ])
            .status()
            .unwrap();
        assert!(st.success());
    };
    // A 30 ms click every 0.5 s: 120 beats a minute.
    make(
        "click.mp4",
        "aevalsrc='if(lt(mod(t,0.5),0.03),sin(2*PI*1000*t),0)':d=12:s=44100",
    );
    make("tone.mp4", "sine=f=300:d=12");
    let run = |file: &str, extra: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_FFMPEG", &ff)
            .args(["analyze", file, "--json"])
            .args(extra)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        (o.status.code(), v)
    };
    let (code, v) = run("click.mp4", &["--beats"]);
    assert_eq!(code, Some(0), "{v}");
    let b = &v["beats"];
    assert!((b["bpm"].as_f64().unwrap() - 120.0).abs() < 1.5, "{b}");
    assert_eq!(b["steady"], true, "{b}");
    let times: Vec<f64> = b["times"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_f64().unwrap())
        .collect();
    assert!(times.len() >= 20, "{b}");
    for t in times.iter().filter(|t| **t < 10.0) {
        let off = t.rem_euclid(0.5);
        assert!(off.min(0.5 - off) < 0.04, "beat at {t}");
    }
    // A steady tone has no beat, and the result says so.
    let (code, v) = run("tone.mp4", &["--beats"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["beats"]["steady"], false, "{v}");
    // Without the flag the result has no `beats`.
    let (_, v) = run("click.mp4", &[]);
    assert!(v["beats"].is_null(), "{v}");
}

/// A mono 16-bit WAV of `pcm` at `rate`.
fn wav(path: &std::path::Path, pcm: &[f32], rate: u32) {
    let data: Vec<u8> = pcm
        .iter()
        .flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
        .collect();
    let mut b = Vec::with_capacity(44 + data.len());
    b.extend(b"RIFF");
    b.extend((36 + data.len() as u32).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend((data.len() as u32).to_le_bytes());
    b.extend(data);
    std::fs::write(path, b).unwrap();
}

/// 120 BPM, 8 s parts: intro, verse, chorus, verse, chorus, quiet bridge, louder chorus; a voice tone from 8 s.
fn song() -> (Vec<f32>, Vec<f32>) {
    use std::f64::consts::PI;
    let sr = 22050.0;
    let chords: [&[&[f64]]; 4] = [
        &[&[220.0]],
        &[&[220.0, 261.6, 329.6], &[293.7, 349.2, 440.0]],
        &[
            &[349.2, 440.0, 523.3],
            &[261.6, 329.6, 392.0],
            &[392.0, 493.9, 587.3],
            &[261.6, 329.6, 392.0],
        ],
        &[&[329.6, 415.3, 493.9]],
    ];
    let parts = [
        (0, -6.0),
        (1, -3.0),
        (2, 0.0),
        (1, -3.0),
        (2, 0.0),
        (3, -12.0),
        (2, 2.0),
    ];
    let (mut mix, mut vox) = (vec![], vec![]);
    for (p, (c, gain)) in parts.iter().enumerate() {
        for k in 0..16 {
            let g = 10f64.powf((gain + if *c == 1 && k >= 12 { 2.0 } else { 0.0 }) / 20.0);
            let notes = chords[*c][(k / 4) % chords[*c].len()];
            for i in 0..(0.5 * sr) as usize {
                let t = i as f64 / sr;
                let at = p as f64 * 8.0 + k as f64 * 0.5 + t;
                let kick = if t < 0.05 {
                    (2.0 * PI * 60.0 * t).sin() * (1.0 - t / 0.05)
                } else {
                    0.0
                };
                let tone = notes.iter().map(|f| (2.0 * PI * f * at).sin()).sum::<f64>() / 3.0;
                let v = if p > 0 {
                    0.2 * (2.0 * PI * 330.0 * at).sin()
                } else {
                    0.0
                };
                mix.push((g * (0.6 * kick + 0.3 * tone) + v) as f32);
                vox.push(v as f32);
            }
        }
    }
    (mix, vox)
}

#[test]
fn song_measures_the_shape_passes_the_hook_gate_and_writes_a_loop() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let (mix, vox) = song();
    wav(&d.path().join("take.wav"), &mix, 22050);
    wav(&d.path().join("vocals.wav"), &vox, 22050);
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "analyze",
            "take.wav",
            "--json",
            "--song",
            "--vocals",
            "vocals.wav",
            "--loop",
            "loop.wav",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let m = &v["song"]["measure"];
    assert_eq!(m["chorus_count"], 3, "{m}");
    assert!(
        (m["first_vocal_s"].as_f64().unwrap() - 8.0).abs() < 0.3,
        "{m}"
    );
    assert_eq!(v["song"]["hook"]["pass"], true, "{v}");
    let l = &v["song"]["loop"];
    let len = l["end_s"].as_f64().unwrap() - l["start_s"].as_f64().unwrap();
    assert!((len - 15.0).abs() < 0.2, "{l}");
    let file = std::path::Path::new(v["artifacts"]["loop"].as_str().unwrap());
    // 16-bit mono at the take's rate: 15 s is about 661 kB.
    let bytes = std::fs::metadata(file).unwrap().len() as f64;
    assert!(
        (bytes / (22050.0 * 2.0) - 15.0).abs() < 0.2,
        "{bytes} bytes"
    );
    // Stage 3: a scorer's line that says the take is near a training song fails the take, whatever its style score.
    std::fs::write(d.path().join("score.json"), "self-test ok\n{\"emirati\": 0.3, \"copy\": 0.9, \"copy_limit\": 0.848, \"singer\": 0.5, \"singer_limit\": 0.887, \"ok\": false}\n").unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "analyze",
            "take.wav",
            "--json",
            "--song",
            "--score",
            "score.json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["song"]["style"]["pass"], false, "{v}");
    assert_eq!(v["song"]["style"]["score"], 0.3);
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["gate"] == "song_not_a_copy" && f["status"] == "fail"),
        "{v}"
    );
    // A second run does not write over the loop.
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args([
            "analyze", "take.wav", "--json", "--song", "--loop", "loop.wav",
        ])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}
