//! `scriptvox generate` against a local fake fal queue (P2-002): the money rules, with no network and no spend.
mod common;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// How the fake answers.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    InitError,
    PutError,
    UnsafePut,
    RefusedBalance,
    Locked,
    Blocked,
    Echo,
    DelayedStatus,
    Normal,
    /// As Normal, and each submit answers after 150 ms (a job that takes time; this server answers one call at a time).
    Slow,
    /// Status stays IN_PROGRESS until switched to Normal.
    Busy,
    /// The submit connection closes with no answer.
    Drop,
    /// The submit is refused with 401.
    Refuse,
    /// The job finishes with an error.
    Failed,
    /// The result of a finished job answers 500 with no JSON.
    NoResult,
    /// The clip download fails; pictures still come.
    NoClip,
    /// The result of a finished job answers 500 with a JSON body.
    JsonError,
    /// The result of a finished job is 200 JSON with no transcript in it.
    NoTranscript,
    /// The result names a transcript file, as a self-hosted speech row does. Not in `Normal`: there the listening
    /// check of `make` stays "not checked".
    Transcript,
    /// The same, and the file is not JSON.
    BadTranscript,
    /// A cancel is only requested (202): the job may still finish.
    CancelAsked,
    /// The submit answer names a cancel URL off the queue host.
    CancelElsewhere,
    /// The clip URL answers with a redirect to another address that serves the clip.
    Moved,
}

struct Fake {
    uploads: Arc<std::sync::Mutex<Vec<Vec<u8>>>>,
    port: u16,
    submits: Arc<AtomicUsize>,
    mode: Arc<std::sync::Mutex<Mode>>,
    /// The bytes served as the clip.
    clip: Arc<std::sync::Mutex<Vec<u8>>>,
    /// The bytes served as a picture.
    still: Arc<std::sync::Mutex<Vec<u8>>>,
    /// Submits that carried reference pictures.
    with_refs: Arc<AtomicUsize>,
    /// All reference pictures sent, summed over the submits (`image_urls` lengths).
    refs_sent: Arc<AtomicUsize>,
    /// Each submit's prompt and `image_urls`, in order.
    prompts_refs: Arc<std::sync::Mutex<Vec<(String, Value)>>>,
    /// Image to video submits that carried a last frame in `tail_image_url`.
    with_last: Arc<AtomicUsize>,
    /// Calls to the text model on `/v1/chat/completions` (not submits): it answers one translated line.
    chats: Arc<AtomicUsize>,
    /// Answers of the text model, in order; when empty, the one translated line.
    chat_answers: Arc<std::sync::Mutex<Vec<String>>>,
    /// Each submit's request line and body, in order.
    sent: Arc<std::sync::Mutex<Vec<(String, Value)>>>,
    /// Clips to serve: each submit takes the next one as the clip, while there are any.
    clips: Arc<std::sync::Mutex<Vec<Vec<u8>>>>,
}

fn fake() -> Fake {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let submits = Arc::new(AtomicUsize::new(0));
    let mode = Arc::new(std::sync::Mutex::new(Mode::Normal));
    // With no FFmpeg: not a real clip, but the first bytes of one, as a result must have (`media-inputs.md`).
    let clip = Arc::new(std::sync::Mutex::new(
        b"\0\0\0\x18ftypisom fake-mp4-bytes".to_vec(),
    ));
    let with_refs = Arc::new(AtomicUsize::new(0));
    let with_last = Arc::new(AtomicUsize::new(0));
    let last = with_last.clone();
    let refs_sent = Arc::new(AtomicUsize::new(0));
    let sent = refs_sent.clone();
    let prompts_refs = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = prompts_refs.clone();
    let still = Arc::new(std::sync::Mutex::new(
        b"\x89PNG\r\n\x1a\nfake-png-bytes".to_vec(),
    ));
    let chats = Arc::new(AtomicUsize::new(0));
    let talks = chats.clone();
    let chat_answers = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let said = chat_answers.clone();
    let sent_all = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = sent_all.clone();
    let uploads = Arc::new(std::sync::Mutex::new(Vec::new()));
    let files = uploads.clone();
    let clips = Arc::new(std::sync::Mutex::new(Vec::<Vec<u8>>::new()));
    let queue = clips.clone();
    let (s, m, cl, refs, pic) = (
        submits.clone(),
        mode.clone(),
        clip.clone(),
        with_refs.clone(),
        still.clone(),
    );
    std::thread::spawn(move || {
        for stream in l.incoming().flatten() {
            let mut r = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if r.read_line(&mut line).is_err() {
                continue;
            }
            let mut len = 0usize;
            let mut auth_ok = false;
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap_or(0);
                if h == "\r\n" || h.is_empty() {
                    break;
                }
                let lower = h.to_ascii_lowercase();
                if let Some(v) = lower.strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
                auth_ok |= lower.starts_with("authorization: key test-fal-key");
            }
            let mut body = vec![0; len];
            let _ = r.read_exact(&mut body);
            let mode = *m.lock().unwrap();
            let base = format!("http://127.0.0.1:{port}");
            let (code, ctype, out): (u16, &str, Vec<u8>) = if line.starts_with("GET /v1/models") {
                (
                    200,
                    "application/json",
                    br#"{"data":[{"id":"fake-model"}]}"#.to_vec(),
                )
            } else if line.starts_with("POST /v1/chat/completions") {
                talks.fetch_add(1, Ordering::SeqCst);
                let next = {
                    let mut q = said.lock().unwrap();
                    (!q.is_empty()).then(|| q.remove(0))
                };
                let content = next.unwrap_or_else(|| {
                    "{\"lines\": [\"\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}\"]}".to_string()
                });
                let answer = serde_json::json!({"choices": [{"message": {"role": "assistant",
                    "content": content}}],
                    "usage": {"prompt_tokens": 100, "completion_tokens": 20}});
                (200, "application/json", answer.to_string().into_bytes())
            } else if line.starts_with("POST /storage/upload/initiate ") {
                assert!(auth_ok);
                let v: Value = serde_json::from_slice(&body).unwrap();
                assert!(matches!(
                    v["content_type"].as_str(),
                    Some("image/png" | "audio/wav" | "audio/mpeg")
                ));
                match mode {
                    Mode::InitError => (403,"text/plain",b"private".to_vec()),
                    Mode::UnsafePut => (200,"application/json",serde_json::json!({"upload_url":"http://127.0.0.1:1/private","file_url":format!("{base}/frame.png")}).to_string().into_bytes()),
                    _ =>                 (200,"application/json",serde_json::json!({"upload_url":format!("{base}/put"),"file_url":format!("{base}/frame.png")}).to_string().into_bytes()),
                }
            } else if line.starts_with("PUT /put ") {
                assert!(!auth_ok);
                assert!(
                    body.starts_with(b"\x89PNG")
                        || body.starts_with(b"RIFF")
                        || body.starts_with(b"ID3")
                );
                files.lock().unwrap().push(body);
                if mode == Mode::PutError {
                    (503, "text/plain", b"private".to_vec())
                } else {
                    (200, "text/plain", vec![])
                }
            } else if line.starts_with("POST ") {
                s.fetch_add(1, Ordering::SeqCst);
                if mode == Mode::Slow {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                }
                match mode {
                    Mode::Drop => continue, // close without an answer
                    Mode::Refuse => (401, "application/json", br#"{"detail":"bad key"}"#.to_vec()),
                    _ => {
                        assert!(auth_ok, "the key header is sent");
                        let input: Value = serde_json::from_slice(&body).unwrap();
                        log.lock().unwrap().push((line.clone(), input.clone()));
                        {
                            let mut q = queue.lock().unwrap();
                            if !q.is_empty() {
                                *cl.lock().unwrap() = q.remove(0);
                            }
                        }
                        sent.fetch_add(
                            input["image_urls"].as_array().map_or(0, Vec::len),
                            Ordering::SeqCst,
                        );
                        seen.lock().unwrap().push((
                            input["prompt"].as_str().unwrap_or_default().to_string(),
                            input["image_urls"].clone(),
                        ));
                        if input["image_urls"][0]
                            .as_str()
                            .is_some_and(|u| u.starts_with("data:image/"))
                        {
                            refs.fetch_add(1, Ordering::SeqCst);
                        }
                        if line.contains("image-to-video")
                            && input["tail_image_url"]
                                .as_str()
                                .is_some_and(|u| u.starts_with("data:image/png"))
                            && input["start_image_url"]
                                .as_str()
                                .is_some_and(|u| u.starts_with("data:image/png"))
                        {
                            last.fetch_add(1, Ordering::SeqCst);
                        }
                        if line.contains("kling") {
                            assert_eq!(input["duration"], "5");
                            assert_eq!(input["generate_audio"], false);
                        }
                        let cancel = if mode == Mode::CancelElsewhere {
                            format!("http://localhost:{port}/steal")
                        } else {
                            format!("{base}/q/requests/r1/cancel")
                        };
                        (200, "application/json", format!(r#"{{"request_id":"r1","status_url":"{base}/q/requests/r1/status","response_url":"{base}/q/requests/r1","cancel_url":"{cancel}"}}"#).into_bytes())
                    }
                }
            } else if line.starts_with("PUT ") {
                (
                    if mode == Mode::CancelAsked { 202 } else { 200 },
                    "application/json",
                    br#"{"status":"CANCELLATION_REQUESTED"}"#.to_vec(),
                )
            } else if line.contains("/status") {
                if mode == Mode::DelayedStatus {
                    *m.lock().unwrap() = Mode::Normal;
                    std::thread::sleep(std::time::Duration::from_millis(1100));
                }
                let st = match mode {
                    Mode::Busy | Mode::CancelAsked => r#""IN_PROGRESS""#,
                    Mode::Blocked => {
                        r#""COMPLETED","error":"blocked by safety filter, request was rejected""#
                    }
                    Mode::Failed => r#""COMPLETED","error":"CUDA out of memory""#,
                    _ => r#""COMPLETED""#,
                };
                (
                    200,
                    "application/json",
                    format!(r#"{{"status":{st}}}"#).into_bytes(),
                )
            } else if mode == Mode::RefusedBalance {
                (
                    403,
                    "application/json",
                    br#"{"detail":"Account locked. Exhausted balance","charged":false}"#.to_vec(),
                )
            } else if mode == Mode::Echo {
                (
                    403,
                    "application/json",
                    br#"{"prompt":"account locked request was rejected","status":"REJECTED"}"#
                        .to_vec(),
                )
            } else if mode == Mode::Locked {
                (
                    403,
                    "application/json",
                    br#"{"detail":"User is locked. Reason: Exhausted balance. Top up your balance at fal.ai/dashboard/billing."}"#.to_vec(),
                )
            } else if line.contains("/q/requests/r1 ") && mode == Mode::NoResult {
                (500, "text/plain", b"no result yet".to_vec())
            } else if line.contains("/q/requests/r1 ") && mode == Mode::JsonError {
                (500, "application/json", br#"{"detail":"boom"}"#.to_vec())
            } else if line.contains("/q/requests/r1 ") && mode == Mode::NoTranscript {
                (200, "application/json", br#"{"detail":"late"}"#.to_vec())
            } else if line.contains("/q/requests/r1 ") {
                (
                    200,
                    "application/json",
                    // every result field, so video, image and audio rows all find their URL
                    format!(r#"{{"video":{{"url":"{base}/media/clip.mp4"}},"image":{{"url":"{base}/media/still.png"}},"audio":{{"url":"{base}/media/clip.mp4"}},"images":[{{"url":"{base}/media/still.png"}}],{}"text":"hello there","words":[{{"text":"hello","type":"word","start":0.0,"end":0.4,"speaker_id":"speaker_0"}}]}}"#, if matches!(mode, Mode::Transcript | Mode::BadTranscript) { format!(r#""transcript":{{"url":"{base}/media/talk.json"}},"#) } else { String::new() }).into_bytes(),
                )
            } else if line.contains("/media/talk.json") && mode == Mode::BadTranscript {
                (
                    200,
                    "application/json",
                    b"\0\0\0\x18ftypisom not a transcript".to_vec(),
                )
            } else if line.contains("/media/talk.json") {
                (200, "application/json", br#"{"text":"hello there","words":[{"text":"hello","type":"word","start":0.0,"end":0.4}]}"#.to_vec())
            } else if line.contains("/media/still.png") {
                (200, "image/png", pic.lock().unwrap().clone())
            } else if line.contains("/media/clip.mp4") && mode == Mode::Moved {
                (302, "text/plain", Vec::new())
            } else if line.contains("/media/moved.mp4") {
                (200, "video/mp4", cl.lock().unwrap().clone())
            } else if line.contains("/media/clip.mp4") && mode == Mode::NoClip {
                (500, "text/plain", b"no clip yet".to_vec())
            } else if line.contains("/media/clip.mp4") {
                (200, "video/mp4", cl.lock().unwrap().clone())
            } else {
                (404, "text/plain", b"no".to_vec())
            };
            let moved = if code == 302 {
                format!("Location: http://localhost:{port}/media/moved.mp4\r\n")
            } else {
                String::new()
            };
            let mut w = stream;
            let _ = write!(w, "HTTP/1.1 {code} X\r\nContent-Type: {ctype}\r\n{moved}Content-Length: {}\r\nConnection: close\r\n\r\n", out.len());
            let _ = w.write_all(&out);
        }
    });
    Fake {
        uploads,
        sent: sent_all,
        clips,
        chats,
        chat_answers,
        still,
        with_refs,
        refs_sent,
        prompts_refs,
        with_last,
        port,
        submits,
        mode,
        clip,
    }
}

struct Env {
    dir: tempfile::TempDir,
    fake: Fake,
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let rows = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../registry/generators.toml"
    ))
    .unwrap();
    std::fs::write(
        dir.path().join("gen.toml"),
        rows.replace(r#"hosts = ["fal.media"]"#, r#"hosts = ["127.0.0.1"]"#)
            .replace(
                r#"hosts = ["gen.example.invalid"]"#,
                r#"hosts = ["127.0.0.1"]"#,
            )
            // The test queue is plain loopback http: no private CA.
            .replace("ca = \"selfhost\"\n", ""),
    )
    .unwrap();
    let fake = fake();
    // With FFmpeg, serve a real moving 5 s clip so the clip check passes.
    if let Some(ff) = common::ffmpeg_only() {
        *fake.clip.lock().unwrap() = clip(&ff, "testsrc2=size=360x640:rate=24", 5.0);
        let png = dir.path().join("still-src.png");
        let st = std::process::Command::new(&ff)
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=360x640",
                "-frames:v",
                "1",
            ])
            .arg(&png)
            .status()
            .unwrap();
        assert!(st.success());
        *fake.still.lock().unwrap() = std::fs::read(&png).unwrap();
    }
    Env { dir, fake }
}

impl Env {
    fn run(&self, extra: &[&str]) -> (i32, Value) {
        let mut c = common::bin();
        c.current_dir(self.dir.path())
            .env("SCRIPTVOX_GENERATORS", self.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", self.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", self.dir.path().join("cfg"))
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args([
                "generate",
                "--model",
                "kling-2.6-pro",
                "--prompt",
                "aerial over an oasis",
                "--seconds",
                "5",
                "--json",
            ])
            .args(extra);
        let o = c.output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or(Value::Null);
        (o.status.code().unwrap_or(-1), v)
    }

    /// Any command, with the fake queue and a fal key.
    fn cli(&self, args: &[&str]) -> (i32, Value) {
        let o = common::bin()
            .current_dir(self.dir.path())
            .env("SCRIPTVOX_GENERATORS", self.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", self.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", self.dir.path().join("cfg"))
            .env("SCRIPTVOX_DATA", self.dir.path().join("data"))
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice(&o.stdout).unwrap_or(Value::Null),
        )
    }

    fn approved(&self, extra: &[&str]) -> (i32, Value) {
        let (_, plan) = self.run(&["--plan"]);
        let id = plan["plan_id"].as_str().unwrap().to_string();
        let mut a = vec!["--approve", id.as_str()];
        a.extend_from_slice(extra);
        self.run(&a)
    }

    fn submits(&self) -> usize {
        self.fake.submits.load(Ordering::SeqCst)
    }

    fn set(&self, m: Mode) {
        *self.fake.mode.lock().unwrap() = m;
    }
}

#[test]
fn a_clip_is_made_once_and_its_cost_is_committed() {
    let e = env();
    let (code, v) = e.run(&[]);
    assert_eq!(code, 4, "unapproved: {v}");
    assert_eq!(e.submits(), 0, "nothing is sent before approval");
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["metrics"]["cost_usd"], 0.35);
    assert!(Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file());
    assert_eq!(e.submits(), 1);
    // The same command again: the job is done, nothing is sent.
    let (code, _) = e.approved(&[]);
    assert_eq!(code, 0);
    assert_eq!(e.submits(), 1);
}

#[test]
fn a_last_frame_goes_only_to_a_row_that_takes_one() {
    let e = env();
    // The name is not proof: a file named .png with other bytes is refused before any row is called.
    std::fs::write(e.dir.path().join("first.png"), b"png-bytes").unwrap();
    let (code, v) = e.run(&["--image", "first.png", "--plan"]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("first bytes"),
        "{v}"
    );
    for f in ["first.png", "last.png"] {
        std::fs::write(e.dir.path().join(f), b"\x89PNG\r\n\x1a\npng-bytes").unwrap();
    }
    let both = ["--image", "first.png", "--last-image", "last.png"];
    let (code, v) = e.run(&both);
    assert_eq!(
        code, 2,
        "kling-2.6-pro has no checked last-frame field: {v}"
    );
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("takes no last frame"),
        "{v}"
    );
    let (code, _) = e.run(&["--last-image", "last.png"]);
    assert_eq!(code, 2, "a last frame needs a first frame");
    // An overlay row that names its field.
    let rows = std::fs::read_to_string(e.dir.path().join("gen.toml")).unwrap();
    let rows = rows.replacen(
        "name = \"kling-2.6-pro\"\n",
        "name = \"kling-2.6-pro\"\ntakes_last_frame = \"tail_image_url\"\n",
        1,
    );
    std::fs::write(e.dir.path().join("gen.toml"), rows).unwrap();
    let (_, first_only) = e.run(&["--image", "first.png", "--plan"]);
    let (_, plan) = e.run(&[&both[..], &["--plan"]].concat());
    let id = plan["plan_id"].as_str().unwrap().to_string();
    assert_ne!(
        first_only["plan_id"], plan["plan_id"],
        "the last frame is part of the plan id"
    );
    let (code, v) = e.run(&[&both[..], &["--approve", id.as_str()]].concat());
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 1);
    assert_eq!(
        e.fake.with_last.load(Ordering::SeqCst),
        1,
        "both frames sent"
    );
}

#[test]
fn a_busy_job_resumes_without_a_second_submit() {
    let e = env();
    e.set(Mode::Busy);
    let (code, v) = e.approved(&["--wait-s", "0"]);
    assert_eq!(code, 9, "still running: {v}");
    assert_eq!(e.submits(), 1);
    e.set(Mode::Normal);
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 1, "the rerun polled the same job");
}

#[test]
fn a_submit_without_an_answer_is_an_unconfirmed_charge_and_never_retried() {
    let e = env();
    e.set(Mode::Drop);
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 6, "{v}");
    e.set(Mode::Normal);
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 6, "the marker stops a blind retry: {v}");
    assert_eq!(e.submits(), 1);
    assert!(v["error"]["fix"].as_str().unwrap().contains("delete"));
}

#[test]
fn a_refused_key_releases_the_reservation_and_may_submit_again() {
    let e = env();
    e.set(Mode::Refuse);
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 10, "{v}");
    e.set(Mode::Normal);
    // Released, so the cap of one clip allows this submit.
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 2);
}

