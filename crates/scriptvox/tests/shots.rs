//! `analyze --shots` and `analyze --like --per-shot` on a 4 part test video (cuts at 2.5, 5 and 7.5 s; part 2 scrolls
//! left), against a fake vision service whose first answer of each pair is bad (docs/specs/shots.md).
mod common;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;

/// A fake OpenAI-compatible service: request 1, 3, 5 ... get `bad`, the others `good`. Each request body is sent on.
fn fake(bad: &'static str, good: &'static str) -> (String, std::sync::mpsc::Receiver<Value>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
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
            let reply = if n % 2 == 0 { bad } else { good };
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

fn parts(ff: &str, dir: &Path) {
    let st = std::process::Command::new(ff)
        .current_dir(dir)
        .args(["-v", "error", "-y"])
        .args(["-f", "lavfi", "-i", "color=c=0x202020:s=320x180:r=24:d=2.5"])
        .args([
            "-f",
            "lavfi",
            "-i",
            "testsrc=s=960x180:r=24:d=2.5,crop=320:180:x='t*100':y=0",
        ])
        .args(["-f", "lavfi", "-i", "color=c=white:s=320x180:r=24:d=2.5"])
        .args(["-f", "lavfi", "-i", "smptebars=s=320x180:r=24:d=2.5"])
        .args([
            "-filter_complex",
            "[0][1][2][3]concat=n=4:v=1,format=yuv420p",
            "-c:v",
            "libx264",
            "parts.mp4",
        ])
        .status()
        .unwrap();
    assert!(st.success());
}

const BAD: &str =
    r#"{"shots":[{"type":"cartoon","what":"x","camera":"x","light":"x","prompt":"x"}]}"#;
const GOOD: &str = r#"{"shots":[
  {"type":"screen","what":"a dark app window","camera":"screen capture","light":"flat","prompt":"a dark app window on a screen"},
  {"type":"broll","what":"coloured shapes slide past","camera":"wide, pans right","light":"even","prompt":"coloured shapes slide past a wide camera that pans right, even light, flat graphic style"},
  {"type":"text","what":"a bold headline on white","camera":"static","light":"flat","prompt":"bold black headline on white"},
  {"type":"avatar","what":"a woman talks to the camera","camera":"medium close up, static","light":"soft key","prompt":"a woman in her thirties talks to the camera in a bright studio, medium close up, static camera, soft key light"}]}"#;

#[test]
fn shots_apart_and_a_per_shot_brief() {
    let Some(ff) = common::ready() else { return };
    let d = tempfile::tempdir().unwrap();
    parts(&ff, d.path());
    let (base, rx) = fake(BAD, GOOD);
    let run = |vision: Option<&str>, args: &[&str]| {
        let mut c = common::bin();
        c.current_dir(d.path())
            .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env_remove("SCRIPTVOX_VISION_URL")
            .env_remove("SCRIPTVOX_VISION_MODEL");
        if let Some(u) = vision {
            c.env("SCRIPTVOX_VISION_URL", u);
        }
        let o = c.args(args).arg("--json").output().unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };

    // No vision service: the measured part, and a finding that says how to set one.
    let (code, v) = run(None, &["analyze", "parts.mp4", "--shots"]);
    assert_eq!(code, Some(0), "{v}");
    let shots = v["shots"].as_array().unwrap();
    assert_eq!(shots.len(), 4, "{v}");
    for (s, at) in shots.iter().zip([0.0, 2.5, 5.0, 7.5]) {
        assert!((s["start"].as_f64().unwrap() - at).abs() < 0.3, "{s}");
        assert!(Path::new(s["frame"].as_str().unwrap()).is_file(), "{s}");
        assert!(s["type"].is_null());
    }
    assert_eq!(shots[0]["motion"]["camera"], "still", "{v}");
    assert_eq!(shots[1]["motion"]["camera"], "pan_right", "{v}");
    assert!(
        v["findings"].to_string().contains("SCRIPTVOX_VISION_URL"),
        "{v}"
    );
    assert_eq!(v["metrics"]["vision_calls"], 0);

    // The plan counts the requests and sends none.
    let (code, v) = run(Some(&base), &["analyze", "parts.mp4", "--shots", "--plan"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["vision_calls"], 1, "{v}");
    assert_eq!(v["metrics"]["vision_frames"], 4, "{v}");
    assert!(rx.try_recv().is_err(), "the plan sent a request");

    // With the service: a bad answer is asked again once, then each shot has its type and prompt.
    let (code, v) = run(Some(&base), &["analyze", "parts.mp4", "--shots"]);
    assert_eq!(code, Some(0), "{v}");
    let first = rx.recv().unwrap();
    let pics = first["messages"][0]["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["type"] == "image_url")
        .count();
    assert_eq!(pics, 4);
    assert!(first.to_string().contains("measured camera: pan_right"));
    assert!(rx.recv().is_ok(), "no second request");
    assert_eq!(v["metrics"]["vision_calls"], 1, "{v}");
    assert_eq!(v["metrics"]["shots_seen"], 4, "{v}");
    let types: Vec<&str> = v["shots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["type"].as_str().unwrap())
        .collect();
    assert_eq!(types, ["screen", "broll", "text", "avatar"]);

    // The per-shot brief: one scene per shot, the same lengths, and `plan` reads it.
    let (code, v) = run(
        Some(&base),
        &["analyze", "parts.mp4", "--like", "b.json", "--per-shot"],
    );
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["scenes"], 4, "{v}");
    let b: Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("b.json")).unwrap()).unwrap();
    let sc = b["scenes"].as_array().unwrap();
    assert_eq!(sc.len(), 4, "{b}");
    for s in sc {
        assert!((s["seconds"].as_f64().unwrap() - 2.5).abs() < 0.3, "{b}");
    }
    assert!(
        sc[0]["generate"].is_null() && sc[0]["note"].as_str().unwrap().contains("capture"),
        "{b}"
    );
    assert!(
        sc[1]["generate"]["prompt"]
            .as_str()
            .unwrap()
            .contains("slide past"),
        "{b}"
    );
    assert_eq!(sc[1]["camera"], "pan_right", "{b}");
    assert!(sc[1]["generate"]["still"].is_null(), "{b}");
    assert_eq!(sc[2]["card"]["kind"], "title", "{b}");
    assert!(sc[3]["note"].as_str().unwrap().contains("lipsync"), "{b}");
    // `plan` and `make` read it as it is.
    scriptvox::brief::Brief::load(&d.path().join("b.json")).unwrap();
}

