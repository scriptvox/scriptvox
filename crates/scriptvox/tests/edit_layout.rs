//! `scriptvox edit --layout` (docs/specs/edit-layout.md): two speakers in one frame, on clips made here. No network.
mod common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;

fn rv(ff: &str, dir: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let o = common::bin()
        .current_dir(dir)
        .env("SCRIPTVOX_FFMPEG", ff)
        .env("SCRIPTVOX_DATA", dir.join("no-data"))
        .env("SCRIPTVOX_CONFIG", dir.join("cfg"))
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    (o.status.code(), serde_json::from_slice(&o.stdout).unwrap())
}

/// The mean of red, green and blue over a frame's pixels in rows `rows`.
fn light(px: &[[u8; 4]], w: usize, rows: std::ops::Range<usize>) -> f64 {
    let p = &px[rows.start * w..rows.end * w];
    p.iter()
        .map(|c| (u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])) as f64 / 3.0)
        .sum::<f64>()
        / p.len() as f64
}

#[test]
fn two_halves_stack_and_the_silent_speaker_is_dimmed() {
    let Some(ff) = ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    // A wide two-shot: an orange person on the left, a light blue one on the right, 4 s with a tone.
    ffmpeg(&ff, p, &[
        "-f", "lavfi", "-i",
        "color=c=0xE08030:s=320x180:d=4[a];color=c=0x60B0F0:s=320x180:d=4[b];[a][b]hstack,format=yuv420p[out0]",
        "-f", "lavfi", "-i", "sine=f=440:d=4",
        "-c:v", "libx264", "-c:a", "aac", "-shortest", "two.mp4",
    ]);
    // S1 talks for the first 2 s, S2 for the last 2 s. The shape of a diarizing row's reply, the file that
    // `analyze --transcript --speakers` names in `transcript.file`: its own speaker ids and spacing entries.
    let word = |t: &str, s: f64, e: f64, id: &str| json!({"text": t, "start": s, "end": e, "type": "word", "speaker_id": id});
    std::fs::write(
        p.join("t.json"),
        json!({"language_code": "eng", "text": "Hello there. Hi, welcome.", "words": [
            word("Hello", 0.2, 0.8, "speaker_7"),
            {"text": " ", "start": 0.8, "end": 0.9, "type": "spacing", "speaker_id": "speaker_7"},
            word("there.", 0.9, 1.9, "speaker_7"),
            word("Hi,", 2.2, 2.6, "speaker_2"),
            word("welcome.", 2.7, 3.9, "speaker_2")]})
        .to_string(),
    )
    .unwrap();
    let (code, v) = rv(
        &ff,
        p,
        &[
            "edit",
            "two.mp4",
            "--layout",
            "stack",
            "--speakers",
            "t.json",
            "--out",
            "pod.mp4",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["layout"]["size"], "1080x1920", "{v}");
    assert_eq!(v["speakers"][1]["panel"], 2, "{v}");
    let (w, h) = (1080, 1920);
    let at = |t: f64| frame(&ff, &p.join("pod.mp4"), t, (w, h));
    let (f1, f3) = (at(1.0), at(3.0));
    let (top, bottom) = (100..800, 1100..1800);
    // At 1 s S1 talks: the bottom panel (S2) is darker than at 3 s, and the top the other way round.
    assert!(
        light(&f1, w, bottom.clone()) + 20.0 < light(&f3, w, bottom.clone()),
        "{} {}",
        light(&f1, w, bottom.clone()),
        light(&f3, w, bottom)
    );
    assert!(light(&f3, w, top.clone()) + 20.0 < light(&f1, w, top.clone()));
    // The top panel is the left half (orange: more red than blue), the bottom the right half.
    let c = |f: &[[u8; 4]], y: usize| f[y * w + w / 2];
    assert!(c(&f1, 400)[0] > c(&f1, 400)[2] && c(&f3, 1500)[2] > c(&f3, 1500)[0]);
    // --swap-speakers: S1 lights panel 2, so at 1 s the top is the dim one.
    let (code, v) = rv(
        &ff,
        p,
        &[
            "edit",
            "two.mp4",
            "--layout",
            "stack",
            "--speakers",
            "t.json",
            "--swap-speakers",
            "--out",
            "swap.mp4",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["speakers"][0]["panel"], 2, "{v}");
    let s1 = frame(&ff, &p.join("swap.mp4"), 1.0, (w, h));
    assert!(light(&s1, w, top.clone()) + 20.0 < light(&f1, w, top.clone()));

    // No speaker times: a plain split, and a finding says so.
    let (code, v) = rv(
        &ff,
        p,
        &["edit", "two.mp4", "--layout", "stack", "--out", "plain.mp4"],
    );
    assert_eq!(code, Some(0), "{v}");
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["gate"] == "layout_speakers"),
        "{v}"
    );

    // Two videos side by side; the result is as long as the shorter one.
    ffmpeg(
        &ff,
        p,
        &[
            "-i",
            "two.mp4",
            "-t",
            "3",
            "-c:v",
            "libx264",
            "-c:a",
            "aac",
            "short.mp4",
        ],
    );
    let (code, v) = rv(
        &ff,
        p,
        &[
            "edit",
            "two.mp4",
            "--layout",
            "side",
            "--with",
            "short.mp4",
            "--out",
            "side.mp4",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["layout"]["size"], "1920x1080", "{v}");
    assert_eq!(v["metrics"]["size"], "1920x1080", "{v}");
    assert!(
        (v["metrics"]["seconds_after"].as_f64().unwrap() - 3.0).abs() < 0.2,
        "{v}"
    );

    // Refusals: side of one video, a layout that does not exist, a layout with another option, a file with no speaker.
    std::fs::write(
        p.join("none.json"),
        r#"{"sentences": [{"start": 0, "end": 1, "text": "x"}]}"#,
    )
    .unwrap();
    for bad in [
        vec!["--layout", "side"],
        vec!["--layout", "grid"],
        vec!["--layout", "stack", "--tilt", "2"],
        vec!["--layout", "stack", "--speakers", "none.json"],
    ] {
        let mut a = vec!["edit", "two.mp4"];
        a.extend(&bad);
        let (code, v) = rv(&ff, p, &a);
        assert_eq!(code, Some(2), "{bad:?} {v}");
    }

    // Captions from the same transcript: S2's words in their own colour, a second call on the layout.
    let (code, v) = rv(
        &ff,
        p,
        &[
            "edit",
            "pod.mp4",
            "--captions-file",
            "t.json",
            "--out",
            "cap.mp4",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    // The word being said is in the accent colour (yellow) for S1 and in light blue for S2.
    let yellow = |f: &Path, t: f64| {
        frame(&ff, f, t, (w, h))
            .iter()
            .filter(|c| c[0] > 200 && c[1] > 180 && c[2] < 90)
            .count()
    };
    let cap = p.join("cap.mp4");
    assert!(
        yellow(&cap, 1.2) > 100,
        "S1 word in yellow: {}",
        yellow(&cap, 1.2)
    );
    assert!(
        yellow(&cap, 3.2) < 20,
        "S2 word not yellow: {}",
        yellow(&cap, 3.2)
    );
    // With --from the indexes move with the words: S2's words, now at 0 s, are still not yellow.
    let (code, v) = rv(
        &ff,
        p,
        &[
            "edit",
            "pod.mp4",
            "--captions-file",
            "t.json",
            "--from",
            "2",
            "--out",
            "cap2.mp4",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert!(yellow(&p.join("cap2.mp4"), 1.2) < 20);
}
