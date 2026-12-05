//! `scriptvox face swap` (docs/specs/face-swap.md): consent before any work, the part installed, the label and the
//! record on every result. The plugin is a stub that passes the frames through: the models are not in CI.
mod common;

use serde_json::Value;
use std::path::PathBuf;

struct Setup {
    d: tempfile::TempDir,
}

impl Setup {
    fn new(installed: bool) -> Self {
        let d = tempfile::tempdir().unwrap();
        if installed {
            let plugin = d
                .path()
                .join("data/plugins/faces")
                .join(scriptvox::faces::dir().file_name().unwrap());
            std::fs::create_dir_all(plugin.join("models")).unwrap();
            std::fs::write(plugin.join(".scriptvox-ready"), b"").unwrap();
            for n in scriptvox::faces::PINS
                .iter()
                .chain(&scriptvox::faces::RESTORE_PINS)
            {
                let bin = scriptvox::provision::pin(n).unwrap().bins[0].clone();
                std::fs::write(plugin.join("models").join(bin), b"stub").unwrap();
            }
        }
        // Frames pass through; a face file named noface.* is "a picture with no face" (exit 3).
        std::fs::write(
            d.path().join("stub-uv"),
            r#"#!/bin/sh
while [ "$1" != "scriptvox_faces" ]; do shift; done
case "$*" in *noface*) echo '{"error": "no face in the source picture"}' >&2; exit 3;; esac
cat
case "$*" in *--restore*) echo '{"frames": 1, "restored": 1, "faces": 1, "large": 0}' >&2; exit 0;; esac
echo '{"frames": 1, "swapped": 1}' >&2
"#,
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                d.path().join("stub-uv"),
                std::fs::Permissions::from_mode(0o755),
            )
            .unwrap();
        }
        Setup { d }
    }

    fn p(&self, rel: &str) -> PathBuf {
        self.d.path().join(rel)
    }

    fn run(&self, args: &[&str]) -> (i32, Value) {
        let mut c = common::bin();
        c.current_dir(self.d.path())
            .env("SCRIPTVOX_DATA", self.p("data"))
            .env("SCRIPTVOX_CONFIG", self.p("cfg"))
            .env("SCRIPTVOX_UV", self.p("stub-uv"));
        if let Ok(ff) = std::env::var("SCRIPTVOX_FFMPEG") {
            c.env("SCRIPTVOX_FFMPEG", ff);
        }
        let o = c.args(args).arg("--json").output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| {
            panic!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
        });
        (o.status.code().unwrap(), v)
    }
}

/// An invented "face": a coloured square, no person.
fn picture(ff: &str, s: &Setup, rel: &str) {
    if let Some(d) = s.p(rel).parent() {
        std::fs::create_dir_all(d).unwrap();
    }
    common::ffmpeg(
        ff,
        s.d.path(),
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=orange:s=64x64",
            "-frames:v",
            "1",
            rel,
        ],
    );
}

#[test]
fn no_work_starts_without_a_consent_kind_or_the_part() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(false);
    picture(&ff, &s, "face.png");
    picture(&ff, &s, "in.png");

    let (code, v) = s.run(&["face", "swap", "in.png", "--face", "face.png"]);
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["kind"], "consent", "{v}");
    let fix = v["error"]["fix"].as_str().unwrap();
    assert!(
        fix.contains("--own") && fix.contains("--consent") && fix.contains("--generated"),
        "{v}"
    );

    // --generated is checked: a picture no run of this project made is refused.
    let (code, v) = s.run(&[
        "face",
        "swap",
        "in.png",
        "--face",
        "face.png",
        "--generated",
    ]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no run of this project"),
        "{v}"
    );

    let (code, v) = s.run(&["face", "swap", "in.png", "--face", "face.png", "--own"]);
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["kind"], "install", "{v}");
    assert!(
        v["error"]["fix"].as_str().unwrap().contains("setup faces"),
        "{v}"
    );
    assert!(!s.p("scriptvox-out").exists(), "nothing written");
}