/// One fake service for both rows: a request with pictures is the vision service (scores when it asks for
/// `highlights`, else what each shot shows), any other POST is the text row, which answers `texts` in order. Every
/// POST body is sent on.
fn router(texts: Vec<String>) -> (String, std::sync::mpsc::Receiver<Value>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut texts = texts.into_iter();
        for s in l.incoming().flatten() {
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
            let out = if line.starts_with("GET") {
                json!({"data": [{"id": "fake-model"}]}).to_string()
            } else {
                let b: Value = serde_json::from_slice(&body).unwrap_or(json!({}));
                let raw = b.to_string();
                let reply = if raw.contains("highlights") {
                    // A thinking part with braces before the JSON, as a thinking model gives.
                    format!("Shot 2 {{moves}} most. {SCORES}")
                } else if raw.contains("image_url") {
                    format!("I look at {{each}} frame. {GOOD}")
                } else {
                    texts.next().unwrap_or_default()
                };
                let _ = tx.send(b);
                json!({"choices": [{"message": {"role": "assistant", "content": reply}}],
                       "usage": {"prompt_tokens": 100, "completion_tokens": 50}})
                .to_string()
            };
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

const SCORES: &str = r#"{"shots":[
  {"score":2,"what":"a dark empty frame","hook":"Nothing yet","why":"empty and still"},
  {"score":9,"what":"coloured shapes slide past","hook":"Shapes on the move","why":"strong motion"},
  {"score":1,"what":"a white frame","hook":"White out","why":"flat and empty"},
  {"score":7,"what":"colour bars","hook":"The bars","why":"bold colours"}]}"#;

