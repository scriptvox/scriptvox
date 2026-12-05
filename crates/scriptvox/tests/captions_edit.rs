//! `scriptvox captions <run>` end to end with no voice (docs/specs/captions-edit.md): read the cues, edit two, and the
//! run made again burns exactly the saved SRT; a cue untouched keeps its karaoke times.
mod common;
use serde_json::Value;
use std::path::Path;

fn run(p: &Path, ff: &str, args: &[&str]) -> (Option<i32>, Value) {
    let o = common::bin()
        .current_dir(p)
        .env("SCRIPTVOX_DATA", p.join("data"))
        .env("SCRIPTVOX_CONFIG", p.join("cfg"))
        .env("SCRIPTVOX_FFMPEG", ff)
        .args(args)
        .args(["--json"])
        .output()
        .unwrap();
    (
        o.status.code(),
        serde_json::from_slice::<Value>(&o.stdout).unwrap(),
    )
}

/// The `\k` tags of the dialogue lines of an ASS file, one list a line.
fn karaoke(ass: &str) -> Vec<String> {
    ass.lines()
        .filter(|l| l.contains(",Cap,,"))
        .map(|l| {
            l.split('{')
                .filter_map(|x| x.split_once('}').map(|(k, _)| k.to_string()))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[test]
fn captions_edits_two_cues_and_the_new_run_burns_them() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(
        p.join("b.json"),
        r#"{"tts": "none", "aspect": "16:9", "scenes": [
            {"script": "Captions are easy to fix. This is the first line."},
            {"script": "Here is the second scene. It says goodbye."}]}"#,
    )
    .unwrap();
    let (code, v) = run(p, &ff, &["make", "--brief", "b.json"]);
    assert_eq!(code, Some(0), "{v}");
    let id = v["run_id"].as_str().unwrap().to_string();
    let (code, v) = run(p, &ff, &["captions", &id]);
    assert_eq!(code, Some(0), "{v}");
    let cues = v["cues"].as_array().unwrap();
    assert!(cues.len() >= 3, "{v}");
    let (s2, e2) = (
        cues[1]["start"].as_f64().unwrap(),
        cues[1]["end"].as_f64().unwrap(),
    );
    // Refused, nothing made: a cue out of range, an overlap.
    let (code, _) = run(p, &ff, &["captions", &id, "--text", "99=x"]);
    assert_eq!(code, Some(2));
    let over = format!("2={}:{}", s2 - 0.5, e2);
    let (code, v) = run(p, &ff, &["captions", &id, "--time", &over]);
    assert_eq!(code, Some(2), "{v}");
    // Two cues edited: new words for 1, a shorter time for 2.
    let time = format!("2={}:{}", s2, e2 - 0.3);
    let (code, v) = run(
        p,
        &ff,
        &[
            "captions",
            &id,
            "--text",
            "1=Captions are simple to fix.",
            "--time",
            &time,
            "--wait",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["command"], "captions");
    let child = v["run_id"].as_str().unwrap();
    assert_ne!(child, id);
    let saved =
        std::fs::read_to_string(p.join(format!("scriptvox-out/{id}-captions.srt"))).unwrap();
    let burned =
        std::fs::read_to_string(p.join(format!(".scriptvox/runs/{child}/captions.srt"))).unwrap();
    assert_eq!(saved, burned);
    assert!(burned.contains("Captions are simple to fix."), "{burned}");
    // An untouched cue keeps its word times: the same karaoke tags as the parent's.
    let ass = |r: &str| {
        karaoke(
            &std::fs::read_to_string(p.join(format!(".scriptvox/runs/{r}/captions.ass"))).unwrap(),
        )
    };
    let (a, b) = (ass(&id), ass(child));
    assert_eq!(a.len(), b.len());
    assert_eq!(a[2], b[2], "cue 3 is untouched");
    assert_ne!(a[0], b[0], "cue 1 has new words");
}
