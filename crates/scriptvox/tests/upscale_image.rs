//! `scriptvox upscale` (docs/specs/upscale-image.md) with no model and no network: the Lanczos fallback at 4x, 2x and
//! 1x in png, jpg and webp, alpha kept, the usage errors, and the dry run of `setup upscale-image`. The model runs are
//! in the spec.
mod common;
use common::*;
use serde_json::Value;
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

fn size(ff: &str, f: &Path) -> String {
    probe(ff, f, "v:0", "stream=width,height").replace('\n', "x")
}

#[test]
fn lanczos_without_the_part_in_three_formats_and_scales() {
    let Some(ff) = ffmpeg_only() else {
        eprintln!("SKIPPED: no SCRIPTVOX_FFMPEG");
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    ffmpeg(
        &ff,
        dir,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=64x48",
            "-frames:v",
            "1",
            "pic.png",
        ],
    );
    ffmpeg(
        &ff,
        dir,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red@0.5:s=40x30,format=rgba",
            "-frames:v",
            "1",
            "alpha.png",
        ],
    );

    let (code, v) = rv(&ff, dir, &["upscale", "pic.png"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["method"], "lanczos", "{v}");
    assert_eq!(v["output_size"], serde_json::json!([256, 192]));
    assert_eq!(size(&ff, &dir.join("scriptvox-out/pic-x4.png")), "256x192");
    // The made file is also in artifacts.image, an absolute path (eval 3 Dec).
    let img = std::path::Path::new(v["artifacts"]["image"].as_str().unwrap());
    assert!(img.is_absolute() && img.is_file(), "{v}");
    // `--plan` names the same file and reads the size with the FFprobe that is there (eval 3 Dec night).
    let (code, p) = rv(&ff, dir, &["--plan", "upscale", "pic.png"]);
    assert_eq!(code, Some(0), "{p}");
    assert_eq!(p["plan"]["output"], v["artifacts"]["image"], "{p}");
    assert_eq!(
        p["plan"]["size"],
        serde_json::json!({"width": 64, "height": 48})
    );
    // A result over the largest side is exit 2 in the plan, as in the command.
    ffmpeg(
        &ff,
        dir,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=s=4100x2",
            "-frames:v",
            "1",
            "wide.png",
        ],
    );
    let (code, p) = rv(&ff, dir, &["--plan", "upscale", "wide.png"]);
    assert_eq!(code, Some(2), "{p}");
    assert!(
        p["error"]["message"]
            .as_str()
            .unwrap()
            .contains("largest side"),
        "{p}"
    );
    std::fs::remove_file(dir.join("wide.png")).unwrap();
    assert!(
        v["findings"].to_string().contains("setup upscale-image"),
        "{v}"
    );

    let (code, v) = rv(
        &ff,
        dir,
        &[
            "upscale",
            "pic.png",
            "--scale",
            "2",
            "--out",
            "o/two.jpg",
            "--quality",
            "70",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["format"], "jpg");
    assert_eq!(size(&ff, &dir.join("o/two.jpg")), "128x96");
    assert_eq!(
        probe(&ff, &dir.join("o/two.jpg"), "v:0", "stream=codec_name"),
        "mjpeg"
    );

    let (code, v) = rv(
        &ff,
        dir,
        &["upscale", "pic.png", "--scale", "1", "--format", "webp"],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["method"], "none", "{v}");
    let webp = dir.join("scriptvox-out/pic-x1.webp");
    assert_eq!(size(&ff, &webp), "64x48");
    assert_eq!(probe(&ff, &webp, "v:0", "stream=codec_name"), "webp");
    assert!(
        !v["findings"].to_string().contains("setup upscale-image"),
        "{v}"
    );

    let (code, v) = rv(&ff, dir, &["upscale", "alpha.png", "--format", "webp"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["alpha"], "kept", "{v}");
    let (code, v) = rv(&ff, dir, &["upscale", "alpha.png", "--format", "jpg"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["alpha"], "dropped (jpg has none)", "{v}");
    let (code, v) = rv(&ff, dir, &["upscale", "alpha.png"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["alpha"], "kept");
    assert_eq!(
        probe(
            &ff,
            &dir.join("scriptvox-out/alpha-x4.png"),
            "v:0",
            "stream=pix_fmt"
        ),
        "rgba"
    );

    // Usage errors: exit 2, nothing written.
    for args in [
        &["upscale", "pic.png", "--scale", "3"][..],
        &["upscale", "pic.png", "--format", "gif"],
        &["upscale", "pic.png", "--out", "x.jpg", "--format", "png"],
        &["upscale", "pic.png", "--quality", "0"],
        &["upscale", "pic.png", "--out", "pic.png", "--scale", "1"],
        &["upscale", "missing.png"],
    ] {
        let (code, v) = rv(&ff, dir, args);
        assert_eq!(code, Some(2), "{args:?} {v}");
        assert!(v["error"]["fix"].is_string(), "{v}");
    }
    assert!(!dir.join("x.jpg").exists());
    // FFmpeg never gets an address or an option as the output: refused, nothing written, no folder made.
    for out in ["http://127.0.0.1:1/x.png", "-y"] {
        let (code, v) = rv(&ff, dir, &["upscale", "pic.png", "--out", out]);
        assert_eq!(code, Some(2), "{out} {v}");
    }
    assert!(!dir.join("http:").exists() && !dir.join("-y").exists());
    // An --out that cannot be written (its folder is a file): exit 2 before the work, with the folder fix.
    let (code, v) = rv(
        &ff,
        dir,
        &["upscale", "pic.png", "--out", "pic.png/big.png"],
    );
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("folder you can write"),
        "{v}"
    );
    ffmpeg(
        &ff,
        dir,
        &["-f", "lavfi", "-i", "testsrc2=s=64x48:d=1", "clip.mp4"],
    );
    let (code, v) = rv(&ff, dir, &["upscale", "clip.mp4"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["fix"].as_str().unwrap().contains("--enhance"),
        "{v}"
    );
}

#[test]
fn setup_upscale_image_dry_run_names_the_pinned_weights() {
    let d = tempfile::tempdir().unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_DATA", d.path().join("data"))
        .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
        .args(["setup", "upscale-image", "--dry-run", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    let row = v["downloads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "upscale-realesrgan-x4plus")
        .unwrap_or_else(|| panic!("{v}"));
    assert_eq!(
        row["url"],
        "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.1.0/RealESRGAN_x4plus.pth"
    );
    assert_eq!(row["licence"], "BSD-3-Clause");
    assert_eq!(row["bytes"], 67_040_989);
    assert!(
        !d.path().join("data/plugins").exists(),
        "a dry run fetches nothing"
    );
}