/// `write --documentary` and `write --commentary` (docs/specs/write-narrate.md): the vision service reads the 4 shots,
/// the text row writes the voice-over, and the brief cuts the video on its own shots.
#[test]
fn documentary_and_commentary_briefs_from_the_shots() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    parts(&ff, d.path());
    let narr =
        "The screen wakes in the dark, and the shapes begin to move across it in a slow line.";
    let gap = json!({"hook": "A screen wakes", "parts": [{"from": 1, "to": 2, "script": narr}, {"from": 4, "to": 4, "script": narr}]});
    let full = json!({"hook": "A screen wakes", "parts": [{"from": 1, "to": 2, "script": narr}, {"from": 3, "to": 4, "script": narr}]});
    let comment = json!({"hook": "Watch the bars", "parts": [{"from": 2, "to": 2, "script": "This is where it turns."}, {"from": 4, "to": 4, "script": "And the bars say it all."}]});
    let (base, rx) = router(vec![gap.to_string(), full.to_string(), comment.to_string()]);
    let run = |args: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
            .env("SCRIPTVOX_DATA", d.path().join("data"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_VISION_URL", &base)
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout)
                .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&o.stderr))),
        )
    };
    let (code, v) = run(&[
        "connect",
        "local",
        "--url",
        &base,
        "--text",
        "--model",
        "fake-model",
    ]);
    assert_eq!(code, Some(0), "{v}");
    while rx.try_recv().is_ok() {}

    // The plan counts the vision request and sends nothing.
    let doc = [
        "write",
        "--documentary",
        "parts.mp4",
        "--tts",
        "edge",
        "--out",
        "doc.json",
    ];
    let (code, v) = run(&[&doc[..], &["--plan"]].concat());
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["vision_calls"], 1, "{v}");
    assert_eq!(v["metrics"]["shots"], 4, "{v}");
    assert!(rx.try_recv().is_err(), "the plan sent a request");

    // Documentary: an answer with a gap is asked again; the brief covers the whole video on its shots.
    let (code, v) = run(&doc);
    assert_eq!(code, Some(0), "{v}");
    let posts: Vec<Value> = rx.try_iter().collect();
    assert_eq!(posts.len(), 3, "1 vision and 2 text requests: {v}");
    let ask = posts[1]["messages"][1]["content"].as_str().unwrap();
    assert!(
        ask.contains("SHOTS") && ask.contains("coloured shapes slide past"),
        "{ask}"
    );
    assert!(ask.contains("no shot left out"), "{ask}");
    assert!(posts[2].to_string().contains("no gap"), "{}", posts[2]);
    let b: Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("doc.json")).unwrap()).unwrap();
    let sc = b["scenes"].as_array().unwrap();
    assert_eq!(sc.len(), 2, "{b}");
    assert_eq!(sc[0]["media"], "parts.mp4", "{b}");
    assert_eq!(sc[0]["media_from"], 0.0, "{b}");
    assert!(
        (sc[1]["media_from"].as_f64().unwrap() - 5.0).abs() < 0.3,
        "{b}"
    );
    assert!(
        (sc[1]["media_to"].as_f64().unwrap() - 10.0).abs() < 0.1,
        "{b}"
    );
    // The test video has no sound: no `sound` field, which would need an audio stream.
    assert!(sc[0]["sound"].is_null(), "{b}");
    assert!(b["duration"].is_null(), "{b}");
    scriptvox::brief::Brief::load(&d.path().join("doc.json")).unwrap();
    assert_eq!(v["metrics"]["shots"], 4, "{v}");

    // Commentary: kept shots in story order, --duration of the video at most.
    let (code, v) = run(&[
        "write",
        "--commentary",
        "parts.mp4",
        "--duration",
        "20",
        "--out",
        "c.json",
    ]);
    assert_eq!(code, Some(2), "{v}");
    let (code, v) = run(&[
        "write",
        "--commentary",
        "parts.mp4",
        "--duration",
        "6",
        "--tts",
        "edge",
        "--out",
        "c.json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    let posts: Vec<Value> = rx.try_iter().collect();
    assert!(posts.last().unwrap()["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("film commentator"));
    let b: Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("c.json")).unwrap()).unwrap();
    let kept: Vec<(f64, f64)> = b["scenes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["media_from"].as_f64().unwrap(),
                s["media_to"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(kept.len(), 2, "{b}");
    assert!(
        (kept[0].0 - 2.5).abs() < 0.3 && (kept[1].0 - 7.5).abs() < 0.3,
        "{b}"
    );
    scriptvox::brief::Brief::load(&d.path().join("c.json")).unwrap();
}

/// `clips --by vision` (docs/specs/clips-vision.md): the shots are scored by their key frames, the best become shorts.
#[test]
fn highlights_by_the_vision_service() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    parts(&ff, d.path());
    let (base, rx) = router(vec![]);
    let run = |args: &[&str]| {
        let o = common::bin()
            .current_dir(d.path())
            .env("SCRIPTVOX_CONFIG", d.path().join("cfg"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_VISION_URL", &base)
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        )
    };
    let args = [
        "clips",
        "parts.mp4",
        "--by",
        "vision",
        "--count",
        "2",
        "--min",
        "2",
        "--max",
        "5",
        "--aspect",
        "16:9",
    ];
    let (code, v) = run(&[&args[..], &["--plan"]].concat());
    assert_eq!(code, Some(0), "{v}");
    let first = rx.recv().unwrap();
    assert!(first.to_string().contains("highlights"), "{first}");
    assert_eq!(v["metrics"]["shots"], 4, "{v}");
    let c = v["clips"].as_array().unwrap();
    let got: Vec<(u64, f64, &str)> = c
        .iter()
        .map(|c| {
            (
                c["score"].as_u64().unwrap(),
                c["from"].as_f64().unwrap(),
                c["why"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(got.len(), 2, "{v}");
    assert_eq!((got[0].0, got[0].2), (9, "strong motion"), "{v}");
    assert!(
        (got[0].1 - 2.5).abs() < 0.3 && (got[1].1 - 7.5).abs() < 0.3,
        "{v}"
    );
    assert!(c[0]["video"].is_null(), "the plan cut nothing: {v}");
    let (code, v) = run(&args);
    assert_eq!(code, Some(0), "{v}");
    for c in v["clips"].as_array().unwrap() {
        let f = c["video"].as_str().unwrap();
        assert!(Path::new(f).is_file() || d.path().join(f).is_file(), "{c}");
        assert!((c["seconds"].as_f64().unwrap() - 2.5).abs() < 0.3, "{c}");
    }
}
