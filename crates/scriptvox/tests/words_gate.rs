//! Gate `words` and the languages a speech row reads well (docs/specs/languages-more.md). A stub of the local speech
//! plugin (the small model's row) answers English words: for a Georgian script that is a row that cannot read the
//! language (warn, exit 0); for an English script it is a wrong video (fail, exit 3). `make` calls the same gate.
mod common;
use serde_json::Value;

#[cfg(unix)]
#[test]
fn words_gate_warns_for_a_language_the_speech_row_cannot_read_and_fails_a_wrong_english_video() {
    use scriptvox::provision as p;
    let Some(ff) = common::ready() else { return };
    let d = tempfile::Builder::new()
        .prefix("svw")
        .tempdir_in("/tmp")
        .unwrap();
    // A moving picture with a tone: the other gates of `check` pass on it.
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x240:d=3:r=24",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=f=330:d=3",
            "-shortest",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(d.path().join("v.mp4"))
        .status()
        .unwrap();
    assert!(st.success());
    // The small local model "installed" as stubs, as in tests/kokoro.rs.
    std::env::set_var("SCRIPTVOX_DATA", d.path().join("data"));
    for n in p::WHISPER_PINS {
        let pin = p::pin(n).unwrap();
        for b in &pin.bins {
            let f = p::tool_dir(&pin).join(b);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, b"stub").unwrap();
        }
    }
    let plugin = p::whisper_dir();
    std::fs::create_dir_all(plugin.join("model")).unwrap();
    std::fs::write(plugin.join(".scriptvox-ready"), b"").unwrap();
    std::fs::write(plugin.join("model/model.bin"), b"stub").unwrap();
    std::env::remove_var("SCRIPTVOX_DATA");
    let uv = d.path().join("stub-uv");
    std::fs::write(
        &uv,
        r#"#!/bin/sh
while [ "$1" != "scriptvox_whisper" ]; do shift; done
printf '{"language":"en","text":"The city of Kalakshi is one of the most beautiful cities.","segments":[{"start":0,"end":3}],"words":[{"text":"The","start":0,"end":0.3}]}' > "$3"
"#,
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&uv, std::fs::Permissions::from_mode(0o755)).unwrap();
    let check = |script: &str, lang: &str| {
        std::fs::write(d.path().join("s.txt"), script).unwrap();
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_DATA", d.path().join("data"))
            .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_UV", &uv)
            .args([
                "check", "v.mp4", "--hear", "--script", "s.txt", "--lang", lang, "--json",
            ])
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        let words = v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["gate"] == "words")
            .cloned()
            .unwrap_or_else(|| panic!("no words finding: {v}"));
        (o.status.code().unwrap(), words, v)
    };

    let (code, f, v) = check("ქალაქში წვიმის წყალი სწრაფად უნდა ჩაედინოს.", "ka");
    assert_eq!(f["status"], "warn", "{v}");
    assert!(
        f["detail"].as_str().unwrap().starts_with(
            "the speech row whisper-small-local does not read ka well; check by ear, or `scriptvox setup speech-large`"
        ),
        "{v}"
    );
    assert_eq!(f["fix"], "scriptvox setup speech-large", "{v}");
    assert_eq!(code, 0, "{v}");

    let (code, f, v) = check(
        "Rain water must flow away from the streets very fast today.",
        "en",
    );
    assert_eq!(f["status"], "fail", "{v}");
    assert_eq!(code, 3, "{v}");

    // The retake preview reads the speech row but never renders the cut.
    std::fs::write(&uv, r#"#!/bin/sh
while [ "$1" != "scriptvox_whisper" ]; do shift; done
printf '{"language":"en","text":"Fix the pipes. Fix the pipes.","segments":[{"start":0,"end":3}],"words":[{"text":"Fix","start":0,"end":0.2},{"text":"the","start":0.2,"end":0.4},{"text":"pipes.","start":0.4,"end":1.0},{"text":"Fix","start":1.5,"end":1.7},{"text":"the","start":1.7,"end":1.9},{"text":"pipes.","start":1.9,"end":2.6}]}' > "$3"
"#).unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_DATA", d.path().join("data"))
        .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
        .env("SCRIPTVOX_FFMPEG", &ff)
        .env("SCRIPTVOX_UV", &uv)
        .args([
            "edit",
            "v.mp4",
            "--cut-retakes",
            "--plan",
            "--local-only",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(o.status.success(), "{v}");
    assert_eq!(v["retakes"].as_array().unwrap().len(), 1, "{v}");
    assert!(v["parts"][0][0].as_f64().unwrap() >= 1.0, "{v}");
    assert!(!d.path().join("scriptvox-out").exists());
}
