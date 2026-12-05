//! Every camera move of `media::CAMERAS` and every look of `media::LOOKS` runs in real FFmpeg, on a still and on a
//! clip, in the shot graph `make` uses (docs/specs/motion-recipes.md). A string test cannot catch a bad expression
//! (`zoompan` knows `on`, not `t`); this does. The video must keep every frame: a two-layer move that drops or adds
//! frames would shift the voice. Skipped when SCRIPTVOX_FFMPEG is unset. No network.
use scriptvox::media::{graph, look, Item, Kind, CAMERAS, LOOKS, XFADE};
use std::path::Path;
use std::process::Command;

const CUTS: [(f64, f64); 2] = [(0.0, 1.5), (1.5, 3.0)];

fn frames(ff: &str, inputs: &[String], g: &str, label: &str) -> Result<u64, String> {
    let o = Command::new(ff)
        .args(["-hide_banner", "-nostats", "-y"])
        .args(inputs)
        // Encoded as `make` does (libx264): a stream with no frame rate passes `-f null` and stops the encoder.
        .args([
            "-filter_complex",
            g,
            "-map",
            label,
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-f",
            "matroska",
            "-",
        ])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    if !o.status.success() {
        return Err(err.lines().rev().take(4).collect::<Vec<_>>().join(" | "));
    }
    Ok(err
        .rsplit("frame=")
        .next()
        .and_then(|s| s.split_whitespace().next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0))
}

#[test]
fn every_camera_move_and_look_runs_and_keeps_every_frame() {
    let Some(ff) = std::env::var("SCRIPTVOX_FFMPEG")
        .ok()
        .filter(|p| Path::new(p).exists())
    else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let still = dir.path().join("still.png");
    let clip = dir.path().join("clip.mp4");
    for (src, out) in [
        ("testsrc2=s=180x320:r=1:d=1", &still),
        ("testsrc2=s=180x320:r=24:d=4", &clip),
    ] {
        let o = Command::new(&ff)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                src,
            ])
            .args(if out == &still {
                vec!["-frames:v", "1"]
            } else {
                vec![]
            })
            .arg(out)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }
    let fps = 24;
    let want = (CUTS[1].1 * f64::from(fps)).round() as u64;
    let mut bad = vec![];
    for (kind, path) in [(Kind::Image, &still), (Kind::Video, &clip)] {
        let item = Item {
            path: path.into(),
            kind: kind.clone(),
            from: 0.0,
            to: None,
        };
        for (name, _) in CAMERAS {
            // The same move on both shots: its labels must not clash.
            let moves = [Some(name.to_string()), Some(name.to_string())];
            let (inputs, g) = graph(
                std::slice::from_ref(&item),
                &[],
                &moves,
                &CUTS,
                (180, 320),
                fps,
                ("fade", XFADE),
                &[],
            );
            match frames(&ff, &inputs, &g, "[bg]") {
                Ok(n) if n == want => {}
                Ok(n) => bad.push(format!("{name} on {kind:?}: {n} frames of {want}")),
                Err(e) => bad.push(format!("{name} on {kind:?}: {e}")),
            }
        }
    }
    let item = Item {
        path: clip.clone(),
        kind: Kind::Video,
        from: 0.0,
        to: None,
    };
    let (inputs, g) = graph(
        &[item],
        &[],
        &[],
        &CUTS,
        (180, 320),
        fps,
        ("fade", XFADE),
        &[],
    );
    for (name, _) in LOOKS {
        let f = look(Some(name)).unwrap().unwrap_or_else(|| "null".into());
        match frames(&ff, &inputs, &format!("{g};[bg]{f}[out]"), "[out]") {
            Ok(n) if n == want => {}
            Ok(n) => bad.push(format!("look {name}: {n} frames of {want}")),
            Err(e) => bad.push(format!("look {name}: {e}")),
        }
    }
    // A whip ends on the picture itself, as `slow_push` does, never on its mirror (3 Dec 2026: `whip_right` ended
    // flipped). The last frames are compared by PSNR: the same picture is far above 30 dB, the mirror far below.
    let still_item = Item {
        path: still.clone(),
        kind: Kind::Image,
        from: 0.0,
        to: None,
    };
    let last = |name: &str| {
        let out = dir.path().join(format!("{name}.png"));
        let (inputs, g) = graph(
            std::slice::from_ref(&still_item),
            &[],
            &[Some(name.to_string())],
            &[(0.0, 1.5)],
            (180, 320),
            fps,
            ("fade", XFADE),
            &[],
        );
        let o = Command::new(&ff)
            .args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(&inputs)
            .args(["-filter_complex", &g, "-map", "[bg]", "-update", "1"])
            .arg(&out)
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        out
    };
    let base = last("slow_push");
    for name in ["whip_left", "whip_right", "whip_up", "whip_down"] {
        let o = Command::new(&ff)
            .args(["-hide_banner", "-i"])
            .arg(last(name))
            .arg("-i")
            .arg(&base)
            .args(["-lavfi", "psnr", "-f", "null", "-"])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        let db: f64 = err
            .rsplit("average:")
            .next()
            .and_then(|s| s.split_whitespace().next())
            .and_then(|s| s.parse().ok())
            .unwrap_or(f64::INFINITY);
        if db < 30.0 {
            bad.push(format!(
                "{name} ends {db:.1} dB from the picture: mirrored?"
            ));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
