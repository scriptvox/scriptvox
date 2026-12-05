//! `analyze --like --style` and `--like --concepts` on a 10 s test video with no sound, against one fake service that
//! plays the vision row and the text row: its answers come in a fixed order, the first of each pair not valid
//! (docs/specs/like-style.md, docs/specs/like-concepts.md). No network.
mod common;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;

/// A fake OpenAI-compatible service: the n-th request gets `replies[n]`. Each request body is sent on.
fn fake(replies: Vec<String>) -> (String, std::sync::mpsc::Receiver<Value>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for (n, s) in l.incoming().flatten().enumerate() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut line, mut len) = (String::new(), 0usize);
            r.read_line(&mut line).unwrap();
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
                if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; len];
            let _ = r.read_exact(&mut body);
            let _ = tx.send(serde_json::from_slice(&body).unwrap_or(json!({})));
            let reply = replies.get(n).cloned().unwrap_or_default();
            let out = json!({"choices": [{"message": {"content": reply}}]}).to_string();
            let mut w = s;
            let _ = write!(
                w,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
                out.len()
            );
        }
    });
    (base, rx)
}

fn video(ff: &str, dir: &Path) {
    let st = std::process::Command::new(ff)
        .current_dir(dir)
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("gradients=s=360x640:r=24:d=10:c0=0x1E4D2B:c1=0x3F6B2E,format=yuv420p")
        .args(["-c:v", "libx264", "ref.mp4"])
        .status()
        .unwrap();
    assert!(st.success());
}

/// The style answer for the 4 frames of a 10 s video, after a thinking part with braces in it.
fn style(role2: &str) -> String {
    format!(
        r##"<think>The frames {{look}} green.</think>{{"subject":"rain gardens in a city","look":"natural","light":"soft",
        "background":["#1E4D2B","#3F6B2E"],"captions":"pop","caption_at":"middle","caption_size":"large","caption_box":true,
        "caption_case":"mixed","accent":"#F2E600","frames":[
        {{"role":"hook","card":"title","picture":"plain","prompt":""}},
        {{"role":"{role2}","card":"diagram","picture":"plain","prompt":""}},
        {{"role":"explain","card":"diagram","picture":"plain","prompt":""}},
        {{"role":"call_to_action","card":"list","picture":"plain","prompt":""}}]}}"##
    )
}

fn concept(hook: &str, angle: &str) -> String {
    format!(
        r#"{{"angle":"{angle}","structure":"problem and fix","hook":"{hook}","scenes":[
        {{"script":"{hook} Rain runs off roofs and roads.","card_words":["Where rain goes"]}},
        {{"script":"A rain garden holds the water, and its soil cleans it before it sinks in.","card_words":["Rain","Soil","Ground water"]}},
        {{"script":"Plant one at home and your street floods less.","card_words":["Fewer floods","Cleaner water"]}}]}}"#
    )
}

