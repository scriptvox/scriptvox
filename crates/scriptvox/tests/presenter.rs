//! `scriptvox presenter` and scene `presenter` (docs/specs/presenter.md): whose face first, then the part, the limits,
//! and the envelope and label of a result. The plugin is a stub (FFmpeg's test picture): the model is not in CI. No
//! network.
mod common;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// A stub plugin: a 2 s test clip as `<out>/presenter.mp4` and the JSON line.
const STUB: &str = r#"#!/bin/sh
while [ "$1" != "scriptvox_presenter" ]; do shift; done
shift
out=""
while [ $# -gt 0 ]; do
  case "$1" in --out) out="$2"; shift;; esac
  shift
done
"$SCRIPTVOX_FFMPEG" -v error -f lavfi -i "testsrc2=size=256x256:rate=25" -frames:v 50 "$out/presenter.mp4"
echo '{"frames": 50, "fps": 25}' >&2
"#;

struct Setup {
    d: tempfile::TempDir,
}

impl Setup {
    fn new(installed: bool) -> Self {
        let d = tempfile::tempdir().unwrap();
        if installed {
            let data = d.path().join("data");
            let plugin = data
                .join("plugins/presenter")
                .join(scriptvox::presenter::dir().file_name().unwrap());
            std::fs::create_dir_all(plugin.join("models/gfpgan/weights")).unwrap();
            std::fs::write(plugin.join(".scriptvox-ready"), b"").unwrap();
            for (i, n) in scriptvox::presenter::PINS.iter().enumerate() {
                let pin = scriptvox::provision::pin(n).unwrap();
                if i == 0 {
                    let code = data.join("tools").join(&pin.name).join(&pin.version);
                    for b in &pin.bins {
                        std::fs::create_dir_all(code.join(b).parent().unwrap()).unwrap();
                        std::fs::write(code.join(b), b"stub").unwrap();
                    }
                    continue;
                }
                let to = if n.starts_with("presenter-face-") {
                    plugin.join("models/gfpgan/weights")
                } else {
                    plugin.join("models")
                };
                std::fs::write(to.join(&pin.bins[0]), b"stub").unwrap();
            }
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
        std::fs::copy(photo, d.path().join("face.jpg")).unwrap();
        std::fs::write(d.path().join("ok.txt"), b"consent").unwrap();
        Setup { d }
    }

    fn p(&self, rel: &str) -> PathBuf {
        self.d.path().join(rel)
    }

    fn run(&self, ff: &str, args: &[&str]) -> (i32, Value) {
        let mut c = common::bin();
        let o = c
            .current_dir(self.d.path())
            .env("SCRIPTVOX_DATA", self.p("data"))
            .env("SCRIPTVOX_CONFIG", self.p("cfg"))
            .env("SCRIPTVOX_UV", self.p("stub-uv"))
            .env("SCRIPTVOX_FFMPEG", ff)
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| {
            panic!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
        });
        (o.status.code().unwrap(), v)
    }

    /// A tone of this many seconds as `name`.
    fn tone(&self, ff: &str, name: &str, secs: u32) {
        let ok = std::process::Command::new(ff)
            .current_dir(self.d.path())
            .args(["-v", "error", "-f", "lavfi", "-i"])
            .arg(format!("sine=frequency=220:duration={secs}"))
            .arg(name)
            .status()
            .unwrap()
            .success();
        assert!(ok);
    }
}

#[test]
fn presenter_asks_whose_face_then_for_its_part_and_keeps_its_limits() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(false);
    s.tone(&ff, "voice.wav", 2);
    let (code, v) = s.run(&ff, &["presenter", "face.jpg", "--audio", "voice.wav"]);
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["kind"], "consent", "{v}");
    let (code, v) = s.run(
        &ff,
        &["presenter", "face.jpg", "--audio", "voice.wav", "--own"],
    );
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["kind"], "install", "{v}");
    assert!(v["error"]["fix"]
        .as_str()
        .unwrap()
        .contains("setup presenter"));
    // Limits, before the part is asked for.
    s.tone(&ff, "long.wav", 31);
    let (code, v) = s.run(
        &ff,
        &["presenter", "face.jpg", "--audio", "long.wav", "--own"],
    );
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("30"),
        "{v}"
    );
    let (code, v) = s.run(
        &ff,
        &["presenter", "voice.wav", "--audio", "voice.wav", "--own"],
    );
    assert_eq!(code, 2, "{v}");
    let (code, v) = s.run(
        &ff,
        &[
            "presenter",
            "face.jpg",
            "--audio",
            "voice.wav",
            "--own",
            "--out",
            "http://127.0.0.1:1/x.mp4",
        ],
    );
    assert_eq!(code, 2, "{v}");
    assert!(!s.p("http:").exists());
}

