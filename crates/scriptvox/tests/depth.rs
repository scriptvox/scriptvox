//! `scriptvox depth` and the depth camera moves (docs/specs/depth.md): the part installed or not, the usage limits,
//! the envelope of a picture, and `make` with `dolly_zoom` on a picture (depth clip when the part is there, the flat
//! split with a note when not). The plugin is a stub: the model is not in CI. No network.
mod common;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// A stub plugin. A picture: one file and the JSON. A move: FFmpeg's moving test picture, as many frames as the
/// seconds and fps say.
const STUB: &str = r#"#!/bin/sh
while [ "$1" != "scriptvox_depth" ]; do shift; done
shift
out=""; size=""; secs=""; fps=""; mv=""
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="$2"; shift;; --size) size="$2"; shift;; --seconds) secs="$2"; shift;;
    --fps) fps="$2"; shift;; --move) mv="$2"; shift;;
  esac
  shift
done
if [ -n "$mv" ]; then
  n=$(awk -v s="$secs" -v f="$fps" 'BEGIN { printf "%d", int(s * f + 0.5) }')
  "$SCRIPTVOX_FFMPEG" -v error -f lavfi -i "testsrc2=size=$size:rate=$fps" -frames:v "$n" -f rawvideo -pix_fmt bgr24 -
  echo '{"frames": 1, "layers": 3}' >&2
  exit 0
fi
printf 'stub' > "$out/x.depth.png"
echo "{\"depth\": \"$out/x.depth.png\", \"width\": 960, \"height\": 640, \"layers\": [{\"index\": 0, \"near_from\": 0, \"near_to\": 0.3}], \"layers_json\": \"$out/x.layers.json\"}"
"#;

struct Setup {
    d: tempfile::TempDir,
}

impl Setup {
    fn new(installed: bool) -> Self {
        let d = tempfile::tempdir().unwrap();
        if installed {
            let plugin = d
                .path()
                .join("data/plugins/depth")
                .join(scriptvox::depth::dir().file_name().unwrap());
            std::fs::create_dir_all(plugin.join("models")).unwrap();
            std::fs::write(plugin.join(".scriptvox-ready"), b"").unwrap();
            let bin = scriptvox::provision::pin(scriptvox::depth::PINS[0])
                .unwrap()
                .bins[0]
                .clone();
            std::fs::write(plugin.join("models").join(bin), b"stub").unwrap();
        }
        std::fs::write(d.path().join("stub-uv"), STUB).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                d.path().join("stub-uv"),
                std::fs::Permissions::from_mode(0o755),
            )
            .unwrap();
        }
        let photo = common::root().join("fixtures/photos/forest-trail.jpg");
        std::fs::copy(photo, d.path().join("photo.jpg")).unwrap();
        Setup { d }
    }

    fn p(&self, rel: &str) -> PathBuf {
        self.d.path().join(rel)
    }

    fn cmd(&self, ff: &str) -> assert_cmd::Command {
        let mut c = common::bin();
        c.current_dir(self.d.path())
            .env("SCRIPTVOX_DATA", self.p("data"))
            .env("SCRIPTVOX_CONFIG", self.p("cfg"))
            .env("SCRIPTVOX_UV", self.p("stub-uv"))
            .env("SCRIPTVOX_FFMPEG", ff);
        c
    }

    fn run(&self, ff: &str, args: &[&str]) -> (i32, Value) {
        let o = self.cmd(ff).args(args).arg("--json").output().unwrap();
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

/// The explain lines of a make result, as one text.
fn explained(v: &Value) -> String {
    v["explain"].to_string()
}

#[test]
fn depth_asks_for_its_part_and_keeps_its_limits() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(false);
    let (code, v) = s.run(&ff, &["depth", "photo.jpg"]);
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["kind"], "install", "{v}");
    assert!(v["error"]["fix"].as_str().unwrap().contains("setup depth"));
    let (code, v) = s.run(&ff, &["depth", "photo.jpg", "--layers", "9"]);
    assert_eq!(code, 2, "{v}");
    let clip = common::root().join("fixtures/media/01-testcard.mp4");
    std::fs::copy(clip, s.p("clip.mp4")).unwrap();
    let (code, v) = s.run(&ff, &["depth", "clip.mp4", "--layers", "3"]);
    assert_eq!(code, 2, "{v}");
    assert!(v["error"]["message"].as_str().unwrap().contains("picture"));
}

