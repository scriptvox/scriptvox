//! The MMS voices (docs/specs/voice-mms.md) with no download: the dry run of `setup voice-mms`, its usage errors, the
//! voice rows, and a local-only video that points to the setup of its language. Real runs are in the spec.
mod common;
use serde_json::Value;

fn run(data: &std::path::Path, dir: &std::path::Path, args: &[&str]) -> (i32, Value) {
    let o = common::bin()
        .current_dir(dir)
        .env("SCRIPTVOX_DATA", data)
        .env("SCRIPTVOX_CONFIG", dir.join("cfg"))
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    (
        o.status.code().unwrap(),
        serde_json::from_slice(&o.stdout).unwrap(),
    )
}

#[test]
fn setup_voice_mms_is_one_pinned_language_and_points_the_way() {
    let d = tempfile::tempdir().unwrap();
    let data = d.path().join("data");
    let (code, v) = run(
        &data,
        d.path(),
        &["setup", "voice-mms", "--lang", "hausa", "--dry-run"],
    );
    assert_eq!(code, 0, "{v}");
    let rows = v["downloads"].as_array().unwrap();
    assert_eq!(rows.len(), 5, "{v}");
    let rev = &scriptvox::mms::find("ha").unwrap().revision;
    for r in rows {
        assert!(
            r["url"]
                .as_str()
                .unwrap()
                .contains(&format!("facebook/mms-tts-hau/resolve/{rev}/")),
            "{r}"
        );
        assert_eq!(r["licence"], "CC-BY-NC-4.0");
    }
    assert!(
        v["metrics"]["download_bytes"].as_u64().unwrap() > 100_000_000,
        "{v}"
    );
    assert!(!data.join("plugins").exists(), "a dry run fetches nothing");
    // The next step of a dry run is the install after the person's yes, not the demo (eval 3 Dec).
    assert!(
        v["next"][0].as_str().unwrap().contains("without --dry-run"),
        "{v}"
    );

    let (code, v) = run(&data, d.path(), &["setup", "voice-mms"]);
    assert_ne!(code, 0, "{v}");
    assert!(v["error"]["fix"].as_str().unwrap().contains("ha, "), "{v}");
    let (code, v) = run(
        &data,
        d.path(),
        &["setup", "voice-mms", "--lang", "klingon"],
    );
    assert_ne!(code, 0, "{v}");

    let (code, v) = run(&data, d.path(), &["voices", "--lang", "tg"]);
    assert_eq!(code, 0, "{v}");
    let row = &v["voices"][0];
    assert_eq!(
        (row["engine"].as_str(), row["id"].as_str()),
        (Some("mms"), Some("tgk")),
        "{v}"
    );
    assert_eq!(row["timing"], "estimated");
    assert_eq!(row["network"], false);
    // Not set up yet: the row says so and names its one setup command (eval 3 Dec).
    assert_eq!(row["ready"], false, "{v}");
    assert!(
        row["setup"]
            .as_str()
            .unwrap()
            .contains("setup voice-mms --lang tg"),
        "{v}"
    );

    std::fs::write(
        d.path().join("s.txt"),
        "An haifi dukkan ɗan Adam da 'yanci.",
    )
    .unwrap();
    let (code, v) = run(
        &data,
        d.path(),
        &["make", "--script", "s.txt", "--lang", "ha", "--local-only"],
    );
    assert_eq!(code, 10, "{v}");
    assert!(
        v["needs_input"][0]["human_action"]
            .as_str()
            .unwrap()
            .contains("setup voice-mms --lang ha"),
        "{v}"
    ); // error.fix carries the same line (eval 3 Dec: it was null).
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains("setup voice-mms --lang ha"),
        "{v}"
    );
}
