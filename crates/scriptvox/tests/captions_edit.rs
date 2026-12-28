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
        r#"{"tts": "none", "music":"none", "size":720, "aspect": "16:9", "scenes": [
            {"script": "Captions are easy to fix. This is the first line."},
            {"script": "Here is the second scene. It says goodbye."}]}"#,
    )
    .unwrap();
    let (code, v) = run(p, &ff, &["make", "--brief", "b.json"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["gate"] != "silence" && f["gate"] != "loudness"));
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
    let saved = std::fs::read_to_string(v["captions_srt"].as_str().unwrap()).unwrap();
    let burned =
        std::fs::read_to_string(p.join(format!(".scriptvox/runs/{child}/captions.srt"))).unwrap();
    assert_eq!(saved, burned);
    let count = || std::fs::read_dir(p.join("scriptvox-out")).unwrap().count();
    let before = count();
    let (code, plan) = run(p, &ff, &["captions", &id, "--merge", "1", "--plan"]);
    assert_eq!(code, Some(0), "{plan}");
    assert_eq!(before, count());
    assert!(!plan["captions_srt"].is_string());
    let (code, other) = run(p, &ff, &["captions", &id, "--merge", "1", "--wait"]);
    assert_eq!(code, Some(0), "{other}");
    assert_ne!(v["captions_srt"], other["captions_srt"]);
    assert_eq!(other["metrics"]["caption_pages"], cues.len() - 1);
    let (_, again) = run(p, &ff, &["captions", &id, "--merge", "1", "--plan"]);
    assert_eq!(plan["plan_id"], again["plan_id"]);
    assert_eq!(
        saved,
        std::fs::read_to_string(v["captions_srt"].as_str().unwrap()).unwrap()
    );
    for cmd in ["replay", "remake"] {
        let file = v["artifacts"]["video"].as_str().unwrap();
        let (code, again) = run(p, &ff, &[cmd, file, "--out", &format!("{cmd}.mp4")]);
        assert_eq!(code, Some(0), "{again}");
        assert_eq!(
            saved,
            std::fs::read_to_string(again["artifacts"]["captions_srt"].as_str().unwrap()).unwrap()
        );
    }
    let cues = p
        .join(v["captions_srt"].as_str().unwrap())
        .with_extension("json");
    assert!(cues.is_file());
    std::fs::write(cues, "{}").unwrap();
    for cmd in ["replay", "remake"] {
        let (code, err) = run(
            p,
            &ff,
            &[cmd, v["artifacts"]["video"].as_str().unwrap(), "--plan"],
        );
        assert_eq!(code, Some(2), "{err}");
        assert!(err.to_string().contains("overwritten"));
    }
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

#[test]
fn korean_uses_word_timing() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let (code, v) = run(
        p,
        &ff,
        &[
            "make",
            "--brief",
            r#"{"size":720,"lang":"ko","tts":"none","music":"none","script":"사막에도 물이 있습니다. 오래된 빗물이 땅속 깊이 잠들어 있습니다."}"#,
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    let file = p.join(format!(
        ".scriptvox/runs/{}/words.json",
        v["run_id"].as_str().unwrap()
    ));
    let words: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert!(
        words.last().unwrap()["end"].as_f64().unwrap() >= 3.6,
        "{words:?}"
    );
}