#[test]
fn a_presenter_clip_has_the_voice_the_label_and_the_consent() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(true);
    s.tone(&ff, "voice.wav", 2);
    let (code, v) = s.run(
        &ff,
        &[
            "presenter",
            "face.jpg",
            "--audio",
            "voice.wav",
            "--consent",
            "ok.txt",
            "--out",
            "o/talk.mp4",
        ],
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["consent"]["kind"], "consent", "{v}");
    assert_eq!(v["metrics"]["frames"], 50, "{v}");
    // The clip, absolute, in `artifacts` (agent-first eval, 3 Dec night).
    assert_eq!(v["artifacts"]["video"], v["output"], "{v}");
    assert!(
        v["artifacts"]["video"]
            .as_str()
            .unwrap()
            .ends_with("o/talk.mp4"),
        "{v}"
    );
    assert!(v["metrics"]["estimate_s"].as_f64().unwrap() > 200.0, "{v}");
    assert_eq!(v["licence"], scriptvox::presenter::LICENCE);
    let probe = std::process::Command::new(PathBuf::from(&ff).with_file_name("ffprobe"))
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type:format_tags=description",
            "-of",
            "json",
        ])
        .arg(s.p("o/talk.mp4"))
        .output()
        .unwrap();
    let p: Value = serde_json::from_slice(&probe.stdout).unwrap();
    let kinds: Vec<&str> = p["streams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["codec_type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["video", "audio"], "{p}");
    assert!(
        p["format"]["tags"]["description"]
            .as_str()
            .unwrap()
            .starts_with(scriptvox::presenter::LABEL),
        "{p}"
    );
    assert!(!s.p("o/talk.presenter-work").exists());
}

#[test]
fn make_checks_a_presenter_scene_before_any_voice() {
    let Some(ff) = common::ready() else { return };
    let s = Setup::new(false);
    let brief = |scene: Value| {
        std::fs::write(s.p("b.json"), json!({"scenes": [scene]}).to_string()).unwrap();
        s.run(
            &ff,
            &[
                "make", "--brief", "b.json",
                // No --local-only: the voice check would stop first (no local voice here). Each case stops before any voice.
                "--out", "o.mp4",
            ],
        )
    };
    let (code, v) = brief(
        json!({"script": "Hello there.", "media": "face.jpg", "presenter": {"picture": "face.jpg", "consent": "own"}}),
    );
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("presenter"),
        "{v}"
    );
    let (code, v) = brief(
        json!({"script": "Hello there.", "presenter": {"picture": "face.jpg", "consent": "nobody.txt"}}),
    );
    assert_eq!(code, 2, "{v}");
    let (code, v) = brief(
        json!({"script": "Hello there.", "presenter": {"picture": "face.jpg", "consent": "own"}}),
    );
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["kind"], "install", "{v}");
    // Agent-first eval 3 Dec night: the plan of the same brief was ok with no word of the part, so an agent learned it at `make`.
    let (code, v) = s.run(&ff, &["plan", "--brief", "b.json"]);
    assert_eq!(code, 0, "{v}");
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["gate"] == "presenter" && f["status"] == "warn"),
        "{v}"
    );
    assert_eq!(v["next"][0], "scriptvox setup presenter --dry-run", "{v}");
}

/// SadTalker puts the picture and voice paths into shell commands. The wrapper copies them under plain names in a
/// plain folder first, so a picture named `a$(touch pwned).png` gives a clip and runs nothing. The mux below is
/// SadTalker's own (`src/utils/videoio.py`); the same command on the raw names does run the `touch`.
#[test]
fn a_picture_name_with_shell_words_runs_nothing() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let pic = d.path().join("a$(touch pwned).png");
    let wav = d.path().join("v`touch pwned2`;.wav");
    common::ffmpeg(
        &ff,
        d.path(),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x64",
            "-frames:v",
            "1",
            "x.png",
        ],
    );
    common::ffmpeg(
        &ff,
        d.path(),
        &["-f", "lavfi", "-i", "sine=duration=1", "x.wav"],
    );
    std::fs::rename(d.path().join("x.png"), &pic).unwrap();
    std::fs::rename(d.path().join("x.wav"), &wav).unwrap();
    let script = r#"
import os, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from scriptvox_presenter.__main__ import stage
pic, wav, base = Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4])
def mux(video, audio, out):  # as SadTalker does it
    os.system(r'ffmpeg -y -hide_banner -loglevel error -i "%s" -i "%s" "%s"' % (video, audio, out))
work, face, voice = stage(pic, wav, [base / "a b", base / "work"])
assert work.parent == base / "work", work
assert (face.name, voice.name) == ("face.png", "voice.wav")
mux(face, voice, work / "clip.mp4")
assert (work / "clip.mp4").stat().st_size > 0
assert not list(Path.cwd().glob("pwned*")), "a staged name ran a command"
mux(pic, wav, base / "raw.mp4")
assert list(Path.cwd().glob("pwned*")), "the raw names ran nothing: the check proves nothing"
"#;
    let ffdir = Path::new(&ff).parent().unwrap();
    let path = std::env::join_paths(std::iter::once(ffdir.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let o = std::process::Command::new("python3")
        .arg("-I")
        .arg("-c")
        .arg(script)
        .arg(common::root().join("plugins/presenter"))
        .arg(&pic)
        .arg(&wav)
        .arg(d.path())
        .current_dir(d.path())
        .env("PATH", path)
        .output()
        .expect("python3");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}