#[test]
fn style_and_concepts_from_a_reference() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    video(&ff, d.path());
    let same = format!(
        r#"{{"concepts":[{},{}]}}"#,
        concept("Where does rain go?", "a"),
        concept("Where does rain go?", "b")
    );
    let good = format!(
        r#"Plan: {{two ideas}}. {{"concepts":[{},{}]}}"#,
        concept("Where does rain go?", "the drain"),
        concept("Your street floods.", "the home owner")
    );
    let (base, rx) = fake(vec![
        style("outro"),   // --style: a role not in the list, asked again
        style("explain"), // valid
        style("explain"), // --concepts: the style
        same,             // two concepts with one hook: asked again with the fault
        good,
        style("explain"), // --concepts again: the style, then two answers with no JSON
        "no".into(),
        "still no".into(),
    ]);
    std::fs::create_dir_all(d.path().join("cfg")).unwrap();
    std::fs::write(
        d.path().join("cfg/generators.toml"),
        format!("[[text]]\nname = \"local\"\nbase = \"{base}\"\nmodel = \"m\"\nkey = \"none\"\nthink = false\n"),
    )
    .unwrap();
    let run = |vision: bool, args: &[&str]| {
        let mut c = common::bin();
        c.current_dir(d.path())
            .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env_remove("SCRIPTVOX_VISION_URL")
            .env_remove("SCRIPTVOX_VISION_MODEL");
        if vision {
            c.env("SCRIPTVOX_VISION_URL", format!("{base}/v1"));
        }
        let o = c.args(args).arg("--json").output().unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };

    // No vision service: --style still writes a brief with what the frames give (eval 3 Dec night), with a warn
    // finding and the missing fields; --concepts is exit 10 and writes nothing.
    let (code, v) = run(
        false,
        &["analyze", "ref.mp4", "--like", "s.json", "--style"],
    );
    assert_eq!(code, Some(0), "{v}");
    // The measure needs no service: it ran, and this video has no captions to measure.
    assert_eq!(v["style"]["measured"]["frames"], 0, "{v}");
    assert!(v["style"]["measured"]["caption_size"].is_null(), "{v}");
    let missing = v["style"]["missing"].to_string();
    assert!(
        missing.contains("look") && missing.contains("caption_case"),
        "{v}"
    );
    assert!(
        v["findings"].to_string().contains("SCRIPTVOX_VISION_URL"),
        "{v}"
    );
    let b: Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("s.json")).unwrap()).unwrap();
    assert!(
        b["aspect"].is_string() && b.get("caption_case").is_none(),
        "{b}"
    );
    std::fs::remove_file(d.path().join("s.json")).unwrap();
    let (code, v) = run(
        false,
        &["analyze", "ref.mp4", "--like", "s.json", "--concepts", "2"],
    );
    assert_eq!(code, Some(10), "{v}");
    assert!(!d.path().join("s.json").exists());
    // The plan sends nothing.
    let (code, v) = run(
        true,
        &[
            "analyze", "ref.mp4", "--like", "s.json", "--style", "--plan",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["vision_calls_at_most"], 2, "{v}");
    let (code, v) = run(
        true,
        &[
            "analyze",
            "ref.mp4",
            "--like",
            "s.json",
            "--concepts",
            "3",
            "--plan",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["plan"]["calls_at_most"], 2, "{v}");
    assert!(v["plan_id"].as_str().is_some(), "{v}");
    assert!(rx.try_recv().is_err(), "a plan sent a request");
    assert!(!d.path().join("s.json").exists());

    // --style: one bad answer, asked again; the brief has the style fields that load, and says what it left out.
    let (code, v) = run(true, &["analyze", "ref.mp4", "--like", "s.json", "--style"]);
    assert_eq!(code, Some(0), "{v}");
    let first = rx.recv().unwrap();
    let pics = first["messages"][0]["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["type"] == "image_url")
        .count();
    assert_eq!(pics, 4);
    assert!(rx.recv().is_ok(), "no second request");
    assert_eq!(v["metrics"]["vision_calls"], 2, "{v}");
    assert_eq!(v["style"]["scenes"].as_array().unwrap().len(), 3, "{v}");
    let b: Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("s.json")).unwrap()).unwrap();
    assert_eq!(b["accent"], "#F2E600");
    assert_eq!(b["background"], "#1E4D2B,#3F6B2E");
    assert_eq!(b["captions"], "pop");
    assert_eq!(b["scenes"][1]["card"]["kind"], "diagram");
    assert!(b["caption_at"].is_null(), "cards take the middle: {b}");
    assert!(v["findings"].to_string().contains("caption_at"), "{v}");

    // --concepts 2: the style, then a text answer with one hook twice, asked again; two briefs, each planned.
    let (code, v) = run(
        true,
        &["analyze", "ref.mp4", "--like", "c.json", "--concepts", "2"],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["text_calls"], 2, "{v}");
    let _style = rx.recv().unwrap();
    let ask1 = rx.recv().unwrap().to_string();
    assert!(ask1.contains("Scene 2: role explain"), "{ask1}");
    // `think = false`: the server is asked to skip the thinking part.
    assert!(ask1.contains(r#""enable_thinking":false"#), "{ask1}");
    let ask2 = rx.recv().unwrap().to_string();
    assert!(ask2.contains("not valid"), "{ask2}");
    let list = v["concepts"].as_array().unwrap();
    assert_eq!(list.len(), 2, "{v}");
    assert_eq!(list[1]["hook"], "Your street floods.");
    for c in list {
        assert!(
            c["plan_id"].as_str().is_some_and(|p| p.starts_with("p_")),
            "{c}"
        );
        assert_eq!(c["cost_usd"], 0.0, "{c}");
        let b: Value =
            serde_json::from_str(&std::fs::read_to_string(c["brief"].as_str().unwrap()).unwrap())
                .unwrap();
        assert_eq!(b["accent"], "#F2E600");
        assert_eq!(
            b["scenes"][1]["card"]["edges"],
            json!([["Rain", "Soil"], ["Soil", "Ground water"]])
        );
    }

    // No valid answer in 2 calls: exit 1 and no file, so the same command runs again.
    let (code, v) = run(
        true,
        &["analyze", "ref.mp4", "--like", "f.json", "--concepts", "2"],
    );
    assert_eq!(code, Some(1), "{v}");
    assert_eq!(v["error"]["code"], "SVX_WRITE_INVALID", "{v}");
    assert!(!d.path().join("f.json").exists());
    assert!(!d.path().join("f.concept1.json").exists());
    for _ in 0..3 {
        rx.recv().unwrap();
    }
    // A paid text row stops for its approval before any frame is sent; its plan keeps the --approve step.
    std::fs::write(
        d.path().join("cfg/generators.toml"),
        format!("[[text]]\nname = \"local\"\nbase = \"{base}\"\nmodel = \"m\"\nkey = \"none\"\nusd_per_1m_in = 1.0\nusd_per_1m_out = 2.0\n"),
    )
    .unwrap();
    let (code, v) = run(
        true,
        &["analyze", "ref.mp4", "--like", "p.json", "--concepts", "2"],
    );
    assert_eq!(code, Some(4), "{v}");
    let id = v["plan_id"].as_str().unwrap().to_string();
    let (code, v) = run(
        true,
        &[
            "analyze",
            "ref.mp4",
            "--like",
            "p.json",
            "--concepts",
            "2",
            "--plan",
        ],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["plan_id"], id.as_str(), "{v}");
    assert!(v["metrics"]["cost_usd"].as_f64().unwrap() > 0.0, "{v}");
    assert!(v["next"].to_string().contains("--approve"), "{v}");
    assert!(rx.try_recv().is_err(), "a stop or a plan sent a request");
}