#[test]
fn a_swap_carries_its_label_and_record_and_check_reports_it() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(true);
    // A picture that a run of this project made: beside its job record.
    picture(&ff, &s, ".scriptvox/runs/r_1/character.png");
    std::fs::write(s.p(".scriptvox/runs/r_1/character.job.json"), "{}").unwrap();
    common::ffmpeg(
        &ff,
        s.d.path(),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=s=64x64:r=10:d=1",
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=1",
            "-shortest",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "in.mp4",
        ],
    );

    let (code, v) = s.run(&[
        "face",
        "swap",
        "in.mp4",
        "--face",
        ".scriptvox/runs/r_1/character.png",
        "--generated",
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["consent"]["kind"], "generated", "{v}");
    assert_eq!(v["commercial_ok"], false, "{v}");
    let out = s.p("scriptvox-out/in-face.mp4");
    assert!(out.is_file(), "{v}");
    // The clip, absolute, in `artifacts` (agent-first eval, 3 Dec night).
    assert!(
        std::path::Path::new(v["artifacts"]["video"].as_str().unwrap()).is_absolute(),
        "{v}"
    );
    let rec: Value = serde_json::from_str(
        &std::fs::read_to_string(s.p("scriptvox-out/in-face.mp4.face.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(rec["face_changed"], true);
    assert_eq!(rec["commercial_ok"], false);
    assert_eq!(rec["consent"]["kind"], "generated");
    assert_eq!(rec["models"].as_array().unwrap().len(), 3);

    let (code, v) = s.run(&["check", "scriptvox-out/in-face.mp4"]);
    assert_eq!(code, 0, "{v}");
    let f = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "face_changed");
    assert!(
        f.is_some_and(|f| f["detail"].as_str().unwrap().contains("consent: generated")),
        "{v}"
    );
    // The source has no label.
    let (_, v) = s.run(&["check", "in.mp4"]);
    assert!(!v.to_string().contains("face_changed"), "{v}");

    // Another person: their consent file, kept as a hash.
    std::fs::write(s.p("proof.txt"), "I agree.").unwrap();
    let (code, v) = s.run(&[
        "face",
        "swap",
        "in.mp4",
        "--face",
        ".scriptvox/runs/r_1/character.png",
        "--consent",
        "proof.txt",
        "--out",
        "b.mp4",
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        v["consent"]["proof_sha256"].as_str().unwrap().len(),
        64,
        "{v}"
    );
    assert!(!v.to_string().contains("I agree"), "{v}");

    // A face picture with no face: exit 2, and no result is left.
    picture(&ff, &s, "noface.png");
    let (code, v) = s.run(&[
        "face",
        "swap",
        "in.mp4",
        "--face",
        "noface.png",
        "--own",
        "--out",
        "c.mp4",
    ]);
    assert_eq!(code, 2, "{v}");
    assert!(!s.p("c.mp4").exists() && !s.p("c.mp4.part.mp4").exists());

    // Longer than the limit: refused before the plugin starts.
    common::ffmpeg(
        &ff,
        s.d.path(),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=s=32x32:r=1:d=61",
            "-c:v",
            "libx264",
            "long.mp4",
        ],
    );
    let (code, v) = s.run(&["face", "swap", "long.mp4", "--face", "noface.png", "--own"]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("60"),
        "{v}"
    );
}

#[test]
fn face_restore_needs_its_part_checks_its_input_and_names_the_model() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(false);
    picture(&ff, &s, "in.png");
    let (code, v) = s.run(&["face", "restore", "in.png"]);
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["kind"], "install", "{v}");
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("setup face-restore"),
        "{v}"
    );

    let (code, v) = s.run(&["setup", "face-restore", "--dry-run"]);
    assert_eq!(code, 0, "{v}");
    let t = v.to_string();
    assert!(
        t.contains("gfpgan_1.4.onnx") && t.contains("340299087") && t.contains("Apache-2.0"),
        "{v}"
    );
    assert!(!t.contains("inswapper"), "no swap model in this part: {v}");

    let s = Setup::new(true);
    picture(&ff, &s, "in.png");
    let (code, v) = s.run(&["face", "restore", "in.png", "--strength", "1.5"]);
    assert_eq!(code, 2, "{v}");
    let (code, v) = s.run(&["face", "restore", "in.png", "--strength", "0.6"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["method"], "gfpgan-1.4", "{v}");
    assert_eq!(v["models"][1]["licence"], "Apache-2.0", "{v}");
    assert!(s.p("scriptvox-out/in-restored.png").is_file(), "{v}");
    assert!(
        v["artifacts"]["image"]
            .as_str()
            .unwrap()
            .ends_with("scriptvox-out/in-restored.png"),
        "{v}"
    );
    assert!(v["findings"].to_string().contains("identity"), "{v}");

    // A clip over the frame cap: refused before the plugin starts, with the time it would take.
    common::ffmpeg(
        &ff,
        s.d.path(),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=s=32x32:r=30:d=11",
            "-c:v",
            "libx264",
            "long.mp4",
        ],
    );
    let (code, v) = s.run(&["face", "restore", "long.mp4"]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("minutes"),
        "{v}"
    );
    assert!(!s.p("scriptvox-out/long-restored.mp4").exists());
}