#[test]
fn a_picture_gives_its_depth_and_layers_in_the_envelope() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(true);
    let (code, v) = s.run(&ff, &["depth", "photo.jpg", "--layers", "3", "--out", "d"]);
    assert_eq!(code, 0, "{v}");
    assert!(
        Path::new(v["artifacts"]["depth"].as_str().unwrap()).is_file(),
        "{v}"
    );
    assert_eq!(v["layers"][0]["near_to"], 0.3, "{v}");
    assert!(v["artifacts"]["layers_json"].is_string(), "{v}");
    assert_eq!(v["licence"], scriptvox::depth::LICENCE);
    assert_eq!(v["model"]["licence"], "Apache-2.0");
}

fn dolly_brief(s: &Setup) {
    let b = json!({"aspect": "16:9", "size": 720, "transition": "cut", "scenes": [
        {"seconds": 1.5, "media": "photo.jpg", "camera": "dolly_zoom"},
        {"seconds": 1, "media": "photo.jpg", "camera": "dolly_in"},
        {"seconds": 1, "media": "photo.jpg", "camera": "push_in"}
    ]});
    std::fs::write(s.p("b.json"), b.to_string()).unwrap();
}

#[test]
fn make_uses_the_depth_move_on_a_picture_when_the_part_is_there() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(true);
    dolly_brief(&s);
    let (code, v) = s.run(
        &ff,
        &[
            "make",
            "--brief",
            "b.json",
            "--local-only",
            "--out",
            "o.mp4",
        ],
    );
    assert_eq!(code, 0, "{v}");
    let e = explained(&v);
    assert!(e.contains("dolly_zoom on scene 1: 3 depth layers"), "{e}");
    // The depth push in (eval 3 Dec, O until 5 Dec); a plain push_in stays a flat zoom.
    assert!(e.contains("dolly_in on scene 2: 3 depth layers"), "{e}");
    assert!(!e.contains("push_in on scene 3"), "{e}");
    let run = v["run_id"].as_str().unwrap();
    for i in [1, 2] {
        assert!(
            s.p(&format!(".scriptvox/runs/{run}/depth-{i}.mp4"))
                .is_file(),
            "{v}"
        );
    }
    assert!(!s.p(&format!(".scriptvox/runs/{run}/depth-3.mp4")).exists());
}

#[test]
fn make_keeps_the_flat_split_with_a_note_without_the_part() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(false);
    dolly_brief(&s);
    let (code, v) = s.run(
        &ff,
        &[
            "make",
            "--brief",
            "b.json",
            "--local-only",
            "--out",
            "o.mp4",
        ],
    );
    assert_eq!(code, 0, "{v}");
    let e = explained(&v);
    assert!(
        e.contains("dolly_zoom on scene 1: flat two-layer split (`scriptvox setup depth` gives depth layers)"),
        "{e}"
    );
    assert!(
        e.contains("dolly_in on scene 2: flat zoom (`scriptvox setup depth`"),
        "{e}"
    );
    // Also a finding with its fix, for an agent that reads only the findings (eval 3 Dec).
    let f = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "depth_move")
        .unwrap_or_else(|| panic!("{v}"));
    assert_eq!(f["status"], "warn");
    assert!(f["fix"].as_str().unwrap().contains("setup depth"), "{f}");
    assert!(
        v["next"]
            .to_string()
            .contains("scriptvox setup depth --dry-run"),
        "{v}"
    );
}