/// A brief with one narrated scene and one generated scene.
fn brief(e: &Env, model: Option<&str>, prompt: &str) {
    let mut g = serde_json::json!({"prompt": prompt});
    if let Some(m) = model {
        g["model"] = m.into();
    }
    let b = serde_json::json!({"scenes": [
        {"script": "The desert is quiet at dawn."},
        {"script": "Then the oasis comes alive with birds.", "generate": g},
    ]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
}

impl Env {
    fn make(&self, extra: &[&str], key: bool) -> (i32, Value) {
        let mut c = common::bin();
        c.current_dir(self.dir.path())
            .env("SCRIPTVOX_GENERATORS", self.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", self.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", self.dir.path().join("cfg"))
            .env_remove("CLAUDECODE")
            .env_remove("FAL_KEY")
            .args(["make", "--brief", "b.json", "--json"])
            .args(extra);
        if key {
            c.env("FAL_KEY", "test-fal-key");
        }
        let o = c.output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice(&o.stdout).unwrap_or(Value::Null),
        )
    }
}

#[test]
fn the_plan_prices_a_generated_scene_and_picks_the_cheapest_row() {
    let e = env();
    brief(&e, None, "aerial over an oasis");
    let (code, v) = e.make(&["--plan"], true);
    assert_eq!(code, 0, "{v}");
    let gen: Vec<&Value> = v["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["stage"] == "generate")
        .collect();
    assert_eq!(gen.len(), 1, "{v}");
    assert_eq!(gen[0]["tool"], "video.gen.mischief-2");
    let why = gen[0]["explain"].as_str().unwrap();
    assert!(why.starts_with("scene 2: 5 s"), "{why}");
    // G202: the reason, with the next row the person could name instead.
    assert!(why.contains("; picked: the cheapest of "), "{why}");
    assert!(
        why.contains("rows that fit this scene and can run now; next: "),
        "{why}"
    );
    assert_eq!(v["metrics"]["cost_usd"], 0.10);
    // Another prompt is another plan; nothing was sent.
    brief(&e, None, "aerial over a city");
    let (_, w) = e.make(&["--plan"], true);
    assert_ne!(v["plan_id"], w["plan_id"]);
    let (code, _) = e.make(&[], true);
    assert_eq!(code, 4, "approval first");
    assert_eq!(e.submits(), 0);
}

#[test]
fn a_generated_scene_without_a_key_or_offline_asks_for_input() {
    let e = env();
    brief(&e, Some("kling-2.6-pro"), "aerial over an oasis");
    let (code, v) = e.make(&["--plan"], false);
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["needs_input"][0]["field"], "generate.fal.api_key", "{v}");
    let (code, v) = e.make(&["--plan", "--local-only"], true);
    assert_eq!(code, 10, "{v}");
    brief(&e, Some("no-such-row"), "x");
    let (code, _) = e.make(&["--plan"], true);
    assert_eq!(code, 2);
    // A row named in the brief says so in the plan (G202).
    brief(&e, Some("kling-2.6-pro"), "aerial over an oasis");
    let (code, v) = e.make(&["--plan"], true);
    assert_eq!(code, 0, "{v}");
    let gen = v["stages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["stage"] == "generate")
        .unwrap();
    assert!(
        gen["explain"]
            .as_str()
            .unwrap()
            .ends_with("; picked: named in the brief"),
        "{gen}"
    );
}

#[test]
fn make_renders_a_generated_scene_once_and_a_rerun_pays_nothing() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let w = common::Env::new(&ff);
    common::copy_dir(&w.dir.path().join("worker"), &e.dir.path().join("worker"));
    std::fs::copy(
        w.dir.path().join("voice.mp3"),
        e.dir.path().join("voice.mp3"),
    )
    .unwrap();
    brief(&e, Some("kling-2.6-pro"), "aerial over an oasis");
    let run = |extra: &[&str]| {
        let p = e.dir.path();
        let mut c = common::bin();
        common::shared_uv(&mut c);
        c.current_dir(p)
            .env("SCRIPTVOX_WORKER_SRC", p.join("worker"))
            .env("SCRIPTVOX_DATA", p.join("data"))
            .env("STUB_AUDIO", p.join("voice.mp3"))
            .env("STUB_MODE", "ok")
            .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(["make", "--brief", "b.json", "--json"])
            .args(extra);
        let o = c.output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let (_, plan) = run(&["--plan"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let (code, v) = run(&["--approve", &id]);
    assert_eq!(code, 0, "{v}");
    assert!(Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file());
    assert_eq!(e.submits(), 1);
    // One job alone: its times are kept, and nothing ran beside it.
    assert_eq!(v["metrics"]["generate"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["metrics"]["generate_overlap_s"], 0.0, "{v}");
    let (code, v) = run(&["--approve", &id]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        e.submits(),
        1,
        "the rerun is the same run: no second submit"
    );
}

/// G201: three plain clip scenes on a network row go out together, and a rerun pays nothing.
#[test]
fn make_sends_plain_clip_jobs_at_once_and_a_rerun_pays_nothing() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let w = common::Env::new(&ff);
    common::copy_dir(&w.dir.path().join("worker"), &e.dir.path().join("worker"));
    std::fs::copy(
        w.dir.path().join("voice.mp3"),
        e.dir.path().join("voice.mp3"),
    )
    .unwrap();
    let g = |p: &str| serde_json::json!({"prompt": p, "model": "kling-2.6-pro"});
    let b = serde_json::json!({"scenes": [
        {"script": "The desert is quiet at dawn.", "generate": g("dunes at dawn")},
        {"script": "Then the oasis comes alive with birds.", "generate": g("birds at an oasis")},
        {"script": "At night the stars come out.", "generate": g("stars over the sand")},
    ]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let run = |extra: &[&str]| {
        let p = e.dir.path();
        let mut c = common::bin();
        common::shared_uv(&mut c);
        c.current_dir(p)
            .env("SCRIPTVOX_WORKER_SRC", p.join("worker"))
            .env("SCRIPTVOX_DATA", p.join("data"))
            .env("STUB_AUDIO", p.join("voice.mp3"))
            .env("STUB_MODE", "ok")
            .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(["make", "--brief", "b.json", "--json"])
            .args(extra);
        let o = c.output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let (_, plan, _) = run(&["--plan"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    e.set(Mode::Slow);
    let (code, v, err) = run(&["--approve", &id]);
    assert_eq!(code, 0, "{v}");
    assert!(
        err.contains("generating 3 scenes, up to 4 at once"),
        "{err}"
    );
    assert_eq!(e.submits(), 3);
    // The proof that the jobs ran together comes from the run itself: times per scene, and the overlap.
    let jobs = v["metrics"]["generate"].as_array().unwrap();
    assert_eq!(jobs.len(), 3, "{v}");
    for (k, j) in jobs.iter().enumerate() {
        assert_eq!(j["scene"], k + 1, "{v}");
        assert_eq!(j["model"], "kling-2.6-pro", "{v}");
        let (at, done) = (
            j["submitted_at"].as_str().unwrap(),
            j["done_at"].as_str().unwrap(),
        );
        // RFC 3339 UTC with milliseconds; the same shape sorts as text.
        assert!(
            at.len() == 24 && at.ends_with('Z') && &at[19..20] == ".",
            "{at}"
        );
        assert!(at <= done && j["seconds"].as_f64().unwrap() >= 0.0, "{j}");
        assert!(
            err.contains(&format!(
                "scene {} with kling-2.6-pro: sent {at}, back {done}",
                k + 1
            )),
            "{err}"
        );
    }
    // Each job holds at least one 150 ms submit and all 3 went out together: at least the first two overlap that long.
    assert!(
        v["metrics"]["generate_overlap_s"].as_f64().unwrap() >= 0.15,
        "{v}"
    );
    let (code, again, _) = run(&["--approve", &id]);
    assert_eq!(code, 0, "{again}");
    assert_eq!(
        e.submits(),
        3,
        "the rerun takes the three clips from the run folder"
    );
    // The rerun of a finished run answers with its result: the times are those of the jobs, not of the rerun.
    assert_eq!(
        again["metrics"]["generate"], v["metrics"]["generate"],
        "{again}"
    );
}

/// `make` of `n` (up to 4) plain clip scenes with the queue at `bases` (a comma list, as a row's `bases`): (exit,
/// result, stderr, plan).
fn make_on(e: &Env, bases: &str, n: usize) -> (i32, Value, String, Value) {
    make_with(e, bases, n, serde_json::json!({}))
}

/// `make_on` with more brief fields in `more`, and past 4 scenes more of them.
fn make_with(e: &Env, bases: &str, n: usize, more: Value) -> (i32, Value, String, Value) {
    let w = common::Env::new(&common::ready().unwrap());
    common::copy_dir(&w.dir.path().join("worker"), &e.dir.path().join("worker"));
    std::fs::copy(
        w.dir.path().join("voice.mp3"),
        e.dir.path().join("voice.mp3"),
    )
    .unwrap();
    let g = |p: &str| serde_json::json!({"prompt": p, "model": "kling-2.6-pro"});
    let scenes = [
        serde_json::json!({"script": "The desert is quiet at dawn.", "generate": g("dunes at dawn")}),
        serde_json::json!({"script": "Then the oasis comes alive with birds.", "generate": g("birds at an oasis")}),
        serde_json::json!({"script": "At night the stars come out.", "generate": g("stars over the sand")}),
        serde_json::json!({"script": "The wind moves the sand again.", "generate": g("wind over dunes")}),
    ];
    let mut scenes = scenes.to_vec();
    for k in scenes.len()..n {
        scenes.push(
            serde_json::json!({"script": format!("Shot {} of the dunes.", k + 1),
            "generate": g(&format!("dunes from the air, shot {}", k + 1))}),
        );
    }
    let mut b = serde_json::json!({"scenes": scenes[..n]});
    for (k, v) in more.as_object().unwrap() {
        b[k] = v.clone();
    }
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let run = |extra: &[&str]| {
        let p = e.dir.path();
        let mut c = common::bin();
        common::shared_uv(&mut c);
        c.current_dir(p)
            .env("SCRIPTVOX_WORKER_SRC", p.join("worker"))
            .env("SCRIPTVOX_DATA", p.join("data"))
            .env("STUB_AUDIO", p.join("voice.mp3"))
            .env("STUB_MODE", "ok")
            .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
            .env("SCRIPTVOX_FAL_BASE", bases)
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(["make", "--brief", "b.json", "--json"])
            .args(extra);
        let o = c.output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let (code, plan, err) = run(&["--plan"]);
    // A plan that stops (a bad brief) is the answer.
    let Some(id) = plan["plan_id"].as_str().map(String::from) else {
        return (code, plan.clone(), err, plan);
    };
    let (code, v, err) = run(&["--approve", &id]);
    (code, v, err, plan)
}

/// One row on two servers (one per card): 4 clip jobs go out together, 2 to each server, and the jobs on the two
/// servers overlap in time. The plan and each job's times name the server.
#[test]
fn make_spreads_clip_jobs_over_the_servers_of_a_row() {
    if common::ready().is_none() {
        return;
    }
    let e = env();
    let two = fake();
    *two.clip.lock().unwrap() = e.fake.clip.lock().unwrap().clone();
    *two.still.lock().unwrap() = e.fake.still.lock().unwrap().clone();
    e.set(Mode::Slow);
    *two.mode.lock().unwrap() = Mode::Slow;
    let (a, b) = (
        format!("http://127.0.0.1:{}", e.fake.port),
        format!("http://127.0.0.1:{}", two.port),
    );
    let (code, v, err, plan) = make_on(&e, &format!("{a},{b}"), 4);
    assert_eq!(code, 0, "{v}\n{err}");
    let words = plan["stages"].to_string();
    assert!(
        words.contains(&format!("jobs at once spread over 2 servers: 1 {a}, 2 {b}")),
        "{plan}"
    );
    assert_eq!(e.submits(), 2, "{err}");
    assert_eq!(two.submits.load(Ordering::SeqCst), 2, "{err}");
    let jobs = v["metrics"]["generate"].as_array().unwrap();
    assert_eq!(jobs.len(), 4, "{v}");
    let on = |n: u64| -> Vec<(String, String)> {
        jobs.iter()
            .filter(|j| j["server"] == n)
            .map(|j| {
                assert_eq!(j["base"], if n == 1 { &a } else { &b }.as_str(), "{j}");
                (
                    j["submitted_at"].as_str().unwrap().to_string(),
                    j["done_at"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    let (one, other) = (on(1), on(2));
    assert_eq!((one.len(), other.len()), (2, 2), "{v}");
    // A job on server 1 and a job on server 2 ran at the same time (the same RFC 3339 shape sorts as text).
    assert!(
        one.iter()
            .any(|x| other.iter().any(|y| x.0 < y.1 && y.0 < x.1)),
        "{v}"
    );
    assert!(err.contains(&format!("on server 2 ({b})")), "{err}");
    assert!(
        v["metrics"]["generate_overlap_s"].as_f64().unwrap() >= 0.15,
        "{v}"
    );
}

/// Brief `parallel` 8: 12 clip jobs over two servers, never more than 8 at once, 8 at once at some time, 6 on each
/// server. The plan and the result give the count.
#[test]
fn make_keeps_parallel_jobs_in_flight_over_two_servers() {
    if common::ready().is_none() {
        return;
    }
    let e = env();
    let two = fake();
    *two.clip.lock().unwrap() = e.fake.clip.lock().unwrap().clone();
    *two.still.lock().unwrap() = e.fake.still.lock().unwrap().clone();
    e.set(Mode::Slow);
    *two.mode.lock().unwrap() = Mode::Slow;
    let bases = format!(
        "http://127.0.0.1:{},http://127.0.0.1:{}",
        e.fake.port, two.port
    );
    let (code, v, err, plan) = make_with(&e, &bases, 12, serde_json::json!({"parallel": 8}));
    assert_eq!(code, 0, "{v}\n{err}");
    assert_eq!(plan["generate_at_once"], 8, "{plan}");
    assert_eq!(v["metrics"]["generate_at_once"], 8, "{v}");
    assert!(
        err.contains("generating 12 scenes, up to 8 at once"),
        "{err}"
    );
    assert_eq!(
        (e.submits(), two.submits.load(Ordering::SeqCst)),
        (6, 6),
        "{err}"
    );
    let jobs = v["metrics"]["generate"].as_array().unwrap();
    assert_eq!(jobs.len(), 12, "{v}");
    // Jobs in flight over time: a start counts +1, an end -1, an end first on the same millisecond (only touching).
    let mut marks: Vec<(String, i32)> = jobs
        .iter()
        .flat_map(|j| {
            [
                (j["submitted_at"].as_str().unwrap().to_string(), 1),
                (j["done_at"].as_str().unwrap().to_string(), -1),
            ]
        })
        .collect();
    marks.sort();
    let (mut now, mut most) = (0, 0);
    for (_, d) in &marks {
        now += d;
        most = most.max(now);
    }
    assert_eq!(most, 8, "{v}");
    // A brief past 32 stops before any call.
    let (code, v, _, _) = make_with(&e, &bases, 2, serde_json::json!({"parallel": 33}));
    assert_eq!(code, 2, "{v}");
}

/// A server of the row that does not answer is skipped with a finding; the other takes every job.
#[test]
fn make_skips_a_server_that_does_not_answer() {
    if common::ready().is_none() {
        return;
    }
    let e = env();
    // Port 9 (discard): nothing listens there. A port freed a moment ago was taken by the fake server of a test
    // running at the same time, and the "down" server answered (CI, 7 Dec 2026).
    let down = "http://127.0.0.1:9".to_string();
    let (code, v, err, _) = make_on(&e, &format!("{down},http://127.0.0.1:{}", e.fake.port), 4);
    assert_eq!(code, 0, "{v}\n{err}");
    assert_eq!(e.submits(), 4, "{err}");
    let f = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "services")
        .unwrap_or_else(|| panic!("{v}"));
    assert!(
        f["detail"]
            .as_str()
            .unwrap()
            .contains(&format!("server 1 ({down}) does not answer")),
        "{f}"
    );
    assert!(v["metrics"]["generate"]
        .as_array()
        .unwrap()
        .iter()
        .all(|j| j["server"] == 2));
    // One scene goes out alone, not in the jobs at once: it too goes to the server that answers.
    let one = env();
    let (code, v, err, _) = make_on(
        &one,
        &format!("{down},http://127.0.0.1:{}", one.fake.port),
        1,
    );
    assert_eq!(code, 0, "{v}\n{err}");
    assert_eq!(one.submits(), 1, "{err}");
}

#[test]
fn a_free_self_hosted_row_is_picked_first_and_needs_no_approval() {
    let e = env();
    brief(&e, None, "aerial over an oasis");
    let mut c = common::bin();
    c.current_dir(e.dir.path())
        .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
        .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
        .env("FAL_KEY", "test-fal-key")
        // A row at the placeholder host cannot run, so it is not picked (`why_not`): this says it is deployed. The
        // service must answer: a row on a service that does not answer is not chosen (docs/specs/reel-gaps.md).
        .env(
            "SCRIPTVOX_FAL_BASE",
            format!("http://127.0.0.1:{}", e.fake.port),
        )
        .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
        .env_remove("CLAUDECODE")
        .args(["make", "--brief", "b.json", "--json", "--plan"]);
    let v: Value = serde_json::from_slice(&c.output().unwrap().stdout).unwrap();
    let gen: Vec<&Value> = v["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["stage"] == "generate")
        .collect();
    assert_eq!(gen[0]["tool"], "video.gen.wan22-ti2v-5b-self", "{v}");
    assert_eq!(v["metrics"]["cost_usd"], 0.0);
    // `generate` on the free row runs with no --approve, and the ledger commits $0.
    let config = e.dir.path().join("gen.toml");
    let rows = std::fs::read_to_string(&config).unwrap().replace(
        "https://gen.example.invalid/scriptvox-gen",
        &format!("http://127.0.0.1:{}", e.fake.port),
    );
    std::fs::write(config, rows).unwrap();
    let mut c = common::bin();
    c.current_dir(e.dir.path())
        .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
        .env(
            "SCRIPTVOX_FAL_BASE",
            format!("http://127.0.0.1:{}", e.fake.port),
        )
        .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
        .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
        .env_remove("CLAUDECODE")
        .args([
            "--local-only",
            "generate",
            "--model",
            "wan22-ti2v-5b-self",
            "--prompt",
            "aerial over an oasis",
            "--json",
        ]);
    let o = c.output().unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    assert_eq!(v["metrics"]["cost_usd"], 0.0);
    assert_eq!(e.submits(), 1);
}

/// A test clip made by FFmpeg from a lavfi source.
fn clip(ff: &str, src: &str, secs: f64) -> Vec<u8> {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("c.mp4");
    let st = std::process::Command::new(ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            src,
            "-t",
            &secs.to_string(),
            "-pix_fmt",
            "yuv420p",
            "-y",
        ])
        .arg(&out)
        .status()
        .unwrap();
    assert!(st.success());
    std::fs::read(out).unwrap()
}

#[test]
fn a_frozen_or_short_clip_fails_the_clip_check_and_is_kept() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    // A still picture for 2 s: too short for 5 s and it never moves.
    *e.fake.clip.lock().unwrap() = clip(&ff, "color=c=teal:size=720x1280:rate=24", 2.0);
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 3, "{v}");
    let gates: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["status"] == "fail")
        .map(|f| f["gate"].as_str().unwrap())
        .collect();
    assert!(
        gates.contains(&"clip_length") && gates.contains(&"clip_motion"),
        "{gates:?}"
    );
    assert!(
        Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file(),
        "the paid clip is kept"
    );
}

#[test]
fn a_speech_row_returns_audio_and_speech_to_text_needs_audio() {
    let e = env();
    let extra = r#"
[[generator]]
name = "tts-test"
gateway = "selfhost"
kind = "tts"
key = "selfhost"
base = "https://example.invalid/q"
t2v = "tts-test/tts"
durations = []
aspects = []
usd_per_s = 0.0
price = "exact"
price_source = "https://example.invalid/card"
price_checked = "2026-11-02"
output = "video.url"
hosts = ["127.0.0.1"]
terms = { commercial = false, attribution_required = false, redistribution = false, note = "test row" }

[[generator]]
name = "stt-test"
gateway = "selfhost"
kind = "stt"
key = "selfhost"
base = "https://example.invalid/q"
t2v = "stt-test/stt"
durations = []
aspects = []
usd_per_s = 0.0
price = "exact"
price_source = "https://example.invalid/card"
price_checked = "2026-11-02"
output = "video.url"
hosts = ["127.0.0.1"]
terms = { commercial = false, attribution_required = false, redistribution = false, note = "test row" }
"#;
    let p = e.dir.path().join("gen.toml");
    let rows = std::fs::read_to_string(&p).unwrap() + extra;
    std::fs::write(&p, rows).unwrap();
    let run = |args: &[&str]| {
        let mut c = common::bin();
        c.current_dir(e.dir.path())
            .env("SCRIPTVOX_GENERATORS", &p)
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
            .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .arg("generate")
            .args(args)
            .arg("--json");
        let o = c.output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let (code, v) = run(&[
        "--model",
        "tts-test",
        "--prompt",
        "مرحبا بكم",
        "--lang",
        "ar",
    ]);
    assert_eq!(code, 0, "{v}");
    assert!(
        v["artifacts"]["audio"].as_str().unwrap().ends_with(".wav"),
        "{v}"
    );
    assert_eq!(
        v["findings"],
        serde_json::json!([]),
        "no clip check on audio"
    );
    let (code, _) = run(&["--model", "stt-test"]);
    assert_eq!(code, 2, "speech to text without --audio is a usage error");

    // A free selfhost job that fails may run again: the same command submits a second time and succeeds.
    *e.fake.mode.lock().unwrap() = Mode::Failed;
    let before = e.fake.submits.load(Ordering::SeqCst);
    let again = [
        "--model",
        "tts-test",
        "--prompt",
        "hello there",
        "--lang",
        "en",
    ];
    let (code, v) = run(&again);
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["error"]["retryable"], true, "{v}");
    *e.fake.mode.lock().unwrap() = Mode::Normal;
    let (code, v) = run(&again);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.fake.submits.load(Ordering::SeqCst), before + 2);
}

#[test]
fn a_first_frame_scene_makes_an_image_then_animates_it() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let w = common::Env::new(&ff);
    common::copy_dir(&w.dir.path().join("worker"), &e.dir.path().join("worker"));
    std::fs::copy(
        w.dir.path().join("voice.mp3"),
        e.dir.path().join("voice.mp3"),
    )
    .unwrap();
    let b = serde_json::json!({"scenes": [
        {"script": "A dhow sails at dawn.", "generate": {"prompt": "the dhow glides right", "first_frame": "a wooden dhow on calm water at dawn"}},
    ]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let p = e.dir.path();
    let mut c = common::bin();
    common::shared_uv(&mut c);
    c.current_dir(p)
        .env("SCRIPTVOX_WORKER_SRC", p.join("worker"))
        .env("SCRIPTVOX_DATA", p.join("data"))
        .env("STUB_AUDIO", p.join("voice.mp3"))
        .env("STUB_MODE", "ok")
        .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
        .env(
            "SCRIPTVOX_FAL_BASE",
            format!("http://127.0.0.1:{}", e.fake.port),
        )
        .env("SCRIPTVOX_CONFIG", p.join("cfg"))
        .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
        .env_remove("FAL_KEY")
        .env_remove("CLAUDECODE")
        .args(["make", "--brief", "b.json", "--json"]);
    let o = c.output().unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or(Value::Null);
    assert_eq!(o.status.code(), Some(0), "{v}");
    // One image, one image to video, then make listens to its video (the test rows include a free STT row).
    assert_eq!(e.submits(), 3, "image, image to video, listen");
    let run = p
        .join(".scriptvox/runs")
        .join(v["run_id"].as_str().unwrap());
    assert!(run.join("scene1_frame.png").is_file() && run.join("scene1.mp4").is_file());
}

#[test]
fn a_music_prompt_is_planned_and_conflicts_are_refused() {
    let e = env();
    let run = |b: Value, selfhost: bool| {
        std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
        let mut c = common::bin();
        c.current_dir(e.dir.path())
            .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
            .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
            .env_remove("SCRIPTVOX_SELFHOST_KEY")
            .env_remove("CLAUDECODE")
            .args(["make", "--brief", "b.json", "--plan", "--json"]);
        if selfhost {
            c.env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key");
        }
        let o = c.output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let (code, v) = run(
        serde_json::json!({"script": "One two three four.", "music_prompt": "calm oud, no vocals"}),
        true,
    );
    assert_eq!(code, 0, "{v}");
    assert!(
        v["stages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["tool"] == "music.gen.acestep-xl-turbo-self"),
        "{v}"
    );
    let (code, _) = run(
        serde_json::json!({"script": "One two.", "music": "calm", "music_prompt": "oud"}),
        true,
    );
    assert_eq!(code, 2, "music and music_prompt together");
    let (code, v) = run(
        serde_json::json!({"script": "One two.", "music_prompt": "oud"}),
        false,
    );
    assert_eq!(code, 10, "{v}");
}

#[test]
fn cancel_stops_an_open_job_and_keeps_one_it_cannot_stop() {
    let f = fake();
    let d = tempfile::tempdir().unwrap();
    let job = |url: Option<String>, done: Option<&str>| {
        serde_json::json!({"generator": "kling-2.6-pro", "request_id": "r1", "status_url": "x", "response_url": "x",
            "cancel_url": url, "est_usd": 0.5, "reservation": 1, "submitted": "t", "done": done})
        .to_string()
    };
    let base = format!("http://127.0.0.1:{}", f.port);
    let p = |n: &str| d.path().join(n);
    std::fs::write(p("a.job.json"), job(Some(format!("{base}/cancel")), None)).unwrap();
    std::fs::write(p("b.job.json"), job(None, None)).unwrap();
    std::fs::write(
        p("c.job.json"),
        job(Some(format!("{base}/cancel")), Some("clip.mp4")),
    )
    .unwrap();
    // security-1: a cancel URL off the queue host gets no key, and its job counts as still running.
    std::fs::write(
        p("d.job.json"),
        job(Some(format!("http://localhost:{}/steal", f.port)), None),
    )
    .unwrap();
    // Safe here: the only reader in this test binary is this test; other tests pass both to child processes.
    unsafe {
        std::env::set_var("FAL_KEY", "test-fal-key");
        std::env::set_var("SCRIPTVOX_FAL_BASE", &base);
    }
    assert_eq!(scriptvox::genjob::cancel_jobs(d.path(), d.path()), (1, 2));
    assert!(
        !p("a.job.json").exists(),
        "a stopped job can be submitted again"
    );
    assert!(p("b.job.json").exists() && p("c.job.json").exists());
    assert!(p("d.job.json").exists(), "a refused cancel keeps its job");
}

/// rows-5: 202 is a request to stop, and the job may still finish. It stays, so nothing is submitted or paid twice.
#[test]
fn a_cancel_that_is_only_requested_keeps_the_job_and_its_reservation() {
    let e = env();
    e.set(Mode::CancelAsked);
    let (_, plan) = e.run(&["--plan"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let (code, v) = e.run(&["--approve", &id, "--detach"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["status"], "running", "cancel needs a live run: {v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let job = e
        .dir
        .path()
        .join(".scriptvox/runs")
        .join(&run)
        .join("clip.job.json");
    let t0 = std::time::Instant::now();
    while !job.is_file() {
        assert!(t0.elapsed().as_secs() < 30, "no job file");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let (_, v) = e.cli(&["cancel", &run]);
    assert_eq!(v["metrics"]["provider_jobs_stopped"], 0, "{v}");
    assert_eq!(v["metrics"]["provider_jobs_running"], 1, "{v}");
    assert!(job.is_file(), "the job may still finish");
    let db = rusqlite::Connection::open(e.dir.path().join(".scriptvox/state.db")).unwrap();
    let status: String = db
        .query_row("SELECT status FROM ledger WHERE run = ?1", [&run], |r| {
            r.get(0)
        })
        .unwrap();
    assert_ne!(status, "released", "the job may still charge");
}

/// security-1, rows-7: the key never goes to a URL off the queue host, from a submit answer or from a job file.
#[test]
fn a_url_off_the_queue_host_gets_no_key() {
    let e = env();
    e.set(Mode::CancelElsewhere);
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 6, "an answer off its host is not trusted: {v}");

    let e = env();
    e.set(Mode::Busy);
    let (code, v) = e.approved(&["--wait-s", "0"]);
    assert_eq!(code, 9, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let job = e
        .dir
        .path()
        .join(".scriptvox/runs")
        .join(&run)
        .join("clip.job.json");
    let mut j: Value = serde_json::from_str(&std::fs::read_to_string(&job).unwrap()).unwrap();
    j["status_url"] = format!("http://localhost:{}/q/requests/r1/status", e.fake.port).into();
    std::fs::write(&job, j.to_string()).unwrap();
    e.set(Mode::Normal);
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 1, "{v}");
    assert!(
        v["error"]["message"]
            .to_string()
            .contains("off the queue host"),
        "{v}"
    );
    assert_eq!(e.submits(), 1, "{v}");
}

/// The result URL was checked against the row's hosts, so its download follows no redirect to an address nobody
/// checked: a 3xx answer is a retryable error, and the job is not bought again.
#[test]
fn a_result_download_follows_no_redirect() {
    let e = env();
    e.set(Mode::Moved);
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 5, "{v}");
    assert!(v["error"]["message"].to_string().contains("302"), "{v}");
    assert_eq!(e.submits(), 1, "{v}");
}

/// rows-1: a failed result fetch, or an answer with no transcript, is never saved, charged or reported as done.
#[test]
fn a_bad_result_is_not_saved_as_the_transcript() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let st = std::process::Command::new(&ff)
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=f=330:d=2", "-y"])
        .arg(e.dir.path().join("talk.wav"))
        .status()
        .unwrap();
    assert!(st.success());
    let run = |args: &[&str]| {
        let o = common::bin()
            .current_dir(e.dir.path())
            .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
            .env("SCRIPTVOX_DATA", e.dir.path().join("data"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let stt = ["generate", "--model", "scribe-fal", "--audio", "talk.wav"];
    let (_, plan) = run(&stt);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let approved = [&stt[..], &["--approve", id.as_str()]].concat();
    for mode in [Mode::JsonError, Mode::NoTranscript] {
        e.set(mode);
        let (code, v) = run(&approved);
        assert_eq!(code, 5, "{v}");
        assert!(v["artifacts"]["transcript"].is_null(), "{v}");
    }
    assert_eq!(e.submits(), 1, "a rerun fetches the same job");
    e.set(Mode::Normal);
    let (code, v) = run(&approved);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 1, "{v}");
}

/// 11 Nov 2026: `generate --seconds 10` on a row of 5 s planned 5 s and said nothing; `snapshot <run id>` of a
/// `generate` run said "is not a video file or a finished run".
#[test]
fn a_shorter_clip_than_asked_is_said_and_snapshot_finds_a_generate_run() {
    if common::ready().is_none() {
        return;
    }
    let e = env();
    // A video longer than a chain makes (docs/specs/chain.md) stops before any plan.
    let (code, v) = e.cli(&[
        "generate",
        "--prompt",
        "a cat walks",
        "--seconds",
        "600",
        "--plan",
    ]);
    assert_eq!(code, 2, "{v}");
    // A sound row gives its own lengths: a shorter one than asked is said.
    let (code, v) = e.cli(&[
        "generate",
        "--model",
        "mmaudio-t2a-self",
        "--prompt",
        "rain",
        "--seconds",
        "600",
        "--plan",
    ]);
    assert_eq!(code, 0, "{v}");
    let warn = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "length")
        .unwrap_or_else(|| panic!("no length finding: {v}"));
    assert_eq!(warn["status"], "warn", "{v}");
    let (code, v) = e.approved(&[]);
    assert_eq!(code, 0, "{v}");
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["gate"] != "length"),
        "{v}"
    );
    let id = v["run_id"].as_str().unwrap();
    let (code, s) = e.cli(&["snapshot", id, "--sheet", "4"]);
    assert_eq!(code, 0, "{s}");
    assert!(
        s["artifacts"]["image"]
            .as_str()
            .unwrap()
            .ends_with("sheet4.png"),
        "{s}"
    );
    let (code, s) = e.cli(&["snapshot", "../../etc", "--sheet", "4"]);
    assert_eq!(code, 2, "{s}");
}

/// A self-hosted speech row answers with the URL of a transcript file. The file is JSON, not media, so the media check
/// does not judge it (11 Nov 2026: the check refused every transcript as "not plain media"). And `--local-only` sends
/// nothing to that row (12 Nov 2026: `analyze --transcript --local-only` sent the sound).
#[test]
fn a_downloaded_transcript_is_read_as_json_and_local_only_sends_nothing() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let st = std::process::Command::new(&ff)
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=f=330:d=2", "-y"])
        .arg(e.dir.path().join("talk.wav"))
        .status()
        .unwrap();
    assert!(st.success());
    let run = |args: &[&str]| {
        let o = common::bin()
            .current_dir(e.dir.path())
            .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
            .env("SCRIPTVOX_DATA", e.dir.path().join("data"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
            .env_remove("FAL_KEY")
            .env_remove("CLAUDECODE")
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let (code, v) = run(&["analyze", "talk.wav", "--transcript", "--local-only"]);
    assert_eq!(code, 10, "{v}");
    assert_eq!(e.submits(), 0, "--local-only sent the sound: {v}");
    let (code, v) = run(&[
        "judge",
        "talk.wav",
        "--local-only",
        "--endpoint",
        "http://192.0.2.1:9/v1",
    ]);
    assert_eq!(code, 10, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--local-only"),
        "{v}"
    );

    e.set(Mode::BadTranscript);
    let (code, v) = run(&["analyze", "talk.wav", "--transcript"]);
    assert_ne!(code, 0, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("not a transcript"),
        "{v}"
    );
    e.set(Mode::Transcript);
    let (code, v) = run(&["analyze", "talk.wav", "--transcript"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["transcript"]["words"], 1, "{v}");
    // A sound file has no shots: the step is a video on it, with `narration` (eval 7 Dec).
    assert!(v["next"][0].as_str().unwrap().contains("narration"), "{v}");
}

/// A runner for real `make` commands against the fake queue, with the stub voice.
fn runner(e: &Env, ff: &str) -> impl Fn(&[&str]) -> (Option<i32>, Value) {
    runner_keyed(e, ff, ("SCRIPTVOX_SELFHOST_KEY", "test-fal-key"))
}

/// The same with a fal key, for the paid rows.
fn paid_runner(e: &Env, ff: &str) -> impl Fn(&[&str]) -> (Option<i32>, Value) {
    runner_keyed(e, ff, ("FAL_KEY", "test-fal-key"))
}

fn runner_keyed(
    e: &Env,
    ff: &str,
    key: (&'static str, &'static str),
) -> impl Fn(&[&str]) -> (Option<i32>, Value) {
    runner_with_processors(e, ff, key, false)
}

fn runner_with_processors(
    e: &Env,
    ff: &str,
    key: (&'static str, &'static str),
    processors: bool,
) -> impl Fn(&[&str]) -> (Option<i32>, Value) {
    let w = common::Env::new(ff);
    common::copy_dir(&w.dir.path().join("worker"), &e.dir.path().join("worker"));
    std::fs::copy(
        w.dir.path().join("voice.mp3"),
        e.dir.path().join("voice.mp3"),
    )
    .unwrap();
    let p = e.dir.path().to_path_buf();
    let port = e.fake.port;
    move |args: &[&str]| {
        let mut c = common::bin();
        if processors {
            c.env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key");
        }
        common::shared_uv(&mut c);
        c.current_dir(&p)
            .env("SCRIPTVOX_WORKER_SRC", p.join("worker"))
            .env("SCRIPTVOX_DATA", p.join("data"))
            .env("STUB_AUDIO", p.join("voice.mp3"))
            .env("STUB_MODE", "ok")
            .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
            .env("SCRIPTVOX_FAL_BASE", format!("http://127.0.0.1:{port}"))
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .env_remove("FAL_KEY")
            .env(key.0, key.1)
            .env_remove("CLAUDECODE")
            .args(args);
        let o = c.output().unwrap();
        (
            o.status.code(),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    }
}

/// G065: brief `takes` makes each generated scene twice, with a sheet; `resume --take` picks the other at no cost.
#[test]
fn takes_are_made_with_a_sheet_and_resume_picks_one_free() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let b = serde_json::json!({"takes": 2, "scenes": [
        {"script": "The desert is quiet at dawn.", "generate": {"prompt": "dunes at dawn", "still": true}},
        {"script": "Then the oasis comes alive with birds.", "generate": {"prompt": "birds at an oasis"}}
    ]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let (code, plan) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{plan}");
    let takes: Vec<&Value> = plan["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["stage"] == "takes")
        .collect();
    assert_eq!(takes.len(), 2, "{plan}");
    assert!(takes[0]["explain"]
        .as_str()
        .unwrap()
        .contains("1 more takes (this run uses take 1), 1 to make"));
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let made = e.submits();
    let list = v["takes"].as_array().unwrap();
    assert_eq!(list.len(), 4, "{v}");
    assert_eq!(list.iter().filter(|t| t["used"] == true).count(), 2, "{v}");
    let sheet = v["artifacts"]["takes_sheet"].as_str().unwrap();
    assert!(
        e.dir.path().join(sheet).is_file() || Path::new(sheet).is_file(),
        "{v}"
    );
    // Take 2 of scene 2: it is in the store, so nothing is made again.
    let id = v["run_id"].as_str().unwrap();
    let (code, r) = scriptvox(&["resume", id, "--take", "2=2", "--wait", "--json"]);
    assert_eq!(code, Some(0), "{r}");
    assert_eq!(e.submits(), made, "{r}");
    let used: Vec<u64> = r["takes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["used"] == true)
        .map(|t| t["take"].as_u64().unwrap())
        .collect();
    assert_eq!(used, vec![1, 2], "{r}");
    // A take the run did not make is refused.
    let (code, r) = scriptvox(&["resume", id, "--take", "2=3", "--json"]);
    assert_eq!(code, Some(2), "{r}");
}

/// Brief `judge_takes`: a fake vision service scores each take; the video uses the best, takes.json keeps the scores
/// and reasons, a plain resume keeps the pick with no new question, and `resume --take` wins over the judge.
#[test]
fn a_vision_judge_picks_the_best_take_and_resume_take_overrides_it() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let cfg = e.dir.path().join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    let b = serde_json::json!({"takes": 2, "judge_takes": true, "tts": "none", "scenes": [
        {"script": "The desert is quiet at dawn.", "generate": {"prompt": "dunes at dawn", "still": true}},
        {"script": "Then the oasis comes alive with birds.", "generate": {"prompt": "birds at an oasis"}}
    ]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    // No vision service: refused before any submit.
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(10), "{v}");
    // Under --local-only a service on the network is not used.
    std::fs::write(cfg.join("vision-url"), "https://vision.example.invalid/v1").unwrap();
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--local-only", "--json"]);
    assert_eq!(code, Some(10), "{v}");
    assert!(
        v["error"].to_string().contains("vision service is at"),
        "{v}"
    );
    assert_eq!(e.submits(), 0, "{v}");
    std::fs::write(
        cfg.join("vision-url"),
        format!("http://127.0.0.1:{}/v1", e.fake.port),
    )
    .unwrap();
    let (code, plan) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{plan}");
    let judge: Vec<&Value> = plan["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["stage"] == "judge")
        .collect();
    assert_eq!(judge.len(), 2, "{plan}");
    assert_eq!(judge[0]["network"], false, "{plan}");
    // Scene 1: take 2 is better by far, no pair. Scene 2: a tie, so take 2 is shown next to take 1 in both orders
    // and wins both (row 15). A thinking part before the JSON is passed over.
    *e.fake.chat_answers.lock().unwrap() = vec![
        r#"{"score": 2, "reason": "a city street, not dunes"}"#.into(),
        r#"I see {sand}. {"score": 9, "reason": "dunes in low morning light"}"#.into(),
        r#"{"score": 7, "reason": "birds by water"}"#.into(),
        r#"{"score": 7, "reason": "birds by water too"}"#.into(),
        r#"{"better": "first", "reason": "take 2 first: sharper birds"}"#.into(),
        r#"{"better": "second", "reason": "take 2 second: sharper birds"}"#.into(),
    ];
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.fake.chats.load(Ordering::SeqCst), 6, "{v}");
    let made = e.submits();
    assert_eq!(made, 4, "each take is made once: {v}");
    let used = |r: &Value| -> Vec<(u64, u64)> {
        r["takes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["used"] == true)
            .map(|t| (t["scene"].as_u64().unwrap(), t["take"].as_u64().unwrap()))
            .collect()
    };
    assert_eq!(used(&v), vec![(1, 2), (2, 2)], "{v}");
    assert_eq!(
        v["takes"][3]["pairs"],
        serde_json::json!([{"against": 1, "result": "won both orders"}]),
        "{v}"
    );
    let t = &v["takes"][1];
    assert_eq!(
        (t["score"].as_u64(), t["reason"].as_str()),
        (Some(9), Some("dunes in low morning light")),
        "{v}"
    );
    let id = v["run_id"].as_str().unwrap();
    // A plain resume keeps the pick: no question, no new take.
    let (code, r) = scriptvox(&["resume", id, "--wait", "--json"]);
    assert_eq!(code, Some(0), "{r}");
    assert_eq!(used(&r), vec![(1, 2), (2, 2)], "{r}");
    assert_eq!(e.fake.chats.load(Ordering::SeqCst), 6, "{r}");
    assert_eq!(e.submits(), made, "{r}");
    // The person picks scene 1 take 1: the judge does not ask again.
    let (code, r) = scriptvox(&["resume", id, "--take", "1=1", "--wait", "--json"]);
    assert_eq!(code, Some(0), "{r}");
    assert_eq!(used(&r), vec![(1, 1), (2, 2)], "{r}");
    assert_eq!(e.fake.chats.load(Ordering::SeqCst), 6, "{r}");
    assert_eq!(e.submits(), made, "{r}");
    // judge_takes with no takes is a usage error.
    std::fs::write(
        e.dir.path().join("c.json"),
        serde_json::json!({"judge_takes": true, "scenes": [{"script": "A kite.", "generate": {"prompt": "a kite"}}]})
            .to_string(),
    )
    .unwrap();
    let (code, v) = scriptvox(&["plan", "--brief", "c.json", "--json"]);
    assert_eq!(code, Some(2), "{v}");
    // Under --local-only a vision service on this machine passes: the stop is the generated scene's, not the vision's.
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--local-only", "--json"]);
    assert_eq!(code, Some(10), "{v}");
    assert!(!v["error"].to_string().contains("vision"), "{v}");
    // The vision service answers no score: each scene keeps take 1 with a warning, and no take is made twice.
    let d = serde_json::json!({"takes": 2, "judge_takes": true, "tts": "none", "scenes": [
        {"script": "A kite over the sea.", "generate": {"prompt": "a kite over the sea", "still": true}},
        {"script": "Then the gulls come.", "generate": {"prompt": "gulls over the sea"}}
    ]});
    std::fs::write(e.dir.path().join("d.json"), d.to_string()).unwrap();
    let before = e.submits();
    let (code, v) = scriptvox(&["make", "--brief", "d.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(used(&v), vec![(1, 1), (2, 1)], "{v}");
    let warned = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["gate"] == "takes" && f["status"] == "warn")
        .count();
    assert_eq!(warned, 2, "{v}");
    assert_eq!(e.submits(), before + 4, "{v}");
}

/// G065 on a paid row: the plan prices every take, and a cap below that total stops the run with no submit.
#[test]
fn paid_takes_are_all_in_the_plan_and_the_cap_holds_them() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let b = serde_json::json!({"takes": 2, "scenes": [{"script": "A kite over the sea.",
        "generate": {"prompt": "a kite", "model": "kling-2.6-pro", "seconds": 5}}]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let (code, plan) = scriptvox(&["make", "--brief", "b.json", "--json", "--plan"]);
    assert_eq!(code, Some(0), "{plan}");
    assert_eq!(plan["needs_input"][0]["kind"], "approval", "{plan}");
    let stage = |name: &str| -> f64 {
        plan["stages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["stage"] == name)
            .map(|s| s["cost_usd"].as_f64().unwrap())
            .sum()
    };
    // The second take costs as much as the first.
    assert!(stage("generate") > 0.0, "{plan}");
    assert!((stage("takes") - stage("generate")).abs() < 1e-9, "{plan}");
    let total = plan["metrics"]["cost_usd"].as_f64().unwrap();
    assert!(total >= stage("generate") * 2.0 - 1e-9, "{plan}");
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let cap = format!("{:.2}", stage("generate") * 1.5);
    let (code, v) = scriptvox(&[
        "make",
        "--brief",
        "b.json",
        "--json",
        "--approve",
        &id,
        "--max-spend",
        &cap,
    ]);
    assert_eq!(code, Some(4), "{v}");
    assert_eq!(e.submits(), 0, "the cap holds both takes: {v}");
}

/// `serve` on a paid fake row: an edit that costs money comes back as 402 with its plan and no submit; a plan id the
/// server does not hold is refused; the held one, approved once, runs.
#[test]
fn serve_holds_a_paid_change_until_its_own_plan_is_approved() {
    use std::io::{BufRead, Read, Write};
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let p = e.dir.path().to_path_buf();
    std::fs::write(
        p.join("b.json"),
        r#"{"scenes": [{"script": "A kite over the sea. The wind is calm.", "generate": {"prompt": "a kite", "model": "kling-2.6-pro", "seconds": 5}}]}"#,
    )
    .unwrap();
    let (_, plan) = scriptvox(&["make", "--brief", "b.json", "--json", "--plan"]);
    let first = plan["plan_id"].as_str().unwrap().to_string();
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json", "--approve", &first]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 1, "{v}");
    let id = v["run_id"].as_str().unwrap().to_string();
    let mut c = common::std_bin();
    c.current_dir(&p)
        .env("SCRIPTVOX_WORKER_SRC", p.join("worker"))
        .env("SCRIPTVOX_DATA", p.join("data"))
        .env("STUB_AUDIO", p.join("voice.mp3"))
        .env("STUB_MODE", "ok")
        .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
        .env(
            "SCRIPTVOX_FAL_BASE",
            format!("http://127.0.0.1:{}", e.fake.port),
        )
        .env("SCRIPTVOX_CONFIG", p.join("cfg"))
        .env("FAL_KEY", "test-fal-key")
        .env("SCRIPTVOX_FFMPEG", &ff)
        .args(["serve", "--port", "0"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    if let Some(h) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        c.env(
            "UV_CACHE_DIR",
            std::env::var_os("UV_CACHE_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| h.join(".cache/uv")),
        );
        c.env(
            "UV_PYTHON_INSTALL_DIR",
            std::env::var_os("UV_PYTHON_INSTALL_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| h.join(".local/share/uv/python")),
        );
    }
    // Killed when the test ends, also on a failed assert: a server left behind holds the shared build lock.
    struct Kill(std::process::Child);
    impl Drop for Kill {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Kill(c.spawn().unwrap());
    let mut line = String::new();
    std::io::BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let s: Value = serde_json::from_str(&line).unwrap();
    let port = s["port"].as_u64().unwrap();
    let token = s["url"]
        .as_str()
        .unwrap()
        .rsplit_once("#t=")
        .unwrap()
        .1
        .to_string();
    let post = |path: &str, body: &str| -> (u16, Value) {
        let mut t = std::net::TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
        write!(t, "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut out = String::new();
        let _ = t.read_to_string(&mut out);
        let code = out
            .split(' ')
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0);
        let body = out.split_once("\r\n\r\n").map_or("", |x| x.1);
        (code, serde_json::from_str(body).unwrap_or(Value::Null))
    };
    // A new prompt for the shot: a new paid clip, through the same edit an agent gives `scriptvox timeline`.
    let edit = serde_json::json!({"prompt": {"1": "a red kite at dusk"}});
    let (code, v) = post(&format!("/v1/runs/{id}/timeline"), &edit.to_string());
    assert_eq!(code, 402, "{v}");
    let plan = v["plan_id"].as_str().unwrap().to_string();
    assert_eq!(e.submits(), 1, "nothing paid before the approve: {v}");
    assert_eq!(post("/v1/plans/p_0000000000000000/approve", "{}").0, 404);
    let (code, v) = post(&format!("/v1/plans/{plan}/approve"), "{}");
    assert!(code == 200 || code == 202, "{code} {v}");
    // Once only.
    assert_eq!(post(&format!("/v1/plans/{plan}/approve"), "{}").0, 404);
    let t0 = std::time::Instant::now();
    while e.submits() < 2 && t0.elapsed().as_secs() < 60 {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert_eq!(e.submits(), 2, "the approved change ran: {v}");
    // The HTTP API: a paid brief through `POST /v1/runs` and `POST /v1/tools/make` waits for a spend token.
    let token_of = |scopes: &str| -> String {
        let out = common::std_bin()
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .args(["serve", "token", "add", "--scope", scopes, "--json"])
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v["token"].as_str().unwrap().to_string()
    };
    let (rw, spend) = (token_of("read,write"), token_of("spend"));
    let post_as = |tok: &str, path: &str, body: &str| -> (u16, Value) {
        let mut t = std::net::TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
        write!(t, "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {tok}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut out = String::new();
        let _ = t.read_to_string(&mut out);
        let code = out
            .split(' ')
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0);
        let body = out.split_once("\r\n\r\n").map_or("", |x| x.1);
        (code, serde_json::from_str(body).unwrap_or(Value::Null))
    };
    let brief = |prompt: &str| {
        serde_json::json!({"scenes": [{"script": "A kite over the sea. The wind is calm.",
            "generate": {"prompt": prompt, "model": "kling-2.6-pro", "seconds": 5}}]})
    };
    let (code, v) = post_as(&rw, "/v1/runs", &brief("a blue kite").to_string());
    assert_eq!(code, 402, "{v}");
    let plan = v["plan_id"].as_str().unwrap().to_string();
    assert_eq!(e.submits(), 2, "nothing paid before the approve: {v}");
    let approve = format!("/v1/plans/{plan}/approve");
    assert_eq!(post_as(&rw, &approve, "{}").0, 403);
    let (code, v) = post_as(&spend, &approve, "{}");
    assert!(
        code == 200 || code == 202,
        "the plan stayed held: {code} {v}"
    );
    assert_eq!(post_as(&spend, &approve, "{}").0, 404);
    let t0 = std::time::Instant::now();
    while e.submits() < 3 && t0.elapsed().as_secs() < 60 {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert_eq!(e.submits(), 3, "the approved run ran: {v}");
    std::fs::write(p.join("b3.json"), brief("a green kite").to_string()).unwrap();
    let (code, v) = post_as(&rw, "/v1/tools/make", r#"{"brief": "b3.json"}"#);
    assert_eq!(code, 402, "{v}");
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(e.submits(), 3, "{v}");
    // A paid edit through `POST /v1/tools/timeline` and through the chat (a free text row on the fake): held as
    // 402 with its plan, nothing submitted. `timeline` goes to the background, so the server plans it first.
    let (code, v) = scriptvox(&["wait", &format!("{id}.1"), "--timeout", "60", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let (code, v) = post_as(
        &rw,
        "/v1/tools/timeline",
        &serde_json::json!({"run": id, "prompt": ["1=a kite at dawn"]}).to_string(),
    );
    assert_eq!(code, 402, "{v}");
    let base = format!("http://127.0.0.1:{}", e.fake.port);
    let (code, v) = scriptvox(&[
        "connect",
        "local",
        "--url",
        &base,
        "--text",
        "--model",
        "fake-model",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    *e.fake.chat_answers.lock().unwrap() = vec![serde_json::json!({"tool": "timeline",
        "args": {"run": id, "prompt": ["1=a kite at noon"]}})
    .to_string()];
    let (code, v) = post_as(
        &rw,
        "/v1/chat",
        r#"{"message": "Make the kite shot at noon."}"#,
    );
    assert_eq!(code, 200, "{v}");
    // A write from the chat is only proposed; nothing runs until the person's Run sends its confirm id.
    assert_eq!(v["proposed"]["tool"], "timeline", "{v}");
    assert_eq!(e.submits(), 3, "nothing from a proposal: {v}");
    let confirm = v["proposed"]["confirm"].as_str().unwrap().to_string();
    let (code, v) = post_as(
        &rw,
        "/v1/chat",
        &serde_json::json!({"confirm": confirm}).to_string(),
    );
    assert_eq!(code, 200, "{v}");
    let held = v["held"]["plan_id"].as_str().unwrap().to_string();
    assert!(held.starts_with("p_"), "{v}");
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(e.submits(), 3, "nothing paid from the chat: {v}");
    // The page's Approve button: the same approve route, with the spend scope.
    assert_eq!(
        post_as(&rw, &format!("/v1/plans/{held}/approve"), "{}").0,
        403
    );
}

#[test]
fn a_character_is_made_once_and_every_scene_starts_from_it() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path().to_path_buf();
    let brief = |look: &str| {
        let b = serde_json::json!({"look": look, "character": {"prompt": "a woman with red hair"}, "scenes": [
            {"script": "She walks through a market.", "generate": {"prompt": "the same woman in a market", "still": true}},
            {"script": "She reads a plan.", "generate": {"prompt": "the same woman reads a plan"}},
            {"script": "The city wakes.", "generate": {"prompt": "a skyline", "still": true, "character": false}}
        ]});
        std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    };
    brief("warm");
    // Real runs 4 Dec: reading hides the face, so the plan asks for the face toward the camera in that scene only.
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let face: Vec<&Value> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["gate"] == "character_face")
        .collect();
    assert_eq!(face.len(), 1, "{v}");
    assert!(
        face[0]["detail"]
            .as_str()
            .unwrap()
            .starts_with("scene 2: \"reads\""),
        "{v}"
    );
    assert!(face[0]["fix"]
        .as_str()
        .unwrap()
        .contains("face toward the camera"));
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    // The picture, a still, a first frame and its clip, a still without the character, the listen.
    assert_eq!(e.submits(), 6, "{v}");
    assert_eq!(
        e.fake.with_refs.load(Ordering::SeqCst),
        2,
        "the still and the first frame"
    );
    // A picture with the character leads with who it is (3 Dec 2026: a still that opened with the scene drifted from
    // the face); a picture without the character keeps its own words.
    let seen = e.fake.prompts_refs.lock().unwrap().clone();
    let lead = "The same person as in the reference picture, same face, hair and eyes: a woman with red hair. ";
    let with: Vec<&String> = seen
        .iter()
        .filter(|s| s.1.is_array())
        .map(|s| &s.0)
        .collect();
    assert_eq!(with.len(), 2, "{seen:?}");
    assert!(with.iter().all(|p| p.starts_with(lead)), "{seen:?}");
    assert!(with[0].ends_with("the same woman in a market"), "{seen:?}");
    assert!(
        seen.iter().any(|s| s.0.starts_with("a skyline")),
        "{seen:?}"
    );
    // Another look: nothing new.
    brief("mono");
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 6, "{v}");
    assert_eq!(v["metrics"]["reused_scenes"], 3, "{v}");
    // A new character makes new pictures.
    let b = std::fs::read_to_string(p.join("b.json"))
        .unwrap()
        .replace("red hair", "grey hair");
    std::fs::write(p.join("b.json"), b).unwrap();
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 10, "picture, still, frame, clip: {v}");
    // A reference picture through `generate`, on the image row's own endpoint.
    let refs = e.fake.with_refs.load(Ordering::SeqCst);
    let (code, v) = scriptvox(&[
        "generate",
        "--model",
        "flux2-klein-4b-self",
        "--prompt",
        "the same woman",
        "--image",
        "still-src.png",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.fake.with_refs.load(Ordering::SeqCst), refs + 1, "{v}");
    // An empty one is refused at once.
    std::fs::write(
        p.join("b.json"),
        r#"{"script": "x", "character": {"prompt": " "}}"#,
    )
    .unwrap();
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(2), "{v}");
}

#[test]
fn two_characters_are_made_once_each_and_a_scene_starts_from_who_is_in_it() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path().to_path_buf();
    let b = serde_json::json!({"characters": [
            {"name": "Sara", "prompt": "a woman with red hair"},
            {"name": "Omar", "prompt": "a man with a grey beard"}
        ], "scenes": [
            {"script": "She walks.", "generate": {"prompt": "the woman walks", "still": true, "who": ["Sara"]}},
            {"script": "They talk.", "generate": {"prompt": "the woman and the man talk", "still": true}},
            {"script": "The sea rolls.", "generate": {"prompt": "the sea", "still": true, "character": false}}
    ]});
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    // Two pictures, three stills, the listen. Sara's picture is asked for once, though two scenes need it.
    assert_eq!(e.submits(), 6, "{v}");
    assert_eq!(e.fake.with_refs.load(Ordering::SeqCst), 2, "{v}");
    // Five in one picture, with no `who`, stop at plan: the row takes 4.
    let five: Vec<Value> = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|n| serde_json::json!({"name": n, "prompt": n}))
        .collect();
    let big = serde_json::json!({"characters": five, "scenes": [
        {"script": "All five.", "generate": {"prompt": "p", "still": true}}]});
    std::fs::write(p.join("b.json"), big.to_string()).unwrap();
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(2), "{v}");
    // A name that is not in the list, and a list with no names, stop at plan.
    let bad = serde_json::json!({"characters": [{"name": "Sara", "prompt": "x"}], "scenes": [
        {"script": "She walks.", "generate": {"prompt": "p", "still": true, "who": ["Omar"]}}]});
    std::fs::write(p.join("b.json"), bad.to_string()).unwrap();
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(2), "{v}");
    std::fs::write(
        p.join("b.json"),
        r#"{"script": "x", "characters": [{"prompt": "a"}]}"#,
    )
    .unwrap();
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(2), "{v}");
}

/// G207: `views: 3` makes the side, back and three quarters views from the reference (one priced stage each), a
/// sheet of the four, and every still gets all four pictures as references. A rerun makes nothing again.
#[test]
fn character_views_are_made_once_and_every_still_gets_all_of_them() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path().to_path_buf();
    let b = serde_json::json!({"character": {"prompt": "a woman with red hair", "views": 3}, "scenes": [
        {"script": "She walks through a market.", "generate": {"prompt": "the woman in a market", "still": true}},
        {"script": "She turns away.", "generate": {"prompt": "the woman from behind", "still": true}}
    ]});
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    let (code, plan) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{plan}");
    let views: Vec<&Value> = plan["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["stage"] == "character_view")
        .collect();
    assert_eq!(views.len(), 3, "{plan}");
    assert!(
        views[1]["explain"].as_str().unwrap().contains("back"),
        "{plan}"
    );
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    // The picture, 3 views, 2 stills, the listen.
    assert_eq!(e.submits(), 7, "{v}");
    // Each view sends the reference (3), each still the reference and 3 views (8).
    assert_eq!(e.fake.refs_sent.load(Ordering::SeqCst), 11, "{v}");
    let sheet = v["artifacts"]["character_views"].as_str().unwrap();
    assert!(Path::new(sheet).is_file(), "{v}");
    // Again: all from the store, and the plan says so.
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 7, "nothing new: {v}");
    // A new still of the same person: the plan says the views are made, and only the still is sent (with 4 pictures).
    let b = std::fs::read_to_string(p.join("b.json"))
        .unwrap()
        .replace("in a market", "on a bridge");
    std::fs::write(p.join("b.json"), b).unwrap();
    let (code, plan) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{plan}");
    let made = plan["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            s["stage"] == "character_view"
                && s["explain"].as_str().unwrap().contains("already made")
        })
        .count();
    assert_eq!(made, 3, "{plan}");
    let refs = e.fake.refs_sent.load(Ordering::SeqCst);
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.fake.refs_sent.load(Ordering::SeqCst), refs + 4, "{v}");
    // Views and a second person over 4 references in one picture stop at plan; so does views 4.
    let two = serde_json::json!({"characters": [
            {"name": "Sara", "prompt": "a woman", "views": 3}, {"name": "Omar", "prompt": "a man"}],
        "scenes": [{"script": "They talk.", "generate": {"prompt": "p", "still": true}}]});
    std::fs::write(p.join("b.json"), two.to_string()).unwrap();
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(2), "{v}");
    let four = serde_json::json!({"character": {"prompt": "a woman", "views": 4},
        "scenes": [{"script": "x", "generate": {"prompt": "p", "still": true}}]});
    std::fs::write(p.join("b.json"), four.to_string()).unwrap();
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(2), "{v}");
    // A list of angle names, twice, an empty list and an unknown name stop at plan.
    for bad in [
        serde_json::json!(["back", "back"]),
        serde_json::json!([]),
        serde_json::json!(["sideways"]),
    ] {
        let b = serde_json::json!({"character": {"prompt": "a robot", "views": bad},
            "scenes": [{"script": "x", "generate": {"prompt": "p", "still": true}}]});
        std::fs::write(p.join("b.json"), b.to_string()).unwrap();
        let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
        assert_eq!(code, Some(2), "{bad}: {v}");
    }
}

/// G207: all 9 named angles. One stage and one call each, a sheet of 10, and the still gets the reference and the
/// first 3 views only (a picture takes at most 4 references).
#[test]
fn nine_named_views_make_a_sheet_and_the_still_gets_the_first_three() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path().to_path_buf();
    let all = [
        "front",
        "three_quarters_left",
        "three_quarters_right",
        "profile_left",
        "profile_right",
        "back",
        "from_above",
        "from_below",
        "close_up",
    ];
    let b = serde_json::json!({"character": {"prompt": "a small robot", "views": all}, "scenes": [
        {"script": "It rolls.", "generate": {"prompt": "the robot in a garden", "still": true}}]});
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    let (code, plan) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{plan}");
    let explain: Vec<String> = plan["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["stage"] == "character_view")
        .map(|s| s["explain"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(explain.len(), 9, "{plan}");
    assert!(explain[3].contains("profile left"), "{plan}");
    assert!(explain[8].contains("close up"), "{plan}");
    assert!(
        explain[5].contains("back: one still from the profile left view"),
        "{plan}"
    );
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    // The picture, 9 views, the still, the listen.
    assert_eq!(e.submits(), 12, "{v}");
    // Each view sends one picture (9: back its profile, made first, the others the reference), the still the
    // reference and 3 views (4).
    assert_eq!(e.fake.refs_sent.load(Ordering::SeqCst), 13, "{v}");
    let sheet = v["artifacts"]["character_views"].as_str().unwrap();
    assert!(Path::new(sheet).is_file(), "{v}");
    // A new scene with the same character: the plan and make agree on the keys of the chained views, all made.
    let b = serde_json::json!({"character": {"prompt": "a small robot", "views": all}, "scenes": [
        {"script": "It rolls.", "generate": {"prompt": "the robot on a beach", "still": true}}]});
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    let (code, plan) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{plan}");
    let made = plan["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["stage"] == "character_view")
        .filter(|s| s["explain"].as_str().unwrap().contains("already made"))
        .count();
    assert_eq!(made, 9, "{plan}");
}

/// Back is made from the profile view in place of the character's picture, and the profile is made first, even when
/// the list puts back first.
#[test]
fn back_is_made_from_the_profile_view() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path().to_path_buf();
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=64x64",
        ])
        .args(["-frames:v", "1"])
        .arg(p.join("hero.png"))
        .status()
        .unwrap();
    assert!(st.success());
    let b = serde_json::json!({"character": {"file": "hero.png", "prompt": "a small robot",
        "views": ["back", "profile_left"]}, "scenes": [
        {"script": "It rolls.", "generate": {"prompt": "the robot in a garden", "still": true}}]});
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let seen = e.fake.prompts_refs.lock().unwrap().clone();
    let side = seen
        .iter()
        .position(|s| s.0.starts_with("Strict side view"))
        .unwrap();
    let back = seen
        .iter()
        .position(|s| s.0.starts_with("Rear view"))
        .unwrap();
    assert!(side < back, "{seen:?}");
    // The profile gets the file; back gets one picture, not the file: the profile the row made.
    let file = &seen[side].1[0];
    assert_eq!(seen[back].1.as_array().unwrap().len(), 1, "{seen:?}");
    assert_ne!(&seen[back].1[0], file);
}

#[test]
fn a_made_clip_comes_back_free_and_its_terms_still_count() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path().to_path_buf();
    let brief = |look: &str| {
        let b = serde_json::json!({"look": look, "scenes": [
            {"script": "A dhow sails at dawn.", "generate": {"prompt": "the dhow glides right", "first_frame": "a dhow"}}
        ]});
        std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    };
    brief("warm");
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let first = e.submits();
    // Another look, the same shot and sound: no image, no clip job and no second listen.
    brief("mono");
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert!(v.to_string().contains("already made"), "{v}");
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["reused_scenes"], 1, "{v}");
    assert_eq!(e.submits(), first, "no new job");
    let id = v["run_id"].as_str().unwrap().to_string();
    let (code, x) = scriptvox(&["export", &id, "--json"]);
    assert_eq!(code, Some(0), "{x}");
    let meta = std::fs::read_to_string(x["artifacts"]["metadata"].as_str().unwrap()).unwrap();
    assert!(
        meta.contains("\"generator\""),
        "a reused clip keeps its terms: {meta}"
    );
}

#[test]
fn a_lipsync_row_takes_video_and_voice_on_the_queue() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let p = e.dir.path();
    let make = |args: &[&str], name: &str| {
        let st = std::process::Command::new(&ff)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .args(args)
            .arg(p.join(name))
            .status()
            .unwrap();
        assert!(st.success());
    };
    make(&["testsrc2=size=360x640:rate=25", "-t", "2"], "v.mp4");
    make(&["sine=frequency=300", "-t", "2"], "voice.wav");
    let run = |extra: &[&str]| {
        let mut c = common::bin();
        let o = c
            .current_dir(p)
            .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(["generate", "--model", "latentsync-16-self", "--json"])
            .args(extra)
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let (code, v) = run(&["--video", "v.mp4"]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--video and --audio"),
        "{v}"
    );
    let (code, v) = run(&["--video", "v.mp4", "--audio", "voice.wav"]);
    assert_eq!(code, 0, "{v}");
    assert!(
        Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file(),
        "{v}"
    );
    assert_eq!(e.submits(), 1);
    assert_eq!(v["terms"]["commercial"], false, "{v}");
}

/// A swap row puts the face of --image into a filmed clip: it asks whose face it is (exit 10) before any call, in
/// --plan too, and the result records the consent kind (docs/specs/wan-animate-replace.md).
#[test]
fn a_swap_row_asks_whose_face_before_any_call_and_records_it() {
    asks_whose_face("wan22-animate-14b-self");
}

/// A motion row puts the face of --image into a clip too (the character moves like the person in --video): the same
/// rule, the same code.
#[test]
fn a_motion_row_asks_whose_face_before_any_call_and_records_it() {
    asks_whose_face("wan22-animate-14b-motion-self");
}

fn asks_whose_face(row: &str) {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let p = e.dir.path();
    let make = |args: &[&str], name: &str| {
        let st = std::process::Command::new(&ff)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .args(args)
            .arg(p.join(name))
            .status()
            .unwrap();
        assert!(st.success());
    };
    make(&["testsrc2=size=360x640:rate=25", "-t", "2"], "v.mp4");
    make(&["testsrc2=size=256x256", "-frames:v", "1"], "who.png");
    std::fs::write(p.join("proof.txt"), "signed consent").unwrap();
    let run = |extra: &[&str]| {
        let o = common::bin()
            .current_dir(p)
            .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(["generate", "--model", row])
            .args(["--video", "v.mp4", "--image", "who.png", "--json"])
            .args(extra)
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    for extra in [&[][..], &["--plan"][..]] {
        let (code, v) = run(extra);
        assert_eq!(code, 10, "{v}");
        let fix = v["error"]["fix"].as_str().unwrap();
        assert!(
            fix.contains("--own") && fix.contains("--consent <file>"),
            "{v}"
        );
        assert_eq!(v["needs_input"][0]["field"], "consent", "{v}");
    }
    let (code, v) = run(&["--generated"]);
    assert_eq!(code, 2, "not made by a run here: {v}");
    assert_eq!(e.submits(), 0, "nothing sent without consent");
    // `providers test` sends its own test pattern, which has no face.
    let (code, v) = e.cli(&["providers", "test", row, "--plan"]);
    assert_ne!(code, 10, "{v}");
    assert_eq!(v["consent"]["kind"], "test_pattern", "{v}");

    let (code, v) = run(&["--plan", "--own"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["consent"]["kind"], "own", "{v}");
    let (code, v) = run(&["--consent", "proof.txt"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["consent"]["kind"], "consent", "{v}");
    assert_eq!(v["consent"]["proof_sha256"].as_str().unwrap().len(), 64);
    assert!(
        Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file(),
        "{v}"
    );
    assert_eq!(e.submits(), 1);
}

/// Rows not priced by time, on a fake queue: the plan shows the price, approval is asked, the cap holds, and no path
/// with no plan reaches them.
#[test]
fn image_and_transcript_rows_are_priced_and_need_approval() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let st = std::process::Command::new(&ff)
        .args(["-v", "error", "-f", "lavfi", "-i", "sine=f=330:d=120"])
        .arg(e.dir.path().join("talk.wav"))
        .status()
        .unwrap();
    assert!(st.success());
    let run = |args: &[&str]| {
        let mut c = common::bin();
        let o = c
            .current_dir(e.dir.path())
            .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
            .env("SCRIPTVOX_DATA", e.dir.path().join("data"))
            .env("SCRIPTVOX_FFMPEG", &ff)
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let submits = || e.fake.submits.load(Ordering::SeqCst);

    let image = [
        "generate",
        "--model",
        "flux-pro-ultra-fal",
        "--prompt",
        "a kite",
    ];
    let (code, v) = run(&image);
    assert_eq!(code, 4, "{v}");
    assert_eq!(v["metrics"]["cost_usd"], 0.06, "{v}");
    assert!(
        v["stages"][0]["explain"]
            .as_str()
            .unwrap()
            .contains("one image at $0.06 an image"),
        "{v}"
    );
    assert_eq!(submits(), 0);
    let id = v["plan_id"].as_str().unwrap().to_string();
    let (code, v) = run(&[&image[..], &["--approve", &id]].concat());
    assert_eq!(code, 0, "{v}");
    assert!(
        v["artifacts"]["image"].as_str().unwrap().ends_with(".png"),
        "{v}"
    );
    assert_eq!(v["metrics"]["cost_usd"], 0.06, "{v}");
    assert_eq!(submits(), 1);

    let stt = ["generate", "--model", "scribe-fal", "--audio", "talk.wav"];
    let (code, v) = run(&stt);
    assert_eq!(code, 4, "{v}");
    assert_eq!(
        v["metrics"]["cost_usd"], 0.06,
        "120 s at $0.03 a minute: {v}"
    );
    let id = v["plan_id"].as_str().unwrap().to_string();
    // The cap holds although the request does not show the length.
    let (code, v) = run(&[&stt[..], &["--approve", &id, "--max-spend", "0.01"]].concat());
    assert_ne!(code, 0, "{v}");
    assert_eq!(submits(), 1, "no submit over the cap: {v}");
    let (code, v) = run(&[&stt[..], &["--approve", &id]].concat());
    assert_eq!(code, 0, "{v}");
    assert_eq!(submits(), 2);
    let doc: Value = serde_json::from_str(
        &std::fs::read_to_string(v["artifacts"]["transcript"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(doc["text"], "hello there", "the result is the file: {doc}");

    // G141: with only a fal key, `analyze --transcript` asks to approve the paid row's price for this audio first.
    let (code, v) = run(&["analyze", "talk.wav", "--transcript"]);
    assert_eq!(code, 4, "{v}");
    assert_eq!(v["status"], "approval_needed", "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("$0.06"),
        "{v}"
    );
    assert_eq!(submits(), 2, "{v}");
    let id = v["plan_id"].as_str().unwrap().to_string();
    let (code, v) = run(&["analyze", "talk.wav", "--transcript", "--approve", &id]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(submits(), 3);
    assert_eq!(
        v["transcript"]["words"], 1,
        "the spacing entries are not words: {v}"
    );
    let (code, v) = run(&["analyze", "talk.wav", "--transcript", "--approve", &id]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(submits(), 3, "a rerun reads the same job");
    // G020: speakers through the same paid row, its own job (diarize on), the speaker named S1.
    let (code, v) = run(&["analyze", "talk.wav", "--transcript", "--speakers"]);
    assert_eq!(code, 4, "{v}");
    let id = v["plan_id"].as_str().unwrap().to_string();
    let (code, v) = run(&[
        "analyze",
        "talk.wav",
        "--transcript",
        "--speakers",
        "--approve",
        &id,
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(submits(), 4);
    assert_eq!(v["transcript"]["sentences"][0]["speaker"], "S1", "{v}");
    let heard = v["transcript"]["file"].as_str().unwrap().to_string();
    // `edit --captions` takes the same route: approval first, nothing sent.
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x240:rate=25",
            "-i",
            "talk.wav",
        ])
        .args([
            "-t",
            "6",
            "-pix_fmt",
            "yuv420p",
            "-shortest",
            "-y",
            "talk.mp4",
        ])
        .current_dir(e.dir.path())
        .status()
        .unwrap();
    assert!(st.success());
    // edit-layout.md: the file `analyze --speakers` names is what `edit --layout --speakers` and `--captions-file` take.
    let (code, v) = run(&[
        "edit",
        "talk.mp4",
        "--layout",
        "stack",
        "--speakers",
        &heard,
        "--out",
        "pod.mp4",
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["speakers"][0]["speaker"], "S1", "{v}");
    let (code, v) = run(&[
        "edit",
        "pod.mp4",
        "--captions-file",
        &heard,
        "--out",
        "cap.mp4",
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(submits(), 4, "no speech to text call for either");
    let (code, v) = run(&["edit", "talk.mp4", "--captions", "karaoke"]);
    assert_eq!(code, 4, "{v}");
    assert!(v["plan_id"].as_str().is_some(), "{v}");
    assert_eq!(submits(), 4);

    // A paid first frame is on the bill. A free image row with a key goes first, and then costs nothing.
    std::fs::write(
        e.dir.path().join("b.json"),
        r#"{"lang": "en", "tts": "edge", "scenes": [{"script": "The sea is calm today.",
            "generate": {"prompt": "a calm sea", "first_frame": "a sea at dawn", "model": "kling-2.6-pro", "seconds": 5}}]}"#,
    )
    .unwrap();
    let (code, v) = run(&["plan", "--brief", "b.json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        v["metrics"]["cost_usd"], 0.38,
        "clip 0.35 + frame 0.03: {v}"
    );
    assert_eq!(submits(), 4, "{v}");
}

/// A built-in selfhost row still points at the `.invalid` placeholder: the plan says whose service it is, and a run
/// asks for the deploy step, not for a key that cannot help (audit H1). No network: the check comes first.
#[test]
fn a_placeholder_selfhost_row_asks_for_the_deploy_step() {
    let t = tempfile::tempdir().unwrap();
    let run = |plan: bool| {
        let mut c = common::bin();
        c.current_dir(t.path())
            .env("SCRIPTVOX_CONFIG", t.path().join("cfg"))
            .env("SCRIPTVOX_SELFHOST_KEY", "test-not-a-key")
            .env_remove("SCRIPTVOX_FAL_BASE")
            .env_remove("SCRIPTVOX_GENERATORS")
            .args([
                "generate",
                "--model",
                "wan22-ti2v-5b-self",
                "--prompt",
                "a kite",
                "--json",
            ]);
        if plan {
            c.arg("--plan");
        }
        let o = c.output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let (code, v) = run(true);
    assert_eq!(code, 0, "{v}");
    let explain = v["stages"][0]["explain"].as_str().unwrap();
    assert!(
        explain.contains("your own GPU service") && explain.contains("not deployed yet"),
        "{v}"
    );
    let (code, v) = run(false);
    assert_eq!(code, 10, "{v}");
    assert_eq!(v["status"], "needs_input", "{v}");
    let fix = v["error"]["fix"].as_str().unwrap();
    assert!(
        fix.contains("services/gen") && fix.contains("generators.toml"),
        "{v}"
    );
}

/// Brief `cutaways` (G027): a generated clip and a file over a base video, in one plan and one approval.
#[test]
fn cutaways_are_one_plan_and_a_rerun_pays_nothing() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let p = e.dir.path();
    let st = std::process::Command::new(&ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=360x640:rate=30",
            "-f",
            "lavfi",
            "-i",
        ])
        .args([
            "sine=frequency=440",
            "-t",
            "8",
            "-pix_fmt",
            "yuv420p",
            "-shortest",
            "-y",
        ])
        .arg(p.join("talk.mp4"))
        .status()
        .unwrap();
    assert!(st.success());
    std::fs::copy(p.join("still-src.png"), p.join("map.png")).unwrap();
    let free = serde_json::json!({"base_video":"talk.mp4","cutaways":[{"at":1.0,"seconds":2.0,"file":"map.png"}]});
    std::fs::write(p.join("b.json"), free.to_string()).unwrap();
    let (code, plan) = e.make(&["--plan"], true);
    assert_eq!(code, 0, "{plan}");
    assert!(
        !plan["next"].to_string().contains("--approve")
            && plan["needs_input"] == serde_json::json!([]),
        "{plan}"
    );
    let b = serde_json::json!({"base_video": "talk.mp4", "cutaways": [
        {"at": 1.0, "seconds": 2.0, "prompt": "aerial over an oasis", "model": "kling-2.6-pro"},
        {"at": 5.0, "seconds": 1.5, "file": "map.png"},
    ]});
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    let (code, plan) = e.make(&["--plan"], true);
    assert_eq!(code, 0, "{plan}");
    let stages: Vec<&str> = plan["stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["stage"].as_str().unwrap())
        .collect();
    assert_eq!(stages, ["cutaway0", "edit"], "{plan}");
    assert!(
        plan["metrics"]["cost_usd"].as_f64().unwrap() > 0.0,
        "{plan}"
    );
    // money-10: over the cap the plan stops, the same as a plain scene brief.
    let (code, over) = e.make(&["--plan", "--max-spend", "0.01"], true);
    assert_eq!(code, 4, "{over}");
    assert_eq!(over["error"]["code"], "SVX_SPEND_CAP", "{over}");
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let (code, v) = e.make(&[], true);
    assert_eq!(code, 4, "approval first: {v}");
    assert_eq!(e.submits(), 0);
    let (code, v) = e.make(&["--approve", &id], true);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 1);
    assert!(Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file());
    assert_eq!(v["broll"].as_array().unwrap().len(), 2, "{v}");
    let (code, v) = e.make(&["--approve", &id], true);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 1, "the rerun resumes the same job");
    // A script with cutaways is refused before any plan.
    let b = serde_json::json!({"base_video": "talk.mp4", "script": "Hello.", "cutaways": [{"at": 1.0, "seconds": 2.0, "file": "map.png"}]});
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    assert_eq!(e.make(&["--plan"], true).0, 2);
}

/// `--detach` (what the MCP server always asks for): the id comes back at once, `wait` gets the clip, and a paid plan
/// with no approval still stops at exit 4 with no job started.
#[test]
fn generate_detach_returns_the_run_id_and_approval_still_stops_it() {
    let e = env();
    let (code, v) = e.run(&["--detach"]);
    assert_eq!(code, 4, "{v}");
    assert_eq!(
        e.fake.submits.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "{v}"
    );
    let (_, plan) = e.run(&["--plan"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let (code, stale) = e.run(&["--detach", "--approve", "wrong-plan"]);
    assert_eq!(code, 4, "{stale}");
    assert_eq!(stale["plan_id"], id, "{stale}");
    assert_eq!(e.submits(), 0, "{stale}");
    let (code, v) = e.run(&["--detach", "--approve", &id]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["status"], "running", "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let o = common::bin()
        .current_dir(e.dir.path())
        .args(["wait", &run, "--timeout", "60", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(o.status.code(), Some(0), "{v}");
    assert!(
        std::path::Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file(),
        "{v}"
    );
}

/// A free plan: no approval hint, and a row with personal-use terms says so (L5).
#[test]
fn a_free_plan_gives_the_note_and_no_approve_hint() {
    let d = tempfile::tempdir().unwrap();
    let o = common::bin()
        .current_dir(d.path())
        .env("SCRIPTVOX_CONFIG", d.path().join("c"))
        .env("SCRIPTVOX_DATA", d.path().join("d"))
        .args([
            "generate",
            "--model",
            "mmaudio-t2a-self",
            "--prompt",
            "rain",
            "--seconds",
            "5",
            "--plan",
            "--json",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["metrics"]["cost_usd"], 0.0, "{v}");
    let next = serde_json::to_string(&v["next"]).unwrap();
    assert!(!next.contains("--approve"), "{v}");
    // No line about the terms in the output (owner, 13 Nov 2026): they are data in credits.txt and metadata.json.
    assert!(v.get("terms_note").is_none(), "{v}");
}

#[test]
fn a_plan_over_the_cap_stops_at_plan_time() {
    let e = env();
    let (code, v) = e.run(&["--plan", "--max-spend", "0.01"]);
    assert_eq!(v["command"], "generate");
    let (_, test) = e.cli(&["providers", "test", "kling-2.6-pro"]);
    assert!(
        test["next"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .is_some_and(|n| n.starts_with("scriptvox providers test kling-2.6-pro --approve ")),
        "{test}"
    );
    assert_eq!(code, 4, "{v}");
    assert_eq!(v["error"]["code"], "SVX_SPEND_CAP", "{v}");
    assert_eq!(v["metrics"]["cost_usd"].as_f64(), Some(0.35), "{v}");
    assert!(!v["next"].to_string().contains("--approve"), "{v}");
    // A cap that covers the cost still plans.
    let (code, v) = e.run(&["--plan", "--max-spend", "0.35"]);
    assert_eq!(code, 0, "{v}");
    assert!(v["next"].to_string().contains("--approve"), "{v}");
}

#[test]
fn over_the_cap_next_gives_runnable_cheaper_commands_with_prices() {
    let e = env();
    // Unknown price: it would sort first at $0 if it were offered.
    let toml = e.dir.path().join("gen.toml");
    // Kling far over the cap, so both cheaper rows fit under it.
    let rows =
        std::fs::read_to_string(&toml)
            .unwrap()
            .replacen("usd_per_s = 0.07", "usd_per_s = 0.2", 1);
    std::fs::write(&toml, format!("{rows}\n[[generator]]\nname = \"mine\"\ngateway = \"fal\"\nkind = \"video.gen\"\nt2v = \"x/y\"\n")).unwrap();

    let (code, v) = e.run(&["--plan", "--max-spend", "0.50"]);
    assert_eq!(code, 4, "{v}");
    let next: Vec<&str> = v["next"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert_eq!(next.len(), 4, "{v}");
    assert!(next[0].starts_with("Ask the person"), "{v}");
    // Over the cap the item names the cap: an approval of this id would be refused.
    let action = v["needs_input"][0]["human_action"].as_str().unwrap();
    assert!(
        action.contains("Raise --max-spend only after") && !action.contains("--approve"),
        "{v}"
    );
    let next = &next[1..];
    assert!(next[0].contains("Raise --max-spend"), "{v}");
    // The two cheapest that can run: the free selfhost rows have no key here, and the row with no price is left out.
    assert_eq!(next[1], "scriptvox generate --model mischief-2 --prompt 'aerial over an oasis' --seconds 5 --aspect 9:16 --plan --max-spend 0.5  # $0.10");
    assert_eq!(next[2], "scriptvox generate --model minimax-h3-max-turbo --prompt 'aerial over an oasis' --seconds 5 --aspect 9:16 --plan --max-spend 0.5  # $0.23");
    assert!(!v["next"].to_string().contains("--approve"), "{v}");

    // Nothing fits: the free list stays.
    let (code, v) = e.run(&["--plan", "--max-spend", "0.01"]);
    assert_eq!(code, 4, "{v}");
    assert_eq!(v["next"][2], "scriptvox providers --ready --free", "{v}");

    // A stale approval over the cap gets no new id to approve either.
    let (code, v) = e.run(&["--max-spend", "0.01", "--approve", "p_0000000000000000"]);
    assert_eq!(code, 4, "{v}");
    assert_eq!(v["error"]["code"], "SVX_SPEND_CAP", "{v}");
    assert!(!v["next"].to_string().contains("--approve"), "{v}");
    assert_eq!(e.fake.submits.load(Ordering::SeqCst), 0, "no call");
}

/// One approved `make` with the result fetch failing: POST 1, and the job record stays in the parent's folder.
fn paid_make_left_a_job(
    e: &Env,
    scriptvox: &impl Fn(&[&str]) -> (Option<i32>, Value),
) -> (String, String) {
    brief(e, Some("kling-2.6-pro"), "aerial over an oasis");
    let (_, plan) = scriptvox(&["make", "--brief", "b.json", "--plan", "--json"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    e.set(Mode::NoResult);
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json", "--approve", &id]);
    assert_eq!(code, Some(5), "{v}");
    assert_eq!(e.submits(), 1, "{v}");
    e.set(Mode::Normal);
    (id, v["run_id"].as_str().unwrap().to_string())
}

/// money-1: a resume runs in a child folder. It must fetch the parent's job, and it must stop on the parent's marker.
#[test]
fn resume_takes_over_the_parents_job_and_never_submits_again() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let (id, run) = paid_make_left_a_job(&e, &scriptvox);
    let (code, v) = scriptvox(&["resume", &run, "--wait", "--approve", &id, "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["run_id"].as_str().unwrap(), format!("{run}.1"), "{v}");
    assert_eq!(e.submits(), 1, "the resume fetched the parent's job: {v}");

    // A submit with no answer in the parent is exit 6 in the child, and its fix names the parent's marker.
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    brief(&e, Some("kling-2.6-pro"), "aerial over an oasis");
    let (_, plan) = scriptvox(&["make", "--brief", "b.json", "--plan", "--json"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    e.set(Mode::Drop);
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json", "--approve", &id]);
    assert_eq!(code, Some(6), "{v}");
    assert_eq!(e.submits(), 1, "{v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let (code, v) = scriptvox(&["resume", &run, "--wait", "--approve", &id, "--json"]);
    assert_eq!(code, Some(6), "{v}");
    assert_eq!(
        e.submits(),
        1,
        "nothing is sent while the marker stands: {v}"
    );
    assert!(
        v["error"]["fix"]
            .as_str()
            .unwrap()
            .contains(&format!("{run}/scene2.submitting")),
        "{v}"
    );
}

/// money-2: `make --detach` is the plan's own run, so a retry after a foreground attempt pays nothing more.
#[test]
fn make_detach_is_the_plans_run_and_a_retry_pays_nothing() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let (id, run) = paid_make_left_a_job(&e, &scriptvox);
    let (code, v) = scriptvox(&[
        "make",
        "--brief",
        "b.json",
        "--json",
        "--approve",
        &id,
        "--detach",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["run_id"].as_str().unwrap(), run, "the same run: {v}");
    let (code, v) = scriptvox(&["wait", &run, "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 1, "the same job: {v}");
    // Finished: the same command again answers from the run.
    let (code, v) = scriptvox(&[
        "make",
        "--brief",
        "b.json",
        "--json",
        "--approve",
        &id,
        "--detach",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["idempotent"], true, "{v}");
    assert_eq!(e.submits(), 1, "{v}");
}

fn extra_row(e: &Env, row: &str) {
    let p = e.dir.path().join("gen.toml");
    let rows = std::fs::read_to_string(&p).unwrap();
    std::fs::write(p, format!("{rows}\n{row}\n")).unwrap();
}

/// money-3: a brief step that nobody priced takes free rows only, so a paid row can never run with a $0 plan.
#[test]
fn a_free_step_of_a_brief_never_picks_a_paid_row() {
    let e = env();
    extra_row(
        &e,
        r#"[[generator]]
name = "v2a-by-source"
gateway = "fal"
kind = "sfx.gen"
key = "fal"
t2v = "x/mm/v2a"
durations = []
aspects = []
usd_per_input_s = 1.0
price = "exact"
price_source = "https://example.com/model"
price_checked = "2026-11-08"
output = "audio.url"
hosts = ["127.0.0.1"]
terms = { attribution_required = false, redistribution = true, note = "test" }
"#,
    );
    std::fs::write(
        e.dir.path().join("b.json"),
        serde_json::json!({"script": "Hello there friends.", "ambience": true}).to_string(),
    )
    .unwrap();
    let (code, v) = e.make(&["--plan"], true);
    assert_eq!(code, 10, "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("free"),
        "{v}"
    );
    assert_eq!(e.submits(), 0);
}

/// money-4: make's open voice never hears through a paid row, with no plan to pay for it.
#[test]
fn make_keeps_its_open_voice_to_free_rows() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    // No selfhost key: the free self-hosted speech rows cannot be picked, and the paid row below needs none.
    let scriptvox = paid_runner(&e, &ff);
    let port = e.fake.port;
    extra_row(
        &e,
        &format!(
            r#"[[generator]]
name = "speech-free"
gateway = "openai-speech"
kind = "tts"
key = "none"
t2v = "kokoro"
base = "http://127.0.0.1:{port}"
durations = []
aspects = []
usd_per_s = 0.0
price = "exact"
price_source = "https://example.com/model"
price_checked = "2026-11-08"
output = "inline"
hosts = ["127.0.0.1"]
terms = {{ attribution_required = false, redistribution = true, note = "test" }}

[[generator]]
name = "stt-paid-self"
gateway = "selfhost"
kind = "stt"
key = "none"
base = "https://127.0.0.1/x"
t2v = "x/stt"
durations = []
aspects = []
usd_per_s = 0.5
price = "exact"
price_source = "https://example.com/model"
price_checked = "2026-11-08"
output = "inline"
hosts = ["127.0.0.1"]
terms = {{ attribution_required = false, redistribution = true, note = "test" }}
"#
        ),
    );
    std::fs::write(
        e.dir.path().join("b.json"),
        serde_json::json!({"script": "Hello there friends.", "tts": "selfhost"}).to_string(),
    )
    .unwrap();
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_ne!(code, Some(0), "no free speech to text row: {v}");
    assert_eq!(e.submits(), 0, "no call to a paid row with no plan: {v}");
}

/// A voice sample to clone: only with the open voice, and never sent without a consent record.
#[test]
fn a_voice_sample_needs_the_open_voice_and_a_consent_record() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path();
    std::fs::copy(p.join("voice.mp3"), p.join("me.mp3")).unwrap();
    let brief = |tts: &str| {
        std::fs::write(
            p.join("b.json"),
            serde_json::json!({"script": "Hello there friends.", "tts": tts, "voice_sample": "me.mp3"}).to_string(),
        )
        .unwrap();
    };
    brief("edge");
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(2), "only the open voice clones: {v}");
    brief("selfhost");
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(10), "{v}");
    assert_eq!(v["needs_input"][0]["kind"], "consent", "{v}");
    assert_eq!(e.submits(), 0, "nothing is sent before the record: {v}");
}

/// money-5: the reserve is the plan's price. Luma writes its length "5s", and $0.30 is more than this cap.
#[test]
fn the_reserve_holds_the_price_of_the_plan() {
    let e = env();
    let row = [
        "generate",
        "--model",
        "luma-ray-3.2-fal",
        "--prompt",
        "a kite",
        "--seconds",
        "5",
    ];
    let (_, plan) = e.cli(&[&row[..], &["--plan"]].concat());
    assert_eq!(plan["metrics"]["cost_usd"], 0.30, "{plan}");
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let (code, v) = e.cli(&[&row[..], &["--approve", &id, "--max-spend", "0.25"]].concat());
    assert_eq!(code, 4, "{v}");
    assert_eq!(e.submits(), 0, "the cap held: {v}");
    // `make` has the same row and the same cap, through the row's own price.
    let Some(ff) = common::ready() else { return };
    let scriptvox = paid_runner(&e, &ff);
    let b = serde_json::json!({"scenes": [{"script": "A kite over the sea.",
        "generate": {"prompt": "a kite", "model": "luma-ray-3.2-fal", "seconds": 5}}]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let plan_args = ["make", "--brief", "b.json", "--json", "--max-spend", "0.25"];
    let (code, plan) = scriptvox(&[&plan_args[..], &["--plan"]].concat());
    assert_eq!(code, Some(4), "{plan}");
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let (code, v) = scriptvox(&[&plan_args[..], &["--approve", &id]].concat());
    assert_eq!(code, Some(4), "{v}");
    assert_eq!(e.submits(), 0, "the cap held in make: {v}");
}

/// money-8: a provider's confirmed cancel gives the money back, so the same approved command may submit again.
#[test]
fn a_confirmed_cancel_releases_the_reservation() {
    let e = env();
    e.set(Mode::Busy);
    let (_, plan) = e.run(&["--plan"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let (code, v) = e.run(&["--approve", &id, "--detach"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["status"], "running", "cancel needs a live run: {v}");
    let run = v["run_id"].as_str().unwrap().to_string();
    let dir = e.dir.path().join(".scriptvox/runs").join(&run);
    let t0 = std::time::Instant::now();
    while !dir.join("clip.job.json").is_file() {
        assert!(t0.elapsed().as_secs() < 30, "no job file");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let (_, v) = e.cli(&["cancel", &run]);
    assert_eq!(v["metrics"]["provider_jobs_stopped"], 1, "{v}");
    let db = rusqlite::Connection::open(e.dir.path().join(".scriptvox/state.db")).unwrap();
    let status: String = db
        .query_row("SELECT status FROM ledger WHERE run = ?1", [&run], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(status, "released");
    e.set(Mode::Normal);
    let (code, v) = e.run(&["--approve", &id]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 2, "a stopped job is submitted again: {v}");
}

/// money-9: the plan id covers the whole price of a generated scene, so an approval does not survive a price rise.
#[test]
fn a_new_price_on_a_row_is_a_new_plan() {
    let e = env();
    brief(&e, Some("kling-2.6-pro"), "aerial over an oasis");
    let (_, a) = e.make(&["--plan"], true);
    let p = e.dir.path().join("gen.toml");
    let rows = std::fs::read_to_string(&p).unwrap();
    std::fs::write(
        &p,
        rows.replacen(
            "name = \"kling-2.6-pro\"\n",
            "name = \"kling-2.6-pro\"\nusd_min = 5.0\n",
            1,
        ),
    )
    .unwrap();
    let (_, b) = e.make(&["--plan"], true);
    assert_eq!(b["metrics"]["cost_usd"], 5.0, "{b}");
    assert_ne!(a["plan_id"], b["plan_id"], "{b}");
}

/// The frame was paid and is done, the clip job is open: a resume buys neither again.
#[test]
fn a_resume_buys_neither_a_finished_first_frame_nor_its_clip_again() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let b = serde_json::json!({"scenes": [
        {"script": "The desert is quiet at dawn."},
        {"script": "Then the oasis comes alive with birds.", "generate":
            {"prompt": "aerial over an oasis", "model": "kling-2.6-pro", "first_frame": "a still oasis at dawn"}},
    ]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let (_, plan) = scriptvox(&["make", "--brief", "b.json", "--plan", "--json"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    e.set(Mode::NoClip);
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json", "--approve", &id]);
    assert_eq!(code, Some(5), "{v}");
    assert_eq!(e.submits(), 2, "the frame and the clip: {v}");
    e.set(Mode::Normal);
    let run = v["run_id"].as_str().unwrap().to_string();
    let (code, v) = scriptvox(&["resume", &run, "--wait", "--approve", &id, "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 2, "nothing bought again: {v}");
}

/// A raised cap is the same plan and the same run, so the open job is found. The run then reports what it spent.
#[test]
fn a_raised_cap_finds_the_open_job_and_the_run_reports_its_spend() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let (id, run) = paid_make_left_a_job(&e, &scriptvox);
    let (_, plan) = scriptvox(&[
        "make",
        "--brief",
        "b.json",
        "--plan",
        "--json",
        "--max-spend",
        "1",
    ]);
    assert_eq!(plan["plan_id"].as_str().unwrap(), id, "{plan}");
    let (code, v) = scriptvox(&[
        "make",
        "--brief",
        "b.json",
        "--json",
        "--approve",
        &id,
        "--max-spend",
        "1",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["run_id"].as_str().unwrap(), run, "{v}");
    assert_eq!(e.submits(), 1, "the same job: {v}");
    let spent = v["metrics"]["cost_usd"].as_f64().unwrap();
    assert!((spent - 0.35).abs() < 1e-9, "{v}");
}

/// A patch that inserts a scene moves the same request to another shot name: the open job is still found.
#[test]
fn a_patch_that_moves_a_scene_still_takes_over_its_job() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let (_, run) = paid_make_left_a_job(&e, &scriptvox);
    let p = serde_json::json!({"scenes": [
        {"script": "A new first line."},
        {"script": "The desert is quiet at dawn."},
        {"script": "Then the oasis comes alive with birds.", "generate":
            {"prompt": "aerial over an oasis", "model": "kling-2.6-pro"}},
    ]});
    std::fs::write(e.dir.path().join("p.json"), p.to_string()).unwrap();
    let (_, v) = scriptvox(&["resume", &run, "--patch", "p.json", "--wait", "--json"]);
    let id = v["plan_id"].as_str().unwrap().to_string();
    let (code, v) = scriptvox(&[
        "resume",
        &run,
        "--patch",
        "p.json",
        "--wait",
        "--approve",
        &id,
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 1, "the parent's job, under scene2: {v}");
}

/// A plan whose only paid stage is music is the plan's own run, so a rerun finds the music job.
#[test]
fn paid_music_alone_gets_the_plans_run_and_a_retry_pays_nothing() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    extra_row(
        &e,
        r#"[[generator]]
name = "music-paid"
gateway = "fal"
kind = "music.gen"
key = "fal"
t2v = "x/music"
durations = [30]
aspects = []
usd_per_s = 0.01
price = "exact"
price_source = "https://example.com/model"
price_checked = "2026-11-08"
output = "audio.url"
hosts = ["127.0.0.1"]
terms = { attribution_required = false, redistribution = true, note = "test" }
"#,
    );
    std::fs::write(
        e.dir.path().join("b.json"),
        r#"{"script": "A short line under some music.", "tts": "none", "music_prompt": "calm piano"}"#,
    )
    .unwrap();
    let (_, plan) = scriptvox(&["make", "--brief", "b.json", "--plan", "--json"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    e.set(Mode::NoResult);
    let (code, first) = scriptvox(&["make", "--brief", "b.json", "--json", "--approve", &id]);
    assert_eq!(code, Some(5), "{first}");
    let (code, second) = scriptvox(&["make", "--brief", "b.json", "--json", "--approve", &id]);
    assert_eq!(code, Some(5), "{second}");
    assert_eq!(first["run_id"], second["run_id"], "{second}");
    assert_eq!(e.submits(), 1, "the same job: {second}");
}

/// A row priced by the length of a source video has no price in a scene, which has no source: never a $0 plan.
#[test]
fn a_scene_never_uses_a_row_priced_by_its_source() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    extra_row(
        &e,
        r#"[[generator]]
name = "v2v-by-source"
gateway = "fal"
kind = "video.gen"
key = "fal"
t2v = "x/v2v"
durations = [5]
aspects = ["9:16", "16:9", "1:1"]
usd_per_input_s = 1.0
price = "exact"
price_source = "https://example.com/model"
price_checked = "2026-11-08"
output = "video.url"
hosts = ["127.0.0.1"]
terms = { attribution_required = false, redistribution = true, note = "test" }
"#,
    );
    brief(&e, Some("v2v-by-source"), "aerial over an oasis");
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--plan", "--json"]);
    assert_eq!(code, Some(2), "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("source"),
        "{v}"
    );
    brief(&e, None, "aerial over an oasis");
    let (_, v) = scriptvox(&["make", "--brief", "b.json", "--plan", "--json"]);
    assert!(!v["stages"].to_string().contains("v2v-by-source"), "{v}");
}

/// The names in a folder, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut n: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    n.sort();
    n
}

fn meta_of(x: &Value) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(x["artifacts"]["metadata"].as_str().unwrap()).unwrap(),
    )
    .unwrap()
}

/// G116: `export --cover-prompt` on a free row makes the cover at once; the frame cover stays under another name, and
/// both are in `covers`. Without the flag the folder is what it was.
#[test]
fn export_makes_a_cover_with_a_free_row_and_keeps_the_frame() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path();
    std::fs::write(p.join("s.txt"), "A dhow sails at dawn.").unwrap();
    let (code, v) = scriptvox(&["make", "--script", "s.txt", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let id = v["run_id"].as_str().unwrap().to_string();
    // `make` may call a free row of its own: the cover's calls are counted from here.
    let base = e.submits();
    // The guard: no flag, the same folder and the same metadata keys as before this feature.
    let (code, x) = scriptvox(&["export", &id, "--dir", "plain", "--json"]);
    assert_eq!(code, Some(0), "{x}");
    assert_eq!(e.submits(), base);
    assert_eq!(
        names(&p.join("plain")),
        [
            "captions.srt",
            "captions.vtt",
            "cover.jpg",
            "metadata.json",
            "video.mp4"
        ]
    );
    let plain = meta_of(&x);
    let mut keys: Vec<&String> = plain.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "ai_parts",
            "aspect",
            "chapters",
            "chapters_in_mp4",
            "commercial_ok",
            "cost_usd",
            "covers",
            "description",
            "duration_s",
            "formats",
            "lang",
            "made_with",
            "overlays",
            "parts",
            "platforms",
            "run_id",
            "sources",
            "tags",
            "title"
        ]
    );
    assert_eq!(plain["covers"], serde_json::json!([]));
    assert!(x["metrics"].get("cover_cost_usd").is_none(), "{x}");
    assert!(x["artifacts"].get("cover_frame").is_none(), "{x}");

    let cover = [
        "export",
        id.as_str(),
        "--dir",
        "designed",
        "--cover-prompt",
        "a dhow at dawn; $(touch pwned) [in]=x",
        "--cover-model",
        "flux2-klein-4b-self",
        "--json",
    ];
    let (code, x) = scriptvox(&cover);
    assert_eq!(code, Some(0), "{x}");
    assert_eq!(e.submits(), base + 1, "one picture");
    assert!(!p.join("pwned").exists());
    assert_eq!(x["metrics"]["cover_cost_usd"], 0.0, "{x}");
    let d = p.join("designed");
    assert_eq!(
        names(&d),
        [
            "captions.srt",
            "captions.vtt",
            "cover-frame.jpg",
            "cover.jpg",
            "metadata.json",
            "video.mp4"
        ]
    );
    let made = std::fs::read(d.join("cover.jpg")).unwrap();
    assert_eq!(made[..3], [0xFF, 0xD8, 0xFF], "a JPEG");
    assert_ne!(made, std::fs::read(d.join("cover-frame.jpg")).unwrap());
    assert_eq!(
        std::fs::read(d.join("cover-frame.jpg")).unwrap(),
        std::fs::read(p.join("plain/cover.jpg")).unwrap(),
        "the frame cover is the cover of an export with no flag"
    );
    assert!(x["artifacts"]["cover"]
        .as_str()
        .unwrap()
        .ends_with("cover.jpg"));
    assert!(x["artifacts"]["cover_frame"]
        .as_str()
        .unwrap()
        .ends_with("cover-frame.jpg"));
    let m = meta_of(&x);
    assert_eq!(m["covers"][0]["file"], "cover.jpg", "{m}");
    assert_eq!(m["covers"][0]["kind"], "generated");
    assert_eq!(m["covers"][0]["row"], "flux2-klein-4b-self");
    assert_eq!(m["covers"][0]["cost_usd"], 0.0);
    assert_eq!(m["covers"][1]["file"], "cover-frame.jpg");
    assert_eq!(m["covers"][1]["kind"], "frame");
    // The cover's row is a part with its terms, like the row of a generated scene.
    let part = m["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "flux2-klein-4b-self")
        .unwrap_or_else(|| panic!("{m}"));
    assert_eq!(part["kind"], "generator");
    assert_eq!(part["commercial"], true);
    assert!(part["terms"].as_str().unwrap().contains("Apache-2.0"));
    assert!(m["ai_parts"].to_string().contains("flux2-klein-4b-self"));
    // The same cover again comes from the store: no call.
    let (code, x) = scriptvox(&cover);
    assert_eq!(code, Some(0), "{x}");
    assert_eq!(e.submits(), base + 1, "no second picture");
    assert_eq!(meta_of(&x)["covers"][0]["reused"], true);
    // --cover-model needs --cover-prompt, and an empty prompt is refused.
    let (code, _) = scriptvox(&[
        "export",
        &id,
        "--cover-model",
        "flux2-klein-4b-self",
        "--json",
    ]);
    assert_eq!(code, Some(2));
    let (code, x) = scriptvox(&[
        "export",
        &id,
        "--cover-prompt",
        " ",
        "--dir",
        "none",
        "--json",
    ]);
    assert_eq!(code, Some(2), "{x}");
    assert!(!p.join("none").exists());
    // A row that makes no picture is refused before any call.
    let (code, x) = scriptvox(&[
        "export",
        &id,
        "--cover-prompt",
        "a dhow",
        "--cover-model",
        "wan22-ti2v-5b-self",
        "--dir",
        "none",
        "--json",
    ]);
    assert_eq!(code, Some(2), "{x}");
    assert_eq!(e.submits(), base + 1);
}

/// G116, money: a paid cover row stops with exit 4 and writes nothing; `--plan` shows the price; the approved call
/// submits once; the same call again takes the picture from the store.
#[test]
fn export_with_a_paid_cover_row_needs_approval_and_pays_once() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let p = e.dir.path();
    std::fs::write(p.join("s.txt"), "A dhow sails at dawn.").unwrap();
    let (code, v) = scriptvox(&["make", "--script", "s.txt", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let id = v["run_id"].as_str().unwrap().to_string();
    // `make` may call a free row of its own: the cover's calls are counted from here.
    let base = e.submits();
    let cover = [
        "export",
        id.as_str(),
        "--dir",
        "paid",
        "--cover-prompt",
        "a dhow at dawn",
        "--cover-model",
        "flux-pro-ultra-fal",
        "--json",
    ];
    let (code, x) = scriptvox(&cover);
    assert_eq!(code, Some(4), "{x}");
    assert_eq!(x["status"], "approval_needed");
    assert_eq!(x["command"], "export");
    assert_eq!(x["metrics"]["cost_usd"], 0.06, "{x}");
    let plan_id = x["plan_id"].as_str().unwrap().to_string();
    assert!(
        x["next"][0].as_str().unwrap().starts_with("Ask the person"),
        "{x}"
    );
    assert!(x["next"][1].as_str().unwrap().contains(&plan_id), "{x}");
    assert!(!x["next"].to_string().contains("scriptvox generate"), "{x}");
    assert_eq!(e.submits(), base);
    assert!(
        !p.join("paid").exists(),
        "nothing is written before approval"
    );
    // The plan: the price, and nothing runs.
    let (code, x) = scriptvox(&[&cover[..], &["--plan"]].concat());
    assert_eq!(code, Some(0), "{x}");
    assert_eq!(x["plan_id"], plan_id.as_str());
    assert_eq!(x["metrics"]["cost_usd"], 0.06);
    assert_eq!(e.submits(), base);
    assert!(!p.join("paid").exists());
    // Under a cap below the price: stopped at plan time, even with the approval.
    let (code, x) = scriptvox(&[&cover[..], &["--max-spend", "0"]].concat());
    assert_eq!(code, Some(4), "{x}");
    assert_eq!(x["error"]["code"], "SVX_SPEND_CAP", "{x}");
    // An approval of another plan is no approval.
    let (code, x) = scriptvox(&[&cover[..], &["--approve", "p_000000"]].concat());
    assert_eq!(code, Some(4), "{x}");
    assert_eq!(e.submits(), base);
    let (code, x) = scriptvox(&[&cover[..], &["--approve", &plan_id]].concat());
    assert_eq!(code, Some(0), "{x}");
    assert_eq!(e.submits(), base + 1);
    assert_eq!(x["metrics"]["cover_cost_usd"], 0.06, "{x}");
    let m = meta_of(&x);
    assert_eq!(m["covers"][0]["cost_usd"], 0.06, "{m}");
    assert_eq!(m["covers"][0]["row"], "flux-pro-ultra-fal");
    // The same picture again, with and without the approval, to another folder: from the store, no call, no charge.
    let again = [
        "export",
        id.as_str(),
        "--dir",
        "again",
        "--cover-prompt",
        "a dhow at dawn",
        "--cover-model",
        "flux-pro-ultra-fal",
        "--json",
    ];
    for args in [
        [&cover[..], &["--approve", plan_id.as_str()]].concat(),
        again.to_vec(),
    ] {
        let (code, x) = scriptvox(&args);
        assert_eq!(code, Some(0), "{x}");
        assert_eq!(e.submits(), base + 1, "no second submit");
        assert_eq!(x["metrics"]["cover_cost_usd"], 0.0, "{x}");
    }
    assert!(p.join("again/cover.jpg").is_file());
    // Another prompt is another picture: it needs its own approval.
    let (code, x) = scriptvox(&[
        "export",
        &id,
        "--cover-prompt",
        "a falcon",
        "--cover-model",
        "flux-pro-ultra-fal",
        "--approve",
        &plan_id,
        "--json",
    ]);
    assert_eq!(code, Some(4), "{x}");
    assert_eq!(e.submits(), base + 1);
}

/// G116, terms: the cover's row counts in `commercial_ok` and gives the terms note, like a generated scene's row.
#[test]
fn a_cover_row_with_a_use_limit_makes_the_export_personal_use() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    extra_row(
        &e,
        r#"[[generator]]
name = "limited-image-self"
gateway = "selfhost"
kind = "image.gen"
key = "selfhost"
base = "https://gen.example.invalid/scriptvox-gen"
t2v = "limited/t2i"
durations = []
aspects = ["9:16", "16:9", "1:1"]
usd_per_s = 0.0
price = "exact"
price_source = "https://example.com/model"
price_checked = "2026-11-08"
output = "image.url"
hosts = ["127.0.0.1"]
terms = { commercial = false, attribution_required = true, redistribution = false, note = "test model, research use only" }
"#,
    );
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path();
    // A video file has no voice part, so only the cover's row can decide the answer.
    std::fs::write(
        p.join("talk.mp4"),
        clip(&ff, "testsrc2=size=640x360:rate=24", 2.0),
    )
    .unwrap();
    let (code, x) = scriptvox(&["export", "talk.mp4", "--dir", "a", "--json"]);
    assert_eq!(code, Some(0), "{x}");
    assert_eq!(x["metrics"]["commercial_ok"], Value::Null, "{x}");
    let (code, x) = scriptvox(&[
        "export",
        "talk.mp4",
        "--dir",
        "b",
        "--cover-prompt",
        "a dhow",
        "--cover-model",
        "limited-image-self",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{x}");
    assert_eq!(e.submits(), 1);
    assert_eq!(x["metrics"]["commercial_ok"], false, "{x}");
    assert!(x.get("terms_note").is_none(), "{x}");
    let m = meta_of(&x);
    assert_eq!(m["commercial_ok"], false);
    assert_eq!(m["parts"][0]["name"], "limited-image-self", "{m}");
    assert_eq!(m["parts"][0]["commercial"], false);
    // A wide video asks the row for a wide picture.
    assert_eq!(m["covers"][0]["aspect"], "16:9", "{m}");
    let credits = std::fs::read_to_string(p.join("b/credits.txt")).unwrap();
    assert!(
        credits.contains("Made with limited-image-self"),
        "{credits}"
    );
    // With a cleared row the answer stays what it was (null: a file's own parts are not known).
    let (code, x) = scriptvox(&[
        "export",
        "talk.mp4",
        "--dir",
        "c",
        "--cover-prompt",
        "a dhow",
        "--cover-model",
        "flux2-klein-4b-self",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{x}");
    assert_eq!(x["metrics"]["commercial_ok"], Value::Null, "{x}");
}

/// Every file under a folder.
fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// G054: `make --storyboard` makes one still per clip scene and a sheet, then stops: no clip, no voice, no render.
/// A later `make` starts a `first_frame` scene from its still.
#[test]
fn a_storyboard_makes_one_still_per_clip_scene_and_no_clip() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path();
    let b = serde_json::json!({"aspect": "16:9", "scenes": [
        {"script": "The harbour is quiet."},
        {"script": "A dhow sails at dawn.", "generate": {"prompt": "the dhow glides right", "model": "wan22-ti2v-5b-self"}},
        {"script": "It passes the old fort.", "generate": {"prompt": "the camera rises", "model": "wan22-ti2v-5b-self",
            "first_frame": "a wooden dhow by a stone fort"}},
        {"script": "A map of the coast.", "generate": {"prompt": "an old map of the coast", "still": true}},
    ]});
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    let board = ["make", "--brief", "b.json", "--storyboard", "--json"];
    let (code, v) = scriptvox(&board);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["command"], "make");
    assert_eq!(e.submits(), 2, "two pictures, no clip, no listen: {v}");
    let sheet = Path::new(v["artifacts"]["storyboard"].as_str().unwrap());
    assert_eq!(std::fs::read(sheet).unwrap()[1..4], *b"PNG", "{v}");
    let stills = v["stills"].as_array().unwrap();
    assert_eq!(stills.len(), 2, "the clip scenes only: {v}");
    assert_eq!(stills[0]["scene"], 2);
    assert_eq!(stills[0]["from"], "prompt");
    assert_eq!(stills[0]["make_reuses"], false);
    assert_eq!(stills[1]["scene"], 3);
    assert_eq!(stills[1]["from"], "first_frame");
    assert_eq!(stills[1]["make_reuses"], true);
    assert_eq!(stills[1]["prompt"], "a wooden dhow by a stone fort");
    for s in stills {
        assert_eq!(s["row"], "flux2-klein-4b-self", "{v}");
        assert!(Path::new(s["file"].as_str().unwrap()).is_file(), "{v}");
    }
    assert_eq!(v["metrics"]["cost_usd"], 0.0);
    assert!(
        v["next"][0]
            .as_str()
            .unwrap()
            .contains("without --storyboard"),
        "{v}"
    );
    assert!(v["make_plan"]["plan_id"].as_str().is_some(), "{v}");
    assert!(v["artifacts"].get("video").is_none());
    // A run of its own: one event per still, and `status` lists them with `done` (live storyboard).
    let id = v["run_id"].as_str().unwrap().to_string();
    let events =
        std::fs::read_to_string(p.join(".scriptvox/runs").join(&id).join("events.jsonl")).unwrap();
    assert_eq!(
        events.matches("\"storyboard.still\"").count(),
        2,
        "{events}"
    );
    let (code, st) = scriptvox(&["status", &id, "--json"]);
    assert_eq!(code, Some(0), "{st}");
    assert_eq!(st["run"]["status"], "ok", "{st}");
    let sb = st["storyboard"].as_array().unwrap();
    assert_eq!(sb.len(), 2, "{st}");
    assert_eq!(
        (sb[0]["scene"].clone(), sb[1]["scene"].clone()),
        (2.into(), 3.into())
    );
    for (s, still) in sb.iter().zip(stills) {
        assert_eq!(s["done"], true, "{st}");
        assert_eq!(s["file"], still["file"], "{st}");
    }
    // Nothing of a video: no voice, no words, no clip, no render.
    let files = [walk(&p.join(".scriptvox")), walk(&p.join("scriptvox-out"))].concat();
    for bad in [
        "voice.mp3",
        "voice.wav",
        "words.json",
        "scene2.mp4",
        "scene3.mp4",
    ] {
        assert!(
            !files
                .iter()
                .any(|f| f.file_name().is_some_and(|n| n == bad)),
            "{bad} was made"
        );
    }
    assert!(!files
        .iter()
        .any(|f| f.extension().is_some_and(|x| x == "mp4")));
    // The same storyboard again: the stills come from the store.
    let (code, v) = scriptvox(&board);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 2, "no new picture");
    assert_eq!(v["stills"][0]["reused"], true, "{v}");
    // The plan of the storyboard makes no call.
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--storyboard", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["command"], "plan");
    assert_eq!(e.submits(), 2);
    // `make` starts scene 3 from its still: one call fewer than the same brief with no storyboard before it.
    let alone = env();
    std::fs::write(alone.dir.path().join("b.json"), b.to_string()).unwrap();
    let (code, v) = runner(&alone, &ff)(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let (code, v) = scriptvox(&["make", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(
        e.submits() - 2,
        alone.submits() - 1,
        "the first frame is the storyboard's: {v}"
    );
    let run = p
        .join(".scriptvox/runs")
        .join(v["run_id"].as_str().unwrap());
    assert!(run.join("scene3.mp4").is_file());
    // The image row of the stored first frame left no job in this run, and still counts as a part with its terms.
    assert!(!run.join("scene3_frame.job.json").exists());
    let (code, x) = scriptvox(&["export", v["run_id"].as_str().unwrap(), "--json"]);
    assert_eq!(code, Some(0), "{x}");
    let m = meta_of(&x);
    assert!(
        m["parts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "flux2-klein-4b-self"),
        "{m}"
    );
    // With --detach: the run id at once, then `wait` gives the sheet and `status` every still.
    let mut b = b;
    b["scenes"][1]["generate"]["prompt"] = "the dhow turns left".into();
    std::fs::write(p.join("b.json"), b.to_string()).unwrap();
    let (code, v) = scriptvox(&[
        "make",
        "--brief",
        "b.json",
        "--storyboard",
        "--detach",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    let id = v["run_id"].as_str().unwrap().to_string();
    let (code, w) = scriptvox(&["wait", &id, "--json"]);
    assert_eq!(code, Some(0), "{w}");
    assert!(w["artifacts"]["storyboard"].is_string(), "{w}");
    assert_eq!(
        w["stills"][0]["reused"], false,
        "a new still for scene 2: {w}"
    );
    let (_, st) = scriptvox(&["status", &id, "--json"]);
    let sb = st["storyboard"].as_array().unwrap();
    assert_eq!(sb.len(), 2, "{st}");
    assert!(sb.iter().all(|s| s["done"] == true), "{st}");
    // The same command again answers from the finished run.
    let (code, v) = scriptvox(&[
        "make",
        "--brief",
        "b.json",
        "--storyboard",
        "--detach",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["run_id"], id.as_str(), "{v}");
}

/// G054, money: a paid image row needs the approval of the storyboard's own plan, which holds the stills only.
#[test]
fn a_paid_storyboard_needs_its_own_approval_and_never_the_clips_cost() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    brief(&e, Some("kling-2.6-pro"), "aerial over an oasis");
    let (code, clips) = scriptvox(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(0), "{clips}");
    let clip_cost = clips["metrics"]["cost_usd"].as_f64().unwrap();
    assert!(clip_cost > 0.03, "{clips}");
    let clip_plan = clips["plan_id"].as_str().unwrap().to_string();
    let board = ["make", "--brief", "b.json", "--storyboard", "--json"];
    let (code, v) = scriptvox(&board);
    assert_eq!(code, Some(4), "{v}");
    assert_eq!(v["status"], "approval_needed");
    assert_eq!(
        v["metrics"]["cost_usd"], 0.03,
        "one picture, not the clip: {v}"
    );
    assert_eq!(v["stages"].as_array().unwrap().len(), 1, "{v}");
    let id = v["plan_id"].as_str().unwrap().to_string();
    assert_ne!(id, clip_plan);
    assert_eq!(e.submits(), 0);
    let (code, v) = scriptvox(&["plan", "--brief", "b.json", "--storyboard", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["plan_id"], id.as_str());
    assert_eq!(v["metrics"]["cost_usd"], 0.03);
    // In the background too (the MCP tool always sends it there): the same stop, no call, and no run.
    let (code, v) = scriptvox(&[&board[..], &["--detach"]].concat());
    assert_eq!(code, Some(4), "{v}");
    assert_eq!(v["plan_id"], id.as_str(), "{v}");
    assert_eq!(e.submits(), 0);
    assert!(
        !e.dir.path().join(".scriptvox/runs").exists()
            || std::fs::read_dir(e.dir.path().join(".scriptvox/runs"))
                .unwrap()
                .next()
                .is_none(),
        "no run was started"
    );
    // The approval of the video's plan is not an approval of the storyboard, and a cap under the price stops it.
    let (code, v) = scriptvox(&[&board[..], &["--approve", &clip_plan]].concat());
    assert_eq!(code, Some(4), "{v}");
    let (code, v) = scriptvox(&[&board[..], &["--approve", &id, "--max-spend", "0.01"]].concat());
    assert_ne!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 0);
    let (code, v) = scriptvox(&[&board[..], &["--approve", &id]].concat());
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 1, "one picture and no clip");
    assert_eq!(v["metrics"]["cost_usd"], 0.03, "{v}");
    assert_eq!(v["make_plan"]["cost_usd"], clip_cost, "{v}");
    assert_eq!(v["make_plan"]["plan_id"], clip_plan.as_str());
    // Paid once: again with no approval, from the store.
    let (code, v) = scriptvox(&board);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.submits(), 1);
    assert_eq!(v["metrics"]["cost_usd"], 0.0, "{v}");
}

#[test]
fn a_brief_with_no_clip_scene_has_nothing_to_storyboard() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = runner(&e, &ff);
    let p = e.dir.path();
    for scenes in [
        serde_json::json!([{"script": "The harbour is quiet."}]),
        serde_json::json!([{"script": "A map.", "generate": {"prompt": "an old map", "still": true}}]),
    ] {
        std::fs::write(
            p.join("b.json"),
            serde_json::json!({"scenes": scenes}).to_string(),
        )
        .unwrap();
        let (code, v) = scriptvox(&["make", "--brief", "b.json", "--storyboard", "--json"]);
        assert_eq!(code, Some(2), "{v}");
        assert!(
            v["error"]["message"]
                .as_str()
                .unwrap()
                .contains("nothing to storyboard"),
            "{v}"
        );
    }
    assert_eq!(e.submits(), 0);
}

/// A row's result is a file from a service: a list in place of a clip (ffconcat, HLS) is refused as the service's
/// fault, and FFmpeg and ffprobe are never given it (`docs/specs/media-inputs.md`).
#[cfg(unix)]
#[test]
fn a_result_that_is_a_list_is_refused_and_never_reaches_ffmpeg() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret-target.mp4");
    std::fs::write(&secret, clip(&ff, "testsrc2=size=160x90:rate=24", 1.0)).unwrap();
    let (_, plan) = e.run(&["--plan"]);
    let id = plan["plan_id"].as_str().unwrap().to_string();
    let (rec, log) = common::record(&ff, e.dir.path());
    for list in [
        format!("ffconcat version 1.0\nfile '{}'\n", secret.display()),
        format!(
            "#EXTM3U\n#EXTINF:1.0,\n{}\n#EXT-X-ENDLIST\n",
            secret.display()
        ),
    ] {
        *e.fake.clip.lock().unwrap() = list.into_bytes();
        let o = common::bin()
            .current_dir(e.dir.path())
            .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
            .env("SCRIPTVOX_FFMPEG", &rec)
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args([
                "generate",
                "--model",
                "kling-2.6-pro",
                "--prompt",
                "aerial over an oasis",
            ])
            .args([
                "--seconds",
                "5",
                "--json",
                "--approve",
                &id,
                "--out",
                "got.mp4",
            ])
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or(Value::Null);
        assert_eq!(o.status.code(), Some(1), "{v}");
        let msg = v["error"]["message"].as_str().unwrap_or("");
        assert!(
            msg.contains("kling-2.6-pro") && msg.contains("list") && msg.contains("Accepted:"),
            "{v}"
        );
        assert!(!e.dir.path().join("got.mp4").exists(), "nothing is written");
        let opened = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(
            !opened.contains(" -i "),
            "FFmpeg was given a file: {opened}"
        );
        assert!(!opened.contains("secret-target"), "{opened}");
    }
    assert_eq!(
        e.submits(),
        1,
        "the job is on record: the rerun fetched the same result, with no second charge"
    );
}

/// A generated scene's own first frame (`generate.image`) that is a list under a picture's name: exit 2 at the plan
/// and at the run, nothing is sent to a row, and FFmpeg and ffprobe never get the list (`docs/specs/media-inputs.md`).
#[cfg(unix)]
#[test]
fn a_scene_image_that_is_a_list_is_refused_before_any_row_is_called() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret-target.mp4");
    std::fs::write(&secret, clip(&ff, "testsrc2=size=160x90:rate=24", 1.0)).unwrap();
    std::fs::write(
        e.dir.path().join("list-frame.png"),
        format!("ffconcat version 1.0\nfile '{}'\n", secret.display()),
    )
    .unwrap();
    let b = serde_json::json!({"scenes": [
        {"script": "The desert is quiet at dawn."},
        {"script": "Then the oasis comes alive with birds.",
         "generate": {"prompt": "aerial over an oasis", "image": "list-frame.png"}},
    ]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let (rec, log) = common::record(&ff, e.dir.path());
    for extra in [&["--plan"][..], &["--max-spend", "5"]] {
        let o = common::bin()
            .current_dir(e.dir.path())
            .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
            .env("SCRIPTVOX_FFMPEG", &rec)
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args(["make", "--brief", "b.json", "--json"])
            .args(extra)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or(Value::Null);
        assert_eq!(o.status.code(), Some(2), "{extra:?}: {v}");
        let msg = v["error"]["message"].as_str().unwrap_or("");
        assert!(
            msg.contains("list-frame.png")
                && msg.contains("an ffconcat list")
                && msg.contains("Accepted:"),
            "{v}"
        );
    }
    assert_eq!(e.submits(), 0, "no row was called");
    let opened = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(!opened.contains("list-frame.png"), "{opened}");
    assert!(!opened.contains("secret-target"), "{opened}");
}

/// A clip in the store stays on the row that made it when that row's own service is off: the plan says "already
/// made" at $0, and no other row is bought in its place. Only a shot that must still be made asks the service, and
/// then a row that does not answer is not chosen silently (docs/specs/reel-gaps.md).
#[test]
fn a_clip_in_the_store_stays_on_its_row_when_the_service_is_off() {
    if common::ready().is_none() {
        return;
    }
    let e = env();
    // No voice: the test is about the clip, and needs no worker.
    let brief = |prompt: &str| {
        let b = serde_json::json!({"tts": "none", "lang": "en", "scenes": [
            {"script": "The desert is quiet at dawn."},
            {"script": "Then the oasis comes alive with birds.", "generate": {"prompt": prompt}},
        ]});
        std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    };
    brief("aerial over an oasis");
    let up = format!("http://127.0.0.1:{}", e.fake.port);
    let run = |base: &str, extra: &[&str]| {
        let p = e.dir.path();
        let mut c = common::bin();
        c.current_dir(p)
            .env("SCRIPTVOX_DATA", p.join("data"))
            .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
            .env("SCRIPTVOX_FAL_BASE", base)
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            // A paid row has a key too: the row that would be bought in place of the free one.
            .env("FAL_KEY", "test-fal-key")
            .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .env_remove("HTTPS_PROXY")
            .env_remove("ALL_PROXY")
            .args(["make", "--brief", "b.json", "--json"])
            .args(extra);
        let o = c.output().unwrap();
        (
            o.status.code().unwrap_or(-1),
            serde_json::from_slice::<Value>(&o.stdout).unwrap_or(Value::Null),
        )
    };
    let gen = |v: &Value| {
        v["stages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["stage"] == "generate")
            .unwrap()
            .clone()
    };
    let (code, v) = run(&up, &["--out", "one.mp4"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 1);
    // The service is off. The clip is in the store: the same row, no charge, no finding, and no stop.
    let down = "http://127.0.0.1:9";
    let (code, plan) = run(down, &["--plan"]);
    assert_eq!(code, 0, "{plan}");
    let g = gen(&plan);
    assert_eq!(g["tool"], "video.gen.wan22-ti2v-5b-self", "{plan}");
    assert!(
        g["explain"].as_str().unwrap().contains("already made"),
        "{g}"
    );
    assert_eq!(plan["metrics"]["cost_usd"], 0.0);
    let findings = plan["findings"].as_array().unwrap();
    assert!(findings.iter().all(|f| f["gate"] != "services"), "{plan}");
    let (code, v) = run(down, &["--out", "two.mp4"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 1, "the clip came from the store");
    // Another shot must be made: the row whose service does not answer is not used, and the plan says so.
    brief("a camel walks over a dune");
    let (_, plan) = run(down, &["--plan"]);
    assert_ne!(gen(&plan)["tool"], "video.gen.wan22-ti2v-5b-self", "{plan}");
    let said = plan["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "services")
        .unwrap_or_else(|| panic!("no finding: {plan}"));
    assert!(
        said["detail"]
            .as_str()
            .unwrap()
            .contains("wan22-ti2v-5b-self"),
        "{said}"
    );
}

/// Row score: brief `prefer` decides the video row, the plan shows the score parts, and `providers --rank` lists the
/// rows in the same order (docs/specs/row-score.md).
#[test]
fn prefer_picks_the_row_by_price_speed_or_quality() {
    let e = env();
    // Only kling-2.6-pro has a measured time; grok-imagine passed every clip check and the cheapest row none.
    let gen = e.dir.path().join("gen.toml");
    let rows = std::fs::read_to_string(&gen).unwrap().replacen(
        "name = \"kling-2.6-pro\"\n",
        "name = \"kling-2.6-pro\"\ntakes_s = 20\n",
        1,
    );
    std::fs::write(&gen, rows).unwrap();
    let data = e.dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("clip-checks.json"),
        r#"{"grok-imagine": [6, 0], "mischief-2": [0, 6]}"#,
    )
    .unwrap();
    let pick = |prefer: Option<&str>| {
        let mut b = serde_json::json!({"scenes": [
            {"script": "The desert is quiet at dawn."},
            {"script": "Then the oasis comes alive with birds.", "generate": {"prompt": "aerial over an oasis"}},
        ]});
        if let Some(p) = prefer {
            b["prefer"] = p.into();
        }
        std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
        let (code, v) = e.cli(&["make", "--brief", "b.json", "--plan"]);
        assert_eq!(code, 0, "{v}");
        let g = v["stages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["stage"] == "generate")
            .unwrap()
            .clone();
        (
            g["tool"].as_str().unwrap().to_string(),
            g["explain"].as_str().unwrap().to_string(),
        )
    };
    // The default is today's pick.
    let (tool, why) = pick(None);
    assert_eq!(tool, "video.gen.mischief-2");
    assert!(why.contains("; picked: the cheapest of "), "{why}");
    assert!(why.contains("clip checks 0 of 6 passed"), "{why}");
    assert_eq!(pick(Some("price")).0, tool);
    let (tool, why) = pick(Some("speed"));
    assert_eq!(tool, "video.gen.kling-2.6-pro", "{why}");
    assert!(
        why.contains("the fastest of ") && why.contains("takes about 20 s"),
        "{why}"
    );
    let (tool, why) = pick(Some("quality"));
    assert_eq!(tool, "video.gen.grok-imagine", "{why}");
    assert!(why.contains("clip checks 6 of 6 passed"), "{why}");
    // A word that is not a choice stops the plan.
    std::fs::write(
        e.dir.path().join("b.json"),
        r#"{"prefer": "cheap", "scenes": [{"script": "x", "generate": {"prompt": "y"}}]}"#,
    )
    .unwrap();
    let (code, _) = e.cli(&["make", "--brief", "b.json", "--plan"]);
    assert_eq!(code, 2);
    // The list an agent chooses from: best first, with the score parts.
    let first = |prefer: &str| {
        let (code, v) = e.cli(&[
            "providers",
            "--kind",
            "video",
            "--ready",
            "--rank",
            "--prefer",
            prefer,
        ]);
        assert_eq!(code, 0, "{v}");
        let g = &v["generators"][0];
        assert!(g["score"]["usd_per_s"].is_number(), "{g}");
        g["name"].as_str().unwrap().to_string()
    };
    assert_eq!(first("speed"), "kling-2.6-pro");
    assert_eq!(first("quality"), "grok-imagine");
    let (code, _) = e.cli(&["providers", "--rank", "--prefer", "cheap"]);
    assert_eq!(code, 2);
}

/// `dub --to`: speech to text (a paid row), the translation (a text row) and the dub as one command with one plan.
/// Nothing is sent before the approval; one `--approve` runs all three; a rerun takes the translated lines again
/// (`docs/specs/dub.md`, "One step").
#[test]
fn dub_to_runs_speech_translation_and_voice_on_one_approval() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let p = e.dir.path();
    common::ffmpeg(
        &ff,
        p,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=30:d=4",
            "-f",
            "lavfi",
            "-i",
            "sine=f=500:d=4",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
            "-y",
            "src.mp4",
        ],
    );
    let base = format!("http://127.0.0.1:{}", e.fake.port);
    let (code, v) = scriptvox(&[
        "connect",
        "local",
        "--url",
        &base,
        "--text",
        "--model",
        "fake-model",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    let chats = || e.fake.chats.load(Ordering::SeqCst);
    let dub = [
        "dub",
        "src.mp4",
        "--to",
        "ar",
        "--base-sound",
        "none",
        "--json",
    ];
    let (code, plan) = scriptvox(&[&dub[..], &["--plan"]].concat());
    assert_eq!(code, Some(0), "{plan}");
    let id = plan["plan_id"].as_str().unwrap().to_string();
    assert!(
        !p.join(".scriptvox/dub").exists(),
        "a paid plan uses sample lines in memory"
    );
    assert_eq!(plan["stages"][0]["stage"], "speech", "{plan}");
    assert_eq!(plan["stages"][0]["cost_is"], "exact", "{plan}");
    assert!(
        plan["metrics"]["cost_usd"].as_f64().unwrap() > 0.0,
        "{plan}"
    );
    assert!(
        plan["next"]
            .to_string()
            .contains(&format!("--approve {id}")),
        "{plan}"
    );
    // No approval, or one for another plan: exit 4, nothing heard, nothing translated.
    for extra in [vec![], vec!["--approve", "plan_0000"]] {
        let (code, v) = scriptvox(&[&dub[..], &extra[..]].concat());
        assert_eq!(code, Some(4), "{v}");
        assert_eq!(v["plan_id"], id.as_str(), "the same plan as --plan: {v}");
    }
    assert_eq!((e.submits(), chats()), (0, 0));
    let (code, v) = scriptvox(&[&dub[..], &["--approve", &id]].concat());
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(
        (e.submits(), chats()),
        (1, 1),
        "one approval ran the paid speech row and the text row: {v}"
    );
    let translated = v["artifacts"]["translated"].as_str().unwrap();
    let t: Value =
        serde_json::from_str(&std::fs::read_to_string(p.join(translated)).unwrap()).unwrap();
    assert_eq!(
        t["lines"][0]["text"], "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}",
        "{t}"
    );
    assert_eq!(t["lines"][0]["start"], 0.0, "{t}");
    assert!(
        p.join(v["artifacts"]["lines"].as_str().unwrap()).is_file(),
        "{v}"
    );
    assert!(
        Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file(),
        "{v}"
    );
    assert!(v["next"][0].as_str().unwrap().contains("--lines"), "{v}");
    let speech = plan["stages"][0]["cost_usd"].as_f64().unwrap();
    assert!(
        v["metrics"]["cost_usd"].as_f64().unwrap() >= speech,
        "the speech part is counted: {v}"
    );
    assert!(
        v["needs_input"].as_array().is_none_or(|n| n.is_empty()),
        "a finished dub asks nothing: {v}"
    );
    // Again: the translated lines are taken as they are (an agent may have fixed one), no new call.
    let (code, v) = scriptvox(&[&dub[..], &["--approve", &id]].concat());
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["metrics"]["translated_reused"], true, "{v}");
    assert_eq!(chats(), 1);
}

/// The 2 Dec real run: step 3 of `dub --to` stopped with SVX_LINES_TOO_LONG. Now the text row is asked once to cut
/// exactly those lines to their `budget_chars`, and the dub runs again; still over: the same exit, both files named.
/// The stub voice speaks 0.35 s a word, and the 1 s video leaves the line about 1 s.
#[test]
fn dub_to_asks_the_text_row_once_to_cut_a_line_the_voice_reads_too_long() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let scriptvox = paid_runner(&e, &ff);
    let p = e.dir.path();
    for name in ["a.mp4", "b.mp4"] {
        common::ffmpeg(
            &ff,
            p,
            &[
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=640x360:rate=30:d=1",
                "-f",
                "lavfi",
                "-i",
                "sine=f=500:d=1",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
                "-y",
                name,
            ],
        );
    }
    let base = format!("http://127.0.0.1:{}", e.fake.port);
    let (code, v) = scriptvox(&[
        "connect",
        "local",
        "--url",
        &base,
        "--text",
        "--model",
        "fake-model",
        "--json",
    ]);
    assert_eq!(code, Some(0), "{v}");
    let long = "{\"lines\": [\"\u{0643}\u{0644}\u{0645}\u{0629} \u{0643}\u{0644}\u{0645}\u{0629} \u{0643}\u{0644}\u{0645}\u{0629} \u{0643}\u{0644}\u{0645}\u{0629} \u{0643}\u{0644}\u{0645}\u{0629} \u{0643}\u{0644}\u{0645}\u{0629}\"]}";
    let short = "{\"lines\": [\"\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}\"]}";
    let chats = || e.fake.chats.load(Ordering::SeqCst);
    let run = |video: &str| {
        let dub = ["dub", video, "--to", "ar", "--base-sound", "none", "--json"];
        let (code, plan) = scriptvox(&[&dub[..], &["--plan"]].concat());
        assert_eq!(code, Some(0), "{plan}");
        assert!(
            plan["stages"][1]["cost_is"]
                .as_str()
                .unwrap()
                .contains("shorten"),
            "the extra ask is in the translate part: {plan}"
        );
        let id = plan["plan_id"].as_str().unwrap().to_string();
        scriptvox(&[&dub[..], &["--approve", &id]].concat())
    };
    // A long line, then a short one: two text calls, one dub.
    *e.fake.chat_answers.lock().unwrap() = vec![long.into(), short.into()];
    let (code, v) = run("a.mp4");
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(chats(), 2, "{v}");
    assert_eq!(
        v["metrics"]["shortened_lines"],
        serde_json::json!([1]),
        "{v}"
    );
    let t: Value = serde_json::from_str(
        &std::fs::read_to_string(p.join(v["artifacts"]["translated"].as_str().unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(
        t["lines"][0]["text"], "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}",
        "{t}"
    );
    assert!(
        Path::new(v["artifacts"]["video"].as_str().unwrap()).is_file(),
        "{v}"
    );
    // Still too long after the cut: the same exit and code, and both files named.
    *e.fake.chat_answers.lock().unwrap() = vec![long.into(), long.into()];
    let (code, v) = run("b.mp4");
    assert_eq!(code, Some(3), "{v}");
    assert_eq!(v["error"]["code"], "SVX_LINES_TOO_LONG", "{v}");
    // About 2x in a 1 s video: past what a picture slowed to 0.8 makes room for (licence row 5).
    assert!(v.get("slow_picture").is_some_and(|s| s.is_null()), "{v}");
    assert_eq!(chats(), 4, "one cut ask only: {v}");
    for k in ["translated", "translated_long", "lines"] {
        assert!(
            p.join(v["artifacts"][k].as_str().unwrap()).is_file(),
            "{k}: {v}"
        );
    }
}

/// `rank` (docs/specs/rank.md): picks and clip checks order the rows of a kind, with the results counted and a low
/// confidence note; bad rows, winners and match ids are exit 2. No network: `rank pick --a --b` stores picks only.
#[test]
fn rank_orders_rows_from_picks_and_clip_checks() {
    let e = env();
    let data = e.dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("clip-checks.json"), r#"{"grok-imagine": [2, 0]}"#).unwrap();
    let pick = |a: &str, b: &str, w: &str| {
        e.cli(&[
            "rank",
            "pick",
            "--a",
            a,
            "--b",
            b,
            "--winner",
            w,
            "--why",
            "sharper hands",
            "--by",
            "agent",
        ])
    };
    for _ in 0..2 {
        let (code, v) = pick("kling-2.6-pro", "grok-imagine", "a");
        assert_eq!(code, 0, "{v}");
    }
    let (code, v) = e.cli(&["rank", "--kind", "video"]);
    assert_eq!(code, 0, "{v}");
    let rows = v["rankings"][0]["rows"].as_array().unwrap();
    assert_eq!(rows[0]["row"], "kling-2.6-pro", "{v}");
    assert_eq!(rows[0]["wins"], 2);
    assert_eq!(rows[1]["row"], "grok-imagine");
    assert_eq!(rows[1]["clip_checks"]["passed"], 2);
    assert_eq!(rows[1]["results"], 4);
    assert!(
        rows[1]["confidence"]
            .as_str()
            .unwrap()
            .starts_with("low: 4"),
        "{v}"
    );
    assert!(rows[0]["usd_per_s"].is_number());
    // Voice rows are engine:id; a duel refuses a video row before it makes anything.
    let (code, v) = e.cli(&[
        "rank",
        "duel",
        "kling-2.6-pro",
        "grok-imagine",
        "--text",
        "Hi.",
    ]);
    assert_eq!(code, 2, "{v}");
    // Each bad call says `rank` in its answer, so clap did not refuse it for a missing field.
    for bad in [
        [
            "--a",
            "nope",
            "--b",
            "grok-imagine",
            "--winner",
            "a",
            "--by",
            "agent",
        ],
        [
            "--a",
            "kling-2.6-pro",
            "--b",
            "kokoro-rust:af_heart",
            "--winner",
            "a",
            "--by",
            "agent",
        ],
        [
            "m_none", "--winner", "a", "--by", "agent", "--why", "x", "--json",
        ],
        [
            "--a",
            "kling-2.6-pro",
            "--b",
            "grok-imagine",
            "--winner",
            "c",
            "--by",
            "agent",
        ],
        [
            "--a",
            "kling-2.6-pro",
            "--b",
            "grok-imagine",
            "--winner",
            "a",
            "--by",
            "someone",
        ],
    ] {
        let mut args = vec!["rank", "pick"];
        args.extend(bad);
        if !args.contains(&"--why") {
            args.extend(["--why", "x"]);
        }
        let (code, v) = e.cli(&args);
        assert_eq!(code, 2, "{args:?}");
        assert_eq!(v["command"], "rank", "{args:?}: {v}");
    }
    assert_eq!(e.cli(&["rank", "--kind", "nope"]).0, 2);
    // The hint names `--by`, which pick needs (eval 3 Dec: the hint without it was exit 2).
    assert!(e.cli(&["rank"]).1["next"].to_string().contains("--by"));
    // `--by` is required: no pick is stored as a person's by default.
    let (code, v) = e.cli(&["rank", "pick", "m_none", "--winner", "a", "--why", "x"]);
    assert_eq!(code, 2, "{v}");
    // A duel has no plan: refused, nothing made.
    let (code, v) = e.cli(&[
        "--plan",
        "rank",
        "duel",
        "kokoro-rust:af_heart",
        "kokoro-rust:am_michael",
        "--text",
        "Hi.",
    ]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("no plan"),
        "{v}"
    );
    // An image row has no clip checks: its quality is its win rate.
    let images: Vec<String> = e.cli(&["providers", "--kind", "image"]).1["generators"]
        .as_array()
        .unwrap()
        .iter()
        .take(2)
        .map(|g| g["name"].as_str().unwrap().to_string())
        .collect();
    let (code, v) = pick(&images[0], &images[1], "a");
    assert_eq!(code, 0, "{v}");
    let top = &v["ranking"]["rows"][0];
    assert!(top["clip_checks"].is_null(), "{v}");
    assert_eq!(top["quality"], top["win_rate"], "{v}");
    // A voice pick with no duel, then the same match picked again: the second pick replaces the first and says so.
    let (code, v) = pick("kokoro-rust:af_heart", "kokoro-rust:am_michael", "b");
    assert_eq!(code, 0, "{v}");
    let id = v["match"]["id"].as_str().unwrap().to_string();
    let (code, v) = e.cli(&[
        "rank", "pick", &id, "--winner", "a", "--why", "clearer", "--by", "person",
    ]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["findings"][0]["gate"], "rank", "{v}");
    assert_eq!(
        v["ranking"]["rows"][0]["row"], "kokoro-rust:af_heart",
        "{v}"
    );
    let (_, v) = e.cli(&["rank"]);
    let kinds: Vec<&str> = v["rankings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["image", "video", "voice"], "{v}");
}

/// docs/specs/chain.md: 20 s on a row of 5 s clips is a chain of 4 jobs, one after another; each job after the first
/// starts from the last frame of the one before, and the joined clip runs about 20 s. A rerun pays nothing again.
#[test]
fn a_long_shot_on_a_short_row_is_a_chain_of_clips_from_each_last_frame() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let e = env();
    let gen = |extra: &[&str]| {
        let o = common::bin()
            .current_dir(e.dir.path())
            .env("SCRIPTVOX_GENERATORS", e.dir.path().join("gen.toml"))
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("SCRIPTVOX_CONFIG", e.dir.path().join("cfg"))
            .env("SCRIPTVOX_DATA", e.dir.path().join("data"))
            .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
            .env("FAL_KEY", "test-fal-key")
            .env_remove("CLAUDECODE")
            .args([
                "generate",
                "--prompt",
                "a dhow sails along the coast",
                "--json",
            ])
            .args(extra)
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or(Value::Null);
        (o.status.code().unwrap_or(-1), v)
    };
    let row = ["--model", "fastwan22-self", "--seconds", "20"];
    // The plan: 4 segments, one line each, not at once, and the drift warning.
    let (code, v) = gen(&[&row[..], &["--plan"]].concat());
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["chain"]["segments"], 4, "{v}");
    assert_eq!(v["chain"]["seconds_each"], 5.0, "{v}");
    assert_eq!(v["chain"]["at_once"], false, "{v}");
    assert_eq!(v["chain"]["jobs"][3], "clip_seg4", "{v}");
    let stages: Vec<&str> = v["stages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["stage"].as_str().unwrap())
        .collect();
    assert_eq!(stages, ["generate", "chain", "chain", "chain"], "{v}");
    let drift = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["gate"] == "chain");
    assert!(
        drift.is_some_and(|f| f["detail"].as_str().unwrap().contains("drift")),
        "{v}"
    );
    // A single clip on the same row is another plan.
    let (_, one) = gen(&["--model", "fastwan22-self", "--seconds", "5", "--plan"]);
    assert_ne!(one["plan_id"], v["plan_id"]);
    assert!(one.get("chain").is_none(), "{one}");
    // Exercise a text-only overlay now that Seedance also supports image starts.
    let path = e.dir.path().join("gen.toml");
    std::fs::write(
        &path,
        std::fs::read_to_string(&path)
            .unwrap()
            .replace("i2v = \"bytedance/seedance-2.0/image-to-video\"", ""),
    )
    .unwrap();
    let (code, v) = gen(&["--model", "seedance-2-fal", "--seconds", "20", "--plan"]);
    assert_eq!(code, 2, "{v}");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no image to video"),
        "{v}"
    );
    let (code, v) = gen(&["--model", "fastwan22-self", "--seconds", "31", "--plan"]);
    assert_eq!(code, 2, "{v}");
    assert_eq!(e.submits(), 0);

    // Four different clips, so each last frame is its own.
    *e.fake.clips.lock().unwrap() = [
        "testsrc2=size=360x640:rate=24",
        "testsrc=size=360x640:rate=24",
        "rgbtestsrc=size=360x640:rate=24",
        "smptehdbars=size=360x640:rate=24",
    ]
    .iter()
    .map(|src| clip(&ff, src, 5.0))
    .collect();
    let (code, v) = gen(&row);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 4, "{v}");
    let sent = e.fake.sent.lock().unwrap().clone();
    let run = e
        .dir
        .path()
        .join(".scriptvox/runs")
        .join(v["run_id"].as_str().unwrap());
    assert!(
        sent[0].0.contains("/t2v "),
        "segment 1 from the prompt: {}",
        sent[0].0
    );
    assert!(sent[0].1.get("image_url").is_none());
    use base64::Engine;
    let mut frames = Vec::new();
    for (k, (line, body)) in sent.iter().enumerate().take(4).skip(1) {
        assert!(
            line.contains("/i2v "),
            "segment {} by image to video: {}",
            k + 1,
            line
        );
        assert!(
            body["prompt"].as_str().unwrap().contains("continues"),
            "{}",
            body
        );
        let uri = body["image_url"].as_str().unwrap();
        let png = base64::engine::general_purpose::STANDARD
            .decode(uri.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let last = std::fs::read(run.join(format!("clip_seg{k}_last.png"))).unwrap();
        assert_eq!(
            png,
            last,
            "segment {} starts from the last frame of segment {k}",
            k + 1
        );
        frames.push(png);
    }
    assert!(
        frames[0] != frames[1] && frames[1] != frames[2],
        "each last frame is its own"
    );
    // The last frame of segment 1 is the clip's real last frame (frame 120 of 5 s at 24 fps, not one before it).
    let first = clip(&ff, "testsrc2=size=360x640:rate=24", 5.0);
    std::fs::write(e.dir.path().join("seg1.mp4"), first).unwrap();
    let want = e.dir.path().join("want.png");
    common::ffmpeg(
        &ff,
        e.dir.path(),
        &[
            "-i",
            "seg1.mp4",
            "-vf",
            "select=eq(n\\,119)",
            "-frames:v",
            "1",
            want.to_str().unwrap(),
        ],
    );
    assert_eq!(
        common::frame(&ff, &want, 0.0, (360, 640)),
        common::frame(&ff, &run.join("clip_seg1_last.png"), 0.0, (360, 640))
    );
    let out = Path::new(v["artifacts"]["video"].as_str().unwrap());
    let secs: f64 = common::probe(&ff, out, "v:0", "format=duration")
        .parse()
        .unwrap();
    assert!((secs - 20.0).abs() < 0.3, "about 20 s: {secs}");
    assert_eq!(v["metrics"]["seconds"], 20.0, "{v}");
    assert_eq!(v["chain"]["segments"], 4, "{v}");
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["gate"] == "chain"),
        "{v}"
    );
    // A rerun resumes every segment: no new job.
    let (code, v) = gen(&row);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 4, "{v}");
}

/// The same chain from a brief: `generate.seconds` above the row's longest clip.
#[test]
fn a_brief_scene_longer_than_its_row_is_made_as_a_chain() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let w = common::Env::new(&ff);
    common::copy_dir(&w.dir.path().join("worker"), &e.dir.path().join("worker"));
    std::fs::copy(
        w.dir.path().join("voice.mp3"),
        e.dir.path().join("voice.mp3"),
    )
    .unwrap();
    let b = serde_json::json!({"scenes": [
        {"script": "A dhow sails at dawn.", "generate": {"prompt": "the dhow glides right", "model": "fastwan22-self", "seconds": 12}},
    ]});
    std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
    let p = e.dir.path();
    let other = fake();
    let make = |extra: &[&str]| {
        let mut c = common::bin();
        common::shared_uv(&mut c);
        c.current_dir(p)
            .env("SCRIPTVOX_WORKER_SRC", p.join("worker"))
            .env("SCRIPTVOX_DATA", p.join("data"))
            .env("STUB_AUDIO", p.join("voice.mp3"))
            .env("STUB_MODE", "ok")
            .env("SCRIPTVOX_GENERATORS", p.join("gen.toml"))
            // Two servers (`bases`): the chain goes to the first that answers, and names it (eval 5 Dec).
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!(
                    "http://127.0.0.1:{},http://127.0.0.1:{}",
                    e.fake.port, other.port
                ),
            )
            .env("SCRIPTVOX_CONFIG", p.join("cfg"))
            .env("SCRIPTVOX_SELFHOST_KEY", "test-fal-key")
            .env_remove("FAL_KEY")
            .env_remove("CLAUDECODE")
            .args(["make", "--brief", "b.json", "--json"])
            .args(extra);
        let o = c.output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap_or(Value::Null);
        (o.status.code().unwrap_or(-1), v)
    };
    let (code, v) = make(&["--plan"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["chains"][0]["segments"], 3, "{v}");
    assert_eq!(v["chains"][0]["jobs"][2], "scene1_seg3", "{v}");
    let chain = v["stages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["stage"] == "chain")
        .count();
    assert_eq!(chain, 2, "{v}");
    let (code, v) = make(&[]);
    assert_eq!(code, 0, "{v}");
    // Three segments, then make listens to its video (the test rows include a free STT row).
    assert_eq!(e.submits(), 4, "{v}");
    let sent = e.fake.sent.lock().unwrap().clone();
    assert!(
        sent[1].0.contains("/i2v ") && sent[2].0.contains("/i2v "),
        "{sent:?}"
    );
    let run = p
        .join(".scriptvox/runs")
        .join(v["run_id"].as_str().unwrap());
    let joined = run.join("scene1.mp4");
    let secs: f64 = common::probe(&ff, &joined, "v:0", "format=duration")
        .parse()
        .unwrap();
    assert!((secs - 12.0).abs() < 0.3, "about 12 s: {secs}");
    let timed = &v["metrics"]["generate"][0];
    assert_eq!(timed["server"], 1, "{v}");
    assert_eq!(
        timed["base"],
        format!("http://127.0.0.1:{}", e.fake.port),
        "{v}"
    );
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["gate"] == "chain"),
        "{v}"
    );
}

#[test]
fn fal_dec_refusal_releases_once_and_uncertain_charges_stay_bound() {
    for mode in [Mode::RefusedBalance, Mode::Locked] {
        let e = env();
        e.set(mode);
        let (code, v) = e.approved(&[]);
        assert_ne!(code, 0);
        assert!(
            v.to_string().contains(if mode == Mode::Locked {
                "locked"
            } else {
                "Exhausted balance"
            }),
            "{v}"
        );
        e.set(Mode::Normal);
        for _ in 0..2 {
            let (code, v) = e.approved(&[]);
            assert_eq!(code, 0, "{v}");
        }
        assert_eq!(e.submits(), if mode == Mode::Locked { 1 } else { 2 });
    }
}

#[test]
fn fal_dec_unconfirmed_never_rebuys_or_echoes_prompts() {
    for mode in [Mode::Locked, Mode::Blocked, Mode::Echo] {
        let e = env();
        e.set(mode);
        for _ in 0..2 {
            let (code, v) = e.approved(&[]);
            assert_eq!(code, 6, "{v}");
            let msg = v.to_string();
            assert_eq!(msg.contains("account locked"), mode == Mode::Locked, "{v}");
            assert_eq!(msg.contains("Exhausted balance"), mode == Mode::Locked);
            assert!(msg.contains("--prompt"));
        }
        let (_, old) = e.run(&["--plan"]);
        let args = [
            "generate",
            "--model",
            "kling-2.6-pro",
            "--prompt",
            "oasis take two",
            "--seconds",
            "5",
        ];
        let (code, _) =
            e.cli(&[&args[..], &["--approve", old["plan_id"].as_str().unwrap()]].concat());
        assert_ne!(code, 0);
        assert_eq!(e.submits(), 1);
    }
}

#[test]
fn fal_dec_timeout_keeps_the_status_job() {
    let e = env();
    e.set(Mode::DelayedStatus);
    let (code, v) = e.approved(&["--wait-s", "2"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.submits(), 1);
}

#[test]
fn fal_dec_direct_cast_is_one_paid_request() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let run = paid_runner(&e, &ff);
    let dir = e.dir.path();
    std::fs::write(dir.join("a.png"), e.fake.still.lock().unwrap().clone()).unwrap();
    let brief = serde_json::json!({"tts":"none","characters":[{"name":"robot","kind":"object","file":"a.png"},{"name":"city","kind":"place","file":"a.png"}],
        "scenes":[{"seconds":5,"generate":{"model":"flux-3.1-video-fast-fal","prompt":"image 1 walks through image 2","seconds":5}}]});
    let mut crowded = brief.clone();
    crowded["characters"] = serde_json::json!((0..9)
        .map(|n| serde_json::json!({"name":format!("robot{n}"),"file":"a.png"}))
        .collect::<Vec<_>>());
    std::fs::write(dir.join("b.json"), crowded.to_string()).unwrap();
    let (code, refused) = run(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(code, Some(2), "{refused}");
    assert!(
        refused
            .to_string()
            .contains("9 reference pictures exceed the limit of 8"),
        "{refused}"
    );
    assert_eq!(e.submits(), 0);
    std::fs::write(dir.join("b.json"), brief.to_string()).unwrap();
    let (_, plan) = run(&["make", "--brief", "b.json", "--json", "--plan"]);
    assert!(
        plan.to_string()
            .contains("2 reference pictures sent directly (+$0.05)"),
        "{plan}"
    );
    assert_eq!(plan["metrics"]["cost_usd"], 0.55, "{plan}");
    let (code, v) = run(&[
        "make",
        "--brief",
        "b.json",
        "--json",
        "--approve",
        plan["plan_id"].as_str().unwrap(),
    ]);
    assert_eq!(code, Some(0), "{v}");
    let sent = e.fake.sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].0.contains("/fast/reference-to-video"));
    assert_eq!(sent[0].1["image_urls"].as_array().unwrap().len(), 2);
}

#[test]
fn fal_dec_budget_and_inputs_before_submit() {
    let e = env();
    for (name, expected) in [
        ("nano-banana-3-fal", "--max-spend"),
        ("nano-banana-3-edit-fal", "--image"),
        ("sonilo-video-to-music-fal", "--video"),
        ("mirelo-sfx-2.1-video-fal", "--video"),
    ] {
        let mut args = vec!["generate", "--model", name, "--prompt", "river", "--plan"];
        if name.contains("edit") {
            args.extend(["--max-spend", "1"])
        }
        let (code, v) = e.cli(&args);
        assert_eq!(code, 2, "{v}");
        assert!(v.to_string().contains(expected), "{v}");
    }
    for (name, price) in [
        ("lyria-3.5-fal", 0.10),
        ("seedance-2.6-fal", 2.53),
        ("seedance-2.6-flash-fal", 1.02),
        ("happy-wan-fal", 0.50),
    ] {
        let (code, v) = e.cli(&[
            "generate",
            "--model",
            name,
            "--prompt",
            "river",
            "--seconds",
            "5",
            "--plan",
        ]);
        assert_eq!(code, 0, "{v}");
        assert_eq!(v["metrics"]["cost_usd"], price, "{v}");
    }
    assert_eq!(e.submits(), 0);
}

#[test]
fn mischief_uploads_both_frames_only_after_approval() {
    let e = env();
    std::fs::write(e.dir.path().join("frame.png"), b"\x89PNG\r\n\x1a\nbytes").unwrap();
    let args = [
        "generate",
        "--model",
        "mischief-2",
        "--prompt",
        "walk",
        "--seconds",
        "5",
        "--image",
        "frame.png",
        "--last-image",
        "frame.png",
    ];
    let (_, plan) = e.cli(&[&args[..], &["--plan"]].concat());
    assert!(plan.to_string().contains("uploaded to fal"), "{plan}");
    assert_eq!(plan["metrics"]["cost_usd"], 0.1, "{plan}");
    for (mode, msg) in [
        (Mode::InitError, "HTTP 403"),
        (Mode::PutError, "HTTP 503"),
        (Mode::UnsafePut, "unsafe address"),
    ] {
        e.set(mode);
        let (code, v) =
            e.cli(&[&args[..], &["--approve", plan["plan_id"].as_str().unwrap()]].concat());
        assert_ne!(code, 0);
        assert!(
            v.to_string().contains(msg) && !v.to_string().contains("private"),
            "{v}"
        );
        assert_eq!(e.submits(), 0);
    }
    e.set(Mode::Normal);
    let (code, v) = e.cli(&[&args[..], &["--approve", plan["plan_id"].as_str().unwrap()]].concat());
    assert_eq!(code, 0, "{v}");
    let db = rusqlite::Connection::open(e.dir.path().join(".scriptvox/state.db")).unwrap();
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM ledger", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
    let sent = e.fake.sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let body = &sent[0].1;
    for field in ["image_url", "end_image_url"] {
        assert_eq!(
            body[field],
            format!("http://127.0.0.1:{}/frame.png", e.fake.port)
        );
    }
    assert_eq!(body["audio"], false);
    assert_eq!(body["prompt_processing"], "original");
    assert_eq!(body["duration"], 5);
}

#[test]
fn generated_sound_under_is_priced_and_mixed() {
    let Some(ff) = common::ready() else { return };
    let e = env();
    let run = runner_with_processors(&e, &ff, ("FAL_KEY", "test-fal-key"), true);
    let dir = e.dir.path();
    let silent = e.fake.clip.lock().unwrap().clone();
    let original = clip(
        &ff,
        "testsrc2=size=360x640:rate=24[out0];sine=frequency=800:sample_rate=48000[out1]",
        5.,
    );
    *e.fake.clips.lock().unwrap() = vec![original, silent.clone(), silent];
    let path = dir.join("b.json");
    let mut b = serde_json::json!({"tts":"none","scenes":[{"seconds":5,"sound":"under","generate":{"model":"kling-2.6-pro","prompt":"rain","seconds":5}}]});
    std::fs::write(&path, b.to_string()).unwrap();
    let (_, k) = run(&["plan", "--brief", "b.json", "--json"]);
    assert_eq!(k["metrics"]["cost_usd"], 0.7, "{k}");
    b["scenes"][0]["generate"]["model"] = "mischief-2".into();
    b["smooth"] = true.into();
    b["upscale"] = true.into();
    std::fs::write(&path, b.to_string()).unwrap();
    let (_, plan) = run(&["make", "--brief", "b.json", "--plan", "--json"]);
    assert_eq!(plan["metrics"]["cost_usd"], 0.1, "{plan}");
    let (code, v) = run(&[
        "make",
        "--brief",
        "b.json",
        "--json",
        "--approve",
        plan["plan_id"].as_str().unwrap(),
    ]);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(e.fake.sent.lock().unwrap()[0].1["audio"], true);
    assert!(e.submits() >= 3);
    let master = dir
        .join(".scriptvox/runs")
        .join(v["run_id"].as_str().unwrap())
        .join("master.wav");
    let wav = std::fs::read(master).unwrap();
    assert!(wav[1024..].iter().any(|&b| b != 0));
}

#[test]
fn generated_sound_missing_warns_in_single_and_chained_clips() {
    let Some(ff) = common::ready() else { return };
    for seconds in [5, 10] {
        let e = env();
        let run = paid_runner(&e, &ff);
        let file = e.dir.path().join("gen.toml");
        let rows = std::fs::read_to_string(&file).unwrap();
        let (prefix, tail) = rows.split_once("name = \"mischief-2\"").unwrap();
        std::fs::write(
            file,
            format!(
                "{prefix}name = \"mischief-2\"{}",
                tail.replacen("durations = [5, 10, 15]", "durations = [5]", 1)
            ),
        )
        .unwrap();
        if seconds == 10 {
            *e.fake.clips.lock().unwrap()=vec![e.fake.clip.lock().unwrap().clone(),clip(&ff,"testsrc2=size=360x640:rate=24[out0];sine=frequency=800:sample_rate=48000[out1]",5.)];
        }
        let b = serde_json::json!({"tts":"none","scenes":[{"seconds":seconds,"sound":"under","generate":{"model":"mischief-2","prompt":"rain","seconds":seconds}}]});
        std::fs::write(e.dir.path().join("b.json"), b.to_string()).unwrap();
        let (_, plan) = run(&["make", "--brief", "b.json", "--plan", "--json"]);
        let (code, v) = run(&[
            "make",
            "--brief",
            "b.json",
            "--json",
            "--approve",
            plan["plan_id"].as_str().unwrap(),
        ]);
        assert_eq!(code, Some(0), "{v}");
        assert_eq!(e.submits(), seconds / 5);
        assert!(
            v["findings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["gate"] == "generated_sound" && f["status"] == "warn"),
            "{v}"
        );
        let master = e
            .dir
            .path()
            .join(".scriptvox/runs")
            .join(v["run_id"].as_str().unwrap())
            .join("master.wav");
        let wav = std::fs::read(master).unwrap();
        assert_eq!(wav[1024..].iter().any(|&b| b != 0), seconds == 10);
    }
}

fn voice_fixture(e: &Env, ff: &str, name: &str, hz: u32, seconds: u32) {
    assert!(std::process::Command::new(ff)
        .current_dir(e.dir.path())
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency={hz}:duration={seconds}:sample_rate=8000"),
            name
        ])
        .status()
        .unwrap()
        .success());
}

#[test]
fn muse_references_need_consent_and_approval_and_keep_list_price() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let e = env();
    voice_fixture(&e, &ff, "amy.mp3", 440, 1);
    let base = [
        "generate",
        "--model",
        "muse-video-2-fal",
        "--prompt",
        "@Image2 speaks with @Audio1",
        "--seconds",
        "5",
        "--image",
        "still-src.png",
        "--ref-image",
        "still-src.png",
    ];
    let args = [&base[..], &["--ref-voice", "amy.mp3"]].concat();
    let (code, v) = e.cli(&args);
    assert_eq!(code, 10, "{v}");
    assert!(v.to_string().contains("consent"));
    assert_eq!(
        e.cli(&["voices", "add", "--sample", "amy.mp3", "--own"]).0,
        0
    );
    let (code, v) = e.cli(&args);
    assert_eq!(code, 4, "{v}");
    assert_eq!(v["metrics"]["cost_usd"], 0.40, "{v}");
    let id = v["plan_id"].as_str().unwrap();
    for (file, seconds) in [("long.wav", 31), ("second.wav", 1)] {
        voice_fixture(&e, &ff, file, 220, seconds);
        assert_eq!(e.cli(&["voices", "add", "--sample", file, "--own"]).0, 0);
    }
    let outside = tempfile::tempdir().unwrap();
    let path = outside.path().join("amy.mp3");
    std::fs::copy(e.dir.path().join("amy.mp3"), &path).unwrap();
    for p in ["still-src.png", "long.wav", path.to_str().unwrap()] {
        let (code, v) = e.cli(&[&base[..], &["--ref-voice", p]].concat());
        assert_eq!(code, 2, "{v}");
    }
    for (flag, file, n) in [
        ("--ref-voice", "amy.mp3", 6),
        ("--ref-image", "still-src.png", 19),
    ] {
        let (code, v) = e.cli(&[&base[..], &[flag, file].repeat(n)].concat());
        assert_eq!(code, 2, "{v}");
    }
    let (code, v) = e.cli(&[&base[..], &["--ref-voice", "second.wav", "--approve", id]].concat());
    assert_eq!(code, 4, "{v}");
    assert!(e.fake.uploads.lock().unwrap().is_empty());
    assert_eq!(e.submits(), 0);
    let (code, v) = e.cli(&[&args[..], &["--approve", id]].concat());
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.fake.uploads.lock().unwrap().len(), 3);
    let sent = e.fake.sent.lock().unwrap();
    assert!(sent[0].0.contains("meta/muse-video-2/reference-to-video"));
    let r = &sent[0].1;
    assert_eq!(r["reference_image_urls"].as_array().unwrap().len(), 2);
    assert_eq!(r["reference_audio_urls"].as_array().unwrap().len(), 1);
    assert!(r.get("image_url").is_none());
    assert_eq!(r["duration"], 5);
    assert_eq!(r["resolution"], "720p");
}

#[test]
fn muse_personas_follow_who_after_the_opening_image() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let e = env();
    let dir = e.dir.path();
    for (name, hz) in [("amy", 220), ("ben", 440)] {
        let file = format!("{name}.wav");
        voice_fixture(&e, &ff, &file, hz, 1);
        let pic = format!("{name}.png");
        let mut bytes = std::fs::read(dir.join("still-src.png")).unwrap();
        bytes.extend(name.as_bytes());
        std::fs::write(dir.join(&pic), bytes).unwrap();
        let add = [
            "persona",
            "add",
            name,
            "--picture",
            &pic,
            "--voice-sample",
            &file,
        ];
        assert_eq!(e.cli(&add).0, 10);
        assert_eq!(e.cli(&["voices", "add", "--sample", &file, "--own"]).0, 0);
        let (code, v) = e.cli(&add);
        assert_eq!(code, 0, "{v}");
    }
    let brief = serde_json::json!({"tts":"none","characters":[{"persona":"amy"},{"persona":"ben"}],"scenes":[{"seconds":5,"generate":{"prompt":"A conversation","model":"muse-video-2-fal","who":["ben","amy"],"image":"still-src.png"}}]});
    std::fs::write(dir.join("cast.json"), brief.to_string()).unwrap();
    let inline = serde_json::json!({"tts":"none","scenes":[{"seconds":5,"generate":{"prompt":"@Image2 talks with @Audio1","model":"muse-video-2-fal","image":"still-src.png","ref_images":["amy.png"],"ref_voices":["amy.wav"]},"sound":"under"}]});
    std::fs::write(dir.join("inline.json"), inline.to_string()).unwrap();
    let (code, v) = e.cli(&["make", "--brief", "inline.json"]);
    assert_eq!(code, 4, "{v}");
    // A character can replace a saved sample. The replacement needs its own consent.
    voice_fixture(&e, &ff, "other.wav", 660, 1);
    let mut changed = brief.clone();
    changed["characters"][0]["voice_sample"] = serde_json::json!("other.wav");
    std::fs::write(dir.join("changed.json"), changed.to_string()).unwrap();
    let (code, v) = e.cli(&["make", "--brief", "changed.json"]);
    assert_eq!(code, 10, "{v}");
    let args = ["make", "--brief", "cast.json"];
    let (code, v) = e.cli(&args);
    assert_eq!(code, 4, "{v}");
    assert!(e.fake.uploads.lock().unwrap().is_empty());
    let (code, v) = e.cli(&[&args[..], &["--approve", v["plan_id"].as_str().unwrap()]].concat());
    assert_eq!(code, 0, "{v}");
    let sent = e.fake.sent.lock().unwrap();
    let prompt = sent[0].1["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("ben is @Image2 with voice @Audio1")
            && prompt.contains("amy is @Image3 with voice @Audio2"),
        "{prompt}"
    );
    let files = e.fake.uploads.lock().unwrap();
    assert_eq!(files.len(), 5);
    for (i, name) in ["still-src.png", "ben.png", "amy.png", "ben.wav", "amy.wav"]
        .iter()
        .enumerate()
    {
        assert!(files[i] == std::fs::read(dir.join(name)).unwrap(), "{name}");
    }
}

#[test]
fn muse_requires_complete_consent_and_accepts_both_released_records() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let e = env();
    voice_fixture(&e, &ff, "amy.wav", 440, 1);
    let args = [
        "generate",
        "--model",
        "muse-video-2-fal",
        "--prompt",
        "Speak",
        "--seconds",
        "5",
        "--ref-image",
        "still-src.png",
        "--ref-voice",
        "amy.wav",
    ];
    let records = e.dir.path().join("cfg/consent.json");
    let (code, v) = e.cli(&["voices", "add", "--sample", "amy.wav", "--own"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(e.cli(&args).0, 4);
    let own = &v["consent"];
    for bad in [
        serde_json::json!({"id":"","sample_hash":own["sample_hash"]}),
        serde_json::json!({"id":own["id"],"sample_hash":own["sample_hash"],"proof_hash":"bad"}),
        serde_json::json!({"id":own["id"],"sample_hash":own["sample_hash"],"own":true}),
        serde_json::json!({"id":"","sample_hash":own["sample_hash"],"own":true,"statement_hash":own["statement_hash"]}),
    ] {
        std::fs::write(&records, serde_json::json!([bad]).to_string()).unwrap();
        assert_eq!(e.cli(&args).0, 10);
    }
    std::fs::write(e.dir.path().join("proof.txt"), "Permission granted").unwrap();
    assert_eq!(
        e.cli(&[
            "voices",
            "add",
            "--sample",
            "amy.wav",
            "--consent",
            "proof.txt"
        ])
        .0,
        0
    );
    assert_eq!(e.cli(&args).0, 4);
    assert!(e.fake.uploads.lock().unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn linked_persona_directory_receives_no_files() {
    let Some(ff) = common::ffmpeg_only() else {
        return;
    };
    let e = env();
    voice_fixture(&e, &ff, "amy.wav", 440, 1);
    assert_eq!(
        e.cli(&["voices", "add", "--sample", "amy.wav", "--own"]).0,
        0
    );
    let outside = tempfile::tempdir().unwrap();
    let store = e.dir.path().join("data/personas");
    std::fs::create_dir_all(&store).unwrap();
    std::os::unix::fs::symlink(outside.path(), store.join("amy")).unwrap();
    let (code, v) = e.cli(&[
        "persona",
        "add",
        "amy",
        "--picture",
        "still-src.png",
        "--voice-sample",
        "amy.wav",
    ]);
    assert_eq!(code, 2, "{v}");
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn muse_opening_image_with_unvoiced_cast_keeps_image_to_video() {
    if common::ffmpeg_only().is_none() {
        return;
    }
    let e = env();
    let brief = serde_json::json!({"tts":"none","characters":[{"name":"amy","file":"still-src.png"}],
        "scenes":[{"seconds":5,"generate":{"model":"muse-video-2-fal","prompt":"Wave","image":"still-src.png","who":["amy"]}}]});
    std::fs::write(e.dir.path().join("old.json"), brief.to_string()).unwrap();
    let args = ["make", "--brief", "old.json"];
    let (code, v) = e.cli(&args);
    assert_eq!(code, 4, "{v}");
    let (code, v) = e.cli(&[&args[..], &["--approve", v["plan_id"].as_str().unwrap()]].concat());
    assert_eq!(code, 0, "{v}");
    let sent = e.fake.sent.lock().unwrap();
    assert!(sent[0].0.contains("meta/muse-video-2/image-to-video"));
    assert!(sent[0].1.get("reference_image_urls").is_none());
}

#[test]
fn muse_does_not_charge_for_v4_direction_words_as_clip_time() {
    let e = env();
    let plan = |prefix: &str| {
        let brief = serde_json::json!({"lang":"en","tts":"elevenlabs","tts_model":"eleven_v4",
            "scenes":[{"script":format!("{prefix}One two three four five six seven eight nine ten."),
            "generate":{"model":"muse-video-2-fal","prompt":"Count slowly"}}]});
        let dir = e.dir.path();
        std::fs::write(dir.join("talk.json"), brief.to_string()).unwrap();
        let o = common::bin()
            .current_dir(dir)
            .env("SCRIPTVOX_GENERATORS", dir.join("gen.toml"))
            .env("FAL_KEY", "test-fal-key")
            .env(
                "SCRIPTVOX_FAL_BASE",
                format!("http://127.0.0.1:{}", e.fake.port),
            )
            .env("ELEVENLABS_API_KEY", "test-voice-key")
            .env_remove("CLAUDECODE")
            .args(["make", "--brief", "talk.json", "--plan", "--json"])
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert!(o.status.success(), "{v}");
        v["stages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["stage"] == "generate")
            .unwrap()["cost_usd"]
            .as_f64()
            .unwrap()
    };
    assert_eq!(plan(""), plan(&"[voice breaking] ".repeat(5)));
}
