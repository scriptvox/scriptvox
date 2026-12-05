//! `scriptvox lyrics --check` on plain [verse] text: no worker and no row are needed.
mod common;
use serde_json::Value;

#[test]
fn check_finds_the_missing_parts_of_the_song_plan_and_writes_gulf_spelling() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("short.txt"), "[verse]\nالقلب محتار يا غالي\nعساك بخير يا غالي\n\n[chorus]\nوايد اشتقت لك\nوايد وايد يا غالي\n").unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .args([
            "lyrics",
            "--check",
            "short.txt",
            "--gulf-g",
            "--out",
            "g.txt",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(3), "{v}");
    let failed: Vec<&str> = v["rules"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["pass"] == false)
        .map(|r| r["rule"].as_str().unwrap())
        .collect();
    assert_eq!(
        failed,
        ["chorus_repeats", "pre_chorus", "lift_before_last", "rhyme"],
        "{v}"
    );
    assert!(v["rules"]["note"]
        .as_str()
        .unwrap()
        .contains("meter not checked"));
    let g = std::fs::read_to_string(d.path().join("g.txt")).unwrap();
    assert!(g.contains("الگلب") && !g.contains('ق'), "{g}");
    assert!(d.path().join("g.json").is_file());
}
