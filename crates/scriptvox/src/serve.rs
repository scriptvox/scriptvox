//! `scriptvox serve` (MILESTONE-RIVALS M4, owner 2 Dec 2026, docs/specs/serve.md): the review page with a timeline
//! that edits and makes again, served on 127.0.0.1 only. Its routes are a subset of `MILESTONE-API.md` (`/v1/...`).
//!
//! Safety: bound to 127.0.0.1; a new random token at each start, sent by the page in a header (never a cookie, which
//! a page on another localhost port would also send); `Host` must be this address and port (DNS rebinding); a foreign
//! `Origin` is refused and no CORS header is ever sent; the page cannot be framed. The page sends an action and typed
//! fields, never a command line: the server builds each argument list itself, with no shell. A paid plan comes back
//! as 402 with its cost, and only a second action, for a plan id this server got, approves it.

use crate::envelope::Envelope;
use crate::exit::Exit;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The most a request line and its headers may hold, and the most a JSON body may hold.
const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 2 * 1024 * 1024;
/// The server stops after this long with no request.
const IDLE: Duration = Duration::from_secs(4 * 3600);

pub(crate) struct State {
    token: String,
    port: u16,
    /// The project folders given at start, by folder name; the first is the default. A request never names a path.
    projects: Vec<(String, PathBuf)>,
    exe: PathBuf,
    /// plan id -> the project and the argument list that asked for it. Approve runs only these.
    pending: Mutex<HashMap<String, (PathBuf, Vec<String>)>>,
    /// plan id of `POST /v1/plans` -> the project and the brief of the request.
    briefs: Mutex<HashMap<String, (PathBuf, Value)>>,
    /// confirm id -> the project, the tool and the arguments of a chat call that writes. It runs only when the page
    /// sends the id back (the person pressed Run), and once.
    // ponytail: no expiry; a proposal that is never run stays until the server stops (at most one per message).
    pub(crate) confirms: Mutex<HashMap<String, (PathBuf, String, Value)>>,
    last: Mutex<Instant>,
}

/// One request: the project it is for and the scopes of its token.
pub(crate) struct Cx<'a> {
    pub(crate) st: &'a State,
    pub(crate) root: PathBuf,
    pub(crate) scopes: Vec<String>,
}

impl Cx<'_> {
    fn can(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }
}

pub struct Req {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

pub struct Resp {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
    pub extra: Vec<(&'static str, String)>,
}

fn resp(status: u16, kind: &'static str, body: impl Into<Vec<u8>>) -> Resp {
    Resp {
        status,
        kind,
        body: body.into(),
        extra: vec![],
    }
}

pub(crate) fn json_resp(status: u16, v: &Value) -> Resp {
    resp(status, "application/json", v.to_string())
}

pub(crate) fn problem(status: u16, msg: &str) -> Resp {
    json_resp(status, &json!({"ok": false, "error": {"message": msg}}))
}

pub(crate) fn token() -> Result<String, String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| format!("no random source: {e}"))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Same length and every byte compared: the time does not tell how much of a guess was right.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// The scopes of `MILESTONE-API.md`: read, write (runs and edits), spend (approve a paid plan), admin (tokens).
pub(crate) const SCOPES: [&str; 4] = ["read", "write", "spend", "admin"];

/// `<config>/serve-tokens.toml`, mode 0600: one row per token, with only the sha256 of the token.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Tokens {
    #[serde(default)]
    token: Vec<TokenRow>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct TokenRow {
    id: String,
    name: String,
    scopes: Vec<String>,
    sha256: String,
    created: String,
}

fn tokens_file() -> PathBuf {
    crate::keys::config_dir().join("serve-tokens.toml")
}

fn read_tokens() -> Tokens {
    std::fs::read_to_string(tokens_file())
        .ok()
        .and_then(|t| toml::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_tokens(t: &Tokens) -> Result<(), String> {
    std::fs::create_dir_all(crate::keys::config_dir()).map_err(|e| e.to_string())?;
    let body = toml::to_string(t).map_err(|e| e.to_string())?;
    crate::keys::write_private(&tokens_file(), &body)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn sha256(t: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(t.as_bytes())
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// A new token with these scopes; the row and the token, which is never stored.
fn token_add(scopes: &[String], name: Option<&str>) -> Result<(TokenRow, String), String> {
    let mut scopes: Vec<String> = scopes.iter().map(|s| s.trim().to_string()).collect();
    scopes.sort();
    scopes.dedup();
    if scopes.is_empty() || scopes.iter().any(|s| !SCOPES.contains(&s.as_str())) {
        return Err(format!("scopes are some of {}", SCOPES.join(", ")));
    }
    let name = name.unwrap_or("").to_string();
    if name.len() > 64 || name.contains(['\n', '\r']) {
        return Err("a name is one line of at most 64 characters".into());
    }
    let t = token()?;
    let row = TokenRow {
        id: format!("k_{}", &token()?[..8]),
        name,
        scopes,
        sha256: sha256(&t),
        created: crate::run::now_utc(),
    };
    let mut all = read_tokens();
    all.token.push(row.clone());
    save_tokens(&all)?;
    Ok((row, t))
}

fn token_revoke(id: &str) -> Result<bool, String> {
    let mut all = read_tokens();
    let n = all.token.len();
    all.token.retain(|t| t.id != id);
    if all.token.len() == n {
        return Ok(false);
    }
    save_tokens(&all)?;
    Ok(true)
}

/// `scriptvox serve token add|list|revoke`.
pub fn token_cmd(action: crate::cli::TokenCmd) -> Envelope {
    use crate::cli::TokenCmd;
    let fail = |e: String| Envelope::fail("serve", Exit::Usage, e, None);
    match action {
        TokenCmd::Add { scope, name } => match token_add(&scope, name.as_deref()) {
            Ok((row, t)) => {
                let mut e = Envelope::ok("serve")
                    .with("id", json!(row.id))
                    .with("scopes", json!(row.scopes))
                    .with("token", json!(t))
                    .with("file", json!(tokens_file()));
                e.next = vec![
                    "The token is shown only now: keep it. Send it as `Authorization: Bearer <token>`.".into(),
                ];
                e
            }
            Err(e) => fail(e),
        },
        TokenCmd::List => Envelope::ok("serve").with(
            "tokens",
            json!(read_tokens()
                .token
                .iter()
                .map(|t| json!({"id": t.id, "name": t.name, "scopes": t.scopes, "created": t.created}))
                .collect::<Vec<_>>()),
        ),
        TokenCmd::Revoke { id } => match token_revoke(&id) {
            Ok(true) => Envelope::ok("serve").with("revoked", json!(id)),
            Ok(false) => Envelope::fail("serve",Exit::Usage,format!("no token {id}"),Some("Use an id from scriptvox serve token list.".into())),
            Err(e) => Envelope::fail("serve", Exit::Error, e, None),
        },
    }
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
                {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads one request: a bounded head, a body only with Content-Length and only up to `MAX_BODY`.
pub fn read_req(stream: &mut TcpStream) -> Result<Req, u16> {
    let mut r = BufReader::new(stream.try_clone().map_err(|_| 500u16)?);
    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = r
            .by_ref()
            .take((MAX_HEAD - head.len().min(MAX_HEAD)) as u64 + 1)
            .read_until(b'\n', &mut line)
            .map_err(|_| 408u16)?;
        if n == 0 {
            return Err(400);
        }
        head.extend_from_slice(&line);
        if head.len() > MAX_HEAD {
            return Err(431);
        }
        if line == b"\r\n" || line == b"\n" {
            break;
        }
    }
    let text = String::from_utf8(head).map_err(|_| 400u16)?;
    let mut lines = text.lines();
    let first = lines.next().ok_or(400u16)?;
    let mut parts = first.split(' ');
    let method = parts.next().ok_or(400u16)?.to_string();
    let target = parts.next().ok_or(400u16)?;
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    let query = q
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (pct_decode(k), pct_decode(v))
        })
        .collect();
    let mut headers = HashMap::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let mut body = Vec::new();
    if method == "POST" {
        let len: usize = headers
            .get("content-length")
            .and_then(|v| v.parse().ok())
            .ok_or(411u16)?;
        if len > MAX_BODY {
            return Err(413);
        }
        body.resize(len, 0);
        r.read_exact(&mut body).map_err(|_| 400u16)?;
    }
    Ok(Req {
        method,
        path: pct_decode(path),
        query,
        headers,
        body,
    })
}

fn reason(s: u16) -> &'static str {
    match s {
        200 => "OK",
        202 => "Accepted",
        206 => "Partial Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        402 => "Payment Required",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        416 => "Range Not Satisfiable",
        421 => "Misdirected Request",
        422 => "Unprocessable Content",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

fn write_resp(stream: &mut TcpStream, r: &Resp) {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nConnection: close\r\n",
        r.status,
        reason(r.status),
        r.kind,
        r.body.len()
    );
    for (k, v) in &r.extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&r.body);
}

/// Exit code to HTTP status, as `MILESTONE-API.md` says.
pub fn status_of(code: i32) -> u16 {
    match code {
        0 => 200,
        9 => 202,
        2 => 400,
        4 => 402,
        5 => 503,
        8 => 409,
        3 | 10 => 422,
        _ => 500,
    }
}

const PAGE_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self'; img-src 'self'; media-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// A run id names a run folder: letters, digits, `_` and `.` only (as `run.rs` makes them).
fn run_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.contains("..")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

/// A file of a run folder that the page may show: a plain name, a media or text kind, not hidden.
fn file_name_ok(n: &str) -> bool {
    let kinds = [
        "mp4", "webm", "mov", "png", "jpg", "jpeg", "wav", "mp3", "srt", "vtt",
    ];
    !n.is_empty()
        && !n.starts_with('.')
        && !n.contains(['/', '\\'])
        && !n.contains("..")
        && n.rsplit_once('.')
            .is_some_and(|(_, e)| kinds.contains(&e.to_ascii_lowercase().as_str()))
}

fn mime(p: &Path) -> &'static str {
    match p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "srt" | "vtt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// One file inside the project, with one `Range` (a player seeks with it).
fn send_file(cx: &Cx, p: &Path, range: Option<&String>) -> Resp {
    let Ok(full) = p.canonicalize() else {
        return problem(404, "no such file");
    };
    if !full.starts_with(&cx.root) {
        return problem(403, "not a file of this project");
    }
    let Ok(data) = std::fs::read(&full) else {
        return problem(404, "no such file");
    };
    let total = data.len();
    let kind = mime(&full);
    let Some(r) = range.and_then(|r| r.strip_prefix("bytes=")) else {
        let mut x = resp(200, kind, data);
        x.extra.push(("Accept-Ranges", "bytes".into()));
        return x;
    };
    let (a, b) = r.split_once('-').unwrap_or((r, ""));
    let start: usize = a.parse().unwrap_or(0);
    let end: usize = b
        .parse()
        .unwrap_or(total.saturating_sub(1))
        .min(total.saturating_sub(1));
    if total == 0 || start > end {
        let mut x = problem(416, "range");
        x.extra.push(("Content-Range", format!("bytes */{total}")));
        return x;
    }
    let mut x = resp(206, kind, data[start..=end].to_vec());
    x.extra.push(("Accept-Ranges", "bytes".into()));
    x.extra
        .push(("Content-Range", format!("bytes {start}-{end}/{total}")));
    x
}

pub(crate) fn read_json(p: &Path) -> Value {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

pub(crate) fn run_dir(cx: &Cx, id: &str) -> PathBuf {
    cx.root.join(".scriptvox/runs").join(id)
}

pub(crate) fn known_run(cx: &Cx, id: &str) -> Option<Value> {
    if !run_id_ok(id) {
        return None;
    }
    crate::run::list(&cx.root, 500)
        .into_iter()
        .find(|r| r["id"] == id)
}

/// Runs this binary in the project with these arguments and `--json`; its envelope and the HTTP status of its exit.
fn call(cx: &Cx, args: &[String]) -> (u16, Value) {
    let mut child = std::process::Command::new(&cx.st.exe);
    crate::plan::inherit_local_only(&mut child);
    // The project is this server's only folder: a saved persona outside it is off in the child.
    if crate::persona::outside(std::slice::from_ref(&cx.root)) {
        child.env(crate::persona::OFF_VAR, "1");
    }
    let out = child
        .current_dir(&cx.root)
        .args(args)
        .arg("--json")
        .env_remove("CLAUDECODE")
        .stdin(std::process::Stdio::null())
        .output();
    match out {
        Ok(o) => {
            let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(
                |_| json!({"ok": false, "error": {"message": "the command gave no envelope"}}),
            );
            (status_of(o.status.code().unwrap_or(1)), v)
        }
        Err(e) => (
            500,
            json!({"ok": false, "error": {"message": format!("cannot start: {e}")}}),
        ),
    }
}

/// The answer of a call that may need an approval: a paid plan is kept by its id for the approve action.
fn answer(cx: &Cx, args: Vec<String>) -> Resp {
    let (status, v) = call(cx, &args);
    if status == 402 {
        if let Some(id) = v["plan_id"].as_str().filter(|i| i.starts_with("p_")) {
            cx.st
                .pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(id.to_string(), (cx.root.clone(), args));
        }
    }
    json_resp(status, &v)
}

fn validate_edit(body: &Value, captions: bool) -> Result<(), String> {
    let fields = body.as_object().ok_or("Send an object of edits.")?;
    let schema = crate::openapi::edit_schema(captions);
    for (key, v) in fields {
        let valid = match schema["properties"][key]["type"].as_str() {
            Some("array") => v.is_array(),
            Some("object") => v.is_object(),
            _ => {
                return Err(format!(
                    "Unknown edit field: {key}. Check /v1/openapi.json."
                ))
            }
        };
        if !valid {
            return Err(format!("Wrong type for {key}. Check /v1/openapi.json."));
        }
        if matches!(key.as_str(), "trim" | "time")
            && v.as_object().is_some_and(|m| {
                m.values()
                    .any(|x| x.as_array().is_some_and(|a| a.len() > 2))
            })
        {
            return Err(format!("{key} takes at most two times."));
        }
    }
    Ok(())
}

#[test]
fn edit_contract_rejects_unknown_fields() {
    let spec = crate::openapi::spec();
    for (path, captions, valid) in [
        ("timeline", false, json!({"order":[2,1]})),
        ("captions", true, json!({"text":{"1":"hi"}})),
    ] {
        let s = &spec["paths"][format!("/v1/runs/{{id}}/{path}")]["post"]["requestBody"]["content"]
            ["application/json"]["schema"];
        assert_eq!(s["additionalProperties"], false);
        assert!(validate_edit(&valid, captions).is_ok());
        let mut invalid = valid;
        invalid["plan"] = json!(true);
        assert!(validate_edit(&invalid, captions).is_err());
    }
}

/// `POST /v1/runs/{id}/timeline`: the edits of `scriptvox timeline` as JSON, by the run's scene numbers:
/// `{"order": [3,1,2], "trim": {"2": [1.5, 6]}, "seconds": {"4": 3.5}, "text": {"1": "..."}, "remove": [3],
/// "take": {"2": 2}}`. The page has no edit of its own: this runs `scriptvox timeline <id> ...` (agent-first rule).
fn timeline(cx: &Cx, id: &str, body: &Value) -> Resp {
    if let Err(msg) = validate_edit(body, false) {
        return problem(400, &msg);
    }
    if known_run(cx, id).is_none() {
        return problem(404, "no such run");
    }
    let n = |v: &Value| v.as_u64().filter(|x| (1..=999).contains(x));
    let sec = |v: &Value| {
        v.as_f64()
            .filter(|x| x.is_finite() && *x >= 0.0 && *x < 100_000.0)
    };
    let mut args = vec!["timeline".to_string(), id.to_string()];
    if let Some(o) = body.get("order").and_then(Value::as_array) {
        let list: Option<Vec<String>> = o.iter().map(|x| n(x).map(|k| k.to_string())).collect();
        let Some(list) = list.filter(|l| !l.is_empty()) else {
            return problem(400, "`order` is a list of scene numbers");
        };
        args.push("--order".into());
        args.push(list.join(","));
    }
    let keyed = |field: &str| -> Result<Vec<(u64, Value)>, Resp> {
        let mut out = Vec::new();
        for (k, v) in body
            .get(field)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let k: u64 = k
                .parse()
                .ok()
                .filter(|x| (1..=999).contains(x))
                .ok_or_else(|| problem(400, "a scene number"))?;
            out.push((k, v.clone()));
        }
        Ok(out)
    };
    let (trim, seconds, text, take, prompt) = match (
        keyed("trim"),
        keyed("seconds"),
        keyed("text"),
        keyed("take"),
        keyed("prompt"),
    ) {
        (Ok(a), Ok(b), Ok(c), Ok(d), Ok(e)) => (a, b, c, d, e),
        _ => return problem(400, "scene numbers are 1 to 999"),
    };
    for (k, v) in prompt {
        let Some(w) = v
            .as_str()
            .filter(|w| !w.is_empty() && w.len() <= 2000 && !w.contains(['\n', '\r']))
        else {
            return problem(400, "a prompt is one line of words");
        };
        args.push("--prompt".into());
        args.push(format!("{k}={w}"));
    }
    for (k, v) in trim {
        let (Some(a), b) = (v.get(0).and_then(sec), v.get(1)) else {
            return problem(400, "a trim is [from, to]");
        };
        let to = match b {
            None | Some(Value::Null) => String::new(),
            Some(x) => match sec(x) {
                Some(t) => format!("{t}"),
                None => return problem(400, "a trim is [from, to]"),
            },
        };
        args.push("--trim".into());
        args.push(format!("{k}={a}:{to}"));
    }
    for (k, v) in seconds {
        let Some(x) = sec(&v) else {
            return problem(400, "seconds is a number");
        };
        args.push("--seconds".into());
        args.push(format!("{k}={x}"));
    }
    for (k, v) in text {
        let Some(w) = v
            .as_str()
            .filter(|w| w.len() <= 4000 && !w.contains(['\n', '\r']))
        else {
            return problem(400, "text is one line of words");
        };
        args.push("--text".into());
        args.push(format!("{k}={w}"));
    }
    for x in body
        .get("remove")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(k) = n(x) else {
            return problem(400, "`remove` is a list of scene numbers");
        };
        args.push("--remove".into());
        args.push(k.to_string());
    }
    for (k, v) in take {
        let Some(t) = n(&v).filter(|t| *t <= 9) else {
            return problem(400, "a take is 1 to 9");
        };
        args.push("--take".into());
        args.push(format!("{k}={t}"));
    }
    if args.len() == 2 {
        return problem(400, "no edit");
    }
    planned(cx, args)
}

/// An edit that makes the run again: `timeline` and `captions` (like `resume`) go to the background at once, and a
/// paid plan would only stop there. So the plan comes first: a paid one is held here and goes back as 402 with its
/// cost; the run starts only after Approve.
fn planned(cx: &Cx, args: Vec<String>) -> Resp {
    let (status, plan) = call(cx, &[args.clone(), vec!["--plan".into()]].concat());
    if status != 200 {
        return json_resp(status, &plan);
    }
    let ask = plan["needs_input"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|n| n["kind"] == "approval");
    if let Some(pid) = ask
        .and_then(|n| n["plan_id"].as_str())
        .filter(|i| i.starts_with("p_"))
    {
        cx.st
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(pid.to_string(), (cx.root.clone(), args));
        let mut v = plan.clone();
        v["plan_id"] = json!(pid);
        return json_resp(402, &v);
    }
    answer(cx, args)
}

/// `POST /v1/runs/{id}/captions`: the edits of `scriptvox captions` as JSON, by the run's cue numbers:
/// `{"text": {"3": "..."}, "time": {"3": [1.2, 2.8]}, "split": {"3": 1.9}, "merge": [4], "remove": [5]}`. It runs
/// `scriptvox captions <id> ...` with typed arguments, no shell (agent-first rule).
fn captions(cx: &Cx, id: &str, body: &Value) -> Resp {
    if let Err(msg) = validate_edit(body, true) {
        return problem(400, &msg);
    }
    if known_run(cx, id).is_none() {
        return problem(404, "no such run");
    }
    let sec = |v: &Value| {
        v.as_f64()
            .filter(|x| x.is_finite() && *x >= 0.0 && *x < 100_000.0)
    };
    let mut args = vec!["captions".to_string(), id.to_string()];
    for (field, flag) in [("text", "--text"), ("time", "--time"), ("split", "--split")] {
        for (k, v) in body
            .get(field)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let Some(k) = k.parse::<u64>().ok().filter(|x| (1..=9999).contains(x)) else {
                return problem(400, "cue numbers are 1 to 9999");
            };
            let val = match field {
                "text" => match v.as_str().filter(|w| {
                    !w.trim().is_empty() && w.len() <= 2000 && !w.contains(['\n', '\r'])
                }) {
                    Some(w) => format!("{k}={w}"),
                    None => return problem(400, "text is one line of words"),
                },
                "time" => match (v.get(0).and_then(sec), v.get(1).and_then(sec)) {
                    (Some(a), Some(b)) => format!("{k}={a}:{b}"),
                    _ => return problem(400, "a time is [start, end]"),
                },
                _ => match sec(v) {
                    Some(t) => format!("{k}@{t}"),
                    None => return problem(400, "a split is a time in seconds"),
                },
            };
            args.push(flag.into());
            args.push(val);
        }
    }
    for (field, flag) in [("merge", "--merge"), ("remove", "--remove")] {
        for x in body
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(k) = x.as_u64().filter(|x| (1..=9999).contains(x)) else {
                return problem(400, "a list of cue numbers");
            };
            args.push(flag.into());
            args.push(k.to_string());
        }
    }
    if args.len() == 2 {
        return problem(400, "no edit");
    }
    planned(cx, args)
}

fn route(st: &State, req: &Req) -> Resp {
    // A page of another site that this machine opens must not reach the server: the Host of a DNS rebinding is
    // not this address, and a foreign Origin is refused. No CORS header is ever sent.
    let host_ok = req.headers.get("host").is_some_and(|h| {
        h == &format!("127.0.0.1:{}", st.port) || h == &format!("localhost:{}", st.port)
    });
    if !host_ok {
        return problem(421, "this server answers only at its own address");
    }
    if let Some(o) = req.headers.get("origin") {
        if o != &format!("http://127.0.0.1:{}", st.port)
            && o != &format!("http://localhost:{}", st.port)
        {
            return problem(403, "a foreign origin");
        }
    }
    if req.method == "OPTIONS" {
        return problem(405, "no cross-origin calls");
    }
    *st.last.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    let parts: Vec<&str> = req.path.trim_start_matches('/').split('/').collect();
    match (req.method.as_str(), parts.as_slice()) {
        // The page and its script hold no data and no token: the token is in the address fragment, which a browser
        // never sends.
        ("GET", [""]) => {
            let mut r = resp(200, "text/html; charset=utf-8", PAGE);
            r.extra.push(("Content-Security-Policy", PAGE_CSP.into()));
            r
        }
        ("GET", ["app.js"]) => resp(200, "text/javascript; charset=utf-8", APP_JS),
        ("GET", ["v1", "health"]) => json_resp(200, &json!({"ok": true})),
        ("GET", ["v1", "openapi.json"]) => json_resp(200, &crate::openapi::spec()),
        ("GET", ["favicon.ico"]) => problem(404, "no icon"),
        _ => {
            let Some(scopes) = scopes_of(st, req, &parts) else {
                return problem(401, "no token, or not a token of this server");
            };
            let need = scope_needed(&req.method, &parts);
            if !scopes.iter().any(|s| s == need) {
                return problem(403, &format!("this token lacks the {need} scope"));
            }
            // Only a folder given at start; a request names it, never a path.
            let root = match req.query.get("project") {
                None => st.projects[0].1.clone(),
                Some(n) => match st.projects.iter().find(|(name, _)| name == n) {
                    Some((_, r)) => r.clone(),
                    None => return problem(404, "no such project"),
                },
            };
            let cx = Cx { st, root, scopes };
            if req.method == "POST"
                && !req
                    .headers
                    .get("content-type")
                    .is_some_and(|c| c.starts_with("application/json"))
            {
                return problem(415, "send JSON");
            }
            let body: Value = if req.method == "POST" {
                match serde_json::from_slice(&req.body) {
                    Ok(v) => v,
                    Err(_) => return problem(400, "the body is not JSON"),
                }
            } else {
                Value::Null
            };
            api(&cx, req, &parts, &body)
        }
    }
}

/// The scopes of the request's token: the page token of this start has all four; a token of `serve token add` has
/// its own. A player cannot send a header, so a file address may carry the page token in `?t=`; a stored token goes
/// in the header only. The file is read at each request, so a revoke counts at once.
fn scopes_of(st: &State, req: &Req, parts: &[&str]) -> Option<Vec<String>> {
    let all = || SCOPES.iter().map(|s| s.to_string()).collect();
    match req
        .headers
        .get("authorization")
        .and_then(|a| a.strip_prefix("Bearer "))
    {
        Some(g) if same(g, &st.token) => Some(all()),
        Some(g) => {
            let h = sha256(g);
            read_tokens()
                .token
                .into_iter()
                .find(|t| same(&t.sha256, &h))
                .map(|t| t.scopes)
        }
        None => (req.method == "GET" && parts.len() == 5 && parts[3] == "files")
            .then(|| req.query.get("t"))
            .flatten()
            .filter(|t| same(t, &st.token))
            .map(|_| all()),
    }
}

/// The scope a route needs (`MILESTONE-API.md`). A tool's comes from its MCP row: read only is `read`, else `write`;
/// a call that approves money needs `spend` too, which `tool` checks on its argument list.
fn scope_needed(method: &str, parts: &[&str]) -> &'static str {
    match (method, parts) {
        ("POST", ["v1", "plans", _, "approve"]) => "spend",
        ("POST", ["v1", "plans"]) => "read",
        (_, ["v1", "tokens", ..]) => "admin",
        ("POST", ["v1", "tools", name]) => match crate::mcp::row_of(name) {
            Some((true, _)) => "read",
            _ => "write",
        },
        ("GET", _) => "read",
        _ => "write",
    }
}

// An allowlist (MILESTONE-API rule 4): the tools that write only inside the project. Left out: `setup`, `connect`,
// `models`, `providers` (`add` writes generators.toml), `voices` (`add` writes consent.json) and `doctor` (`--fix`);
// their lists are `GET /v1/providers`, `/v1/voices` and `/v1/doctor`. Also `browse`: any program that can reach
// this port could use it as a browser to any public address, from this machine and with its network, and each
// call starts a Chrome. An agent has it through `scriptvox mcp`, which the person starts.
pub(crate) const HTTP_TOOLS: [&str; 31] = [
    "research",
    "write",
    "plan",
    "make",
    "batch",
    "wait",
    "status",
    "cancel",
    "resume",
    "timeline",
    "captions",
    "check",
    "snapshot",
    "judge",
    "analyze",
    "edit",
    "join",
    "compare",
    "clips",
    "dub",
    "export",
    "generate",
    "tools",
    "schema",
    "media",
    "explain",
    "templates",
    "recipes",
    "demo",
    "replay",
    "remake",
];

/// `POST /v1/tools/{name}`: any MCP tool by its MCP arguments, the same path as `scriptvox mcp` (typed arguments,
/// the roots check with this project as the only root, the same gates), run in the project with `--json`.
pub(crate) fn tool(cx: &Cx, name: &str, body: &Value) -> Resp {
    match tool_check(cx, name, body) {
        Ok((true, args)) => planned(cx, args),
        Ok((false, args)) => answer(cx, args),
        Err(r) => r,
    }
}

/// Every check of `tool` and nothing run: whether the call plans first (a `timeline` or `captions` edit), and its
/// argument list. The chat uses it to propose a call that writes, before the person presses Run.
pub(crate) fn tool_check(cx: &Cx, name: &str, body: &Value) -> Result<(bool, Vec<String>), Resp> {
    if !crate::mcp::TOOLS.contains(&name) {
        return Err(problem(404, "no such tool"));
    }
    if !HTTP_TOOLS.contains(&name) {
        return Err(problem(
            403,
            &format!("run `scriptvox {name}` in a terminal on this machine"),
        ));
    }
    // The route's gate, here too for every caller (the chat): read only is `read`, any other tool is `write`.
    let need = match crate::mcp::row_of(name) {
        Some((true, _)) => "read",
        _ => "write",
    };
    if !cx.can(need) {
        return Err(problem(403, &format!("this token lacks the {need} scope")));
    }
    let args = match crate::mcp::typed_args(name, body) {
        Ok(a) => a,
        Err(e) => return Err(problem(400, &e)),
    };
    let flag = |f: &str| {
        args.iter()
            .any(|a| a == f || a.starts_with(&format!("{f}=")))
    };
    // No address from a request: the server would reach it (SSRF).
    if flag("--endpoint") || args.iter().any(|a| has_address(a)) {
        return Err(problem(400, "no address in a call over HTTP"));
    }
    // The server's own flag: from a request it would move where a brief's paths point.
    if flag("--brief-base") {
        return Err(problem(400, "--brief-base is not an argument for a client"));
    }
    if (flag("--approve") || flag("--max-spend")) && !cx.can("spend") {
        return Err(problem(403, "this token lacks the spend scope"));
    }
    let roots = crate::mcp::Roots {
        read: vec![cx.root.clone()],
        write: vec![cx.root.clone()],
    };
    if let Some(no) = crate::mcp::outside_roots(name, &args, &cx.root, &roots) {
        return Err(problem(403, &no));
    }
    // An edit of `timeline` or `captions` goes to the background at once: a paid plan would only stop there, so the
    // plan comes first and a paid one is held as 402, as on their own routes. With no edit they only read.
    let background = matches!(name, "timeline" | "captions")
        && args.len() > 1
        && !flag("--plan")
        && !flag("--approve");
    match crate::mcp::gate(name, &args) {
        Ok(a) => Ok((background, [vec![name.to_string()], a].concat())),
        Err(e) => Err(problem(400, &e)),
    }
}

/// An address in an argument, also inside JSON given as text, where `\/` can hide it.
fn has_address(arg: &str) -> bool {
    fn inside(v: &Value) -> bool {
        match v {
            Value::String(s) => has_address(s),
            Value::Array(a) => a.iter().any(inside),
            Value::Object(o) => o.values().any(inside),
            _ => false,
        }
    }
    let json = arg.split_once('=').map_or("", |x| x.1);
    arg.contains("://")
        || [arg, json].iter().any(|t| {
            t.trim_start().starts_with(['{', '['])
                && serde_json::from_str::<Value>(t).is_ok_and(|v| inside(&v))
        })
}

/// A brief from a request, checked in memory before anything is written: a JSON object, no address (the server would
/// fetch it), and every file it names inside the project (the MCP roots check, with the project as the only root).
fn check_brief(cx: &Cx, brief: &Value) -> Result<(), Resp> {
    if !brief.is_object() {
        return Err(problem(400, "a brief is a JSON object"));
    }
    if brief.to_string().contains("://") {
        return Err(problem(400, "no address in a brief over HTTP"));
    }
    let roots = crate::mcp::Roots {
        read: vec![cx.root.clone()],
        write: vec![cx.root.clone()],
    };
    match crate::mcp::doc_outside_roots(brief, &cx.root, &roots) {
        Some(no) => Err(problem(403, &no)),
        None => Ok(()),
    }
}

/// A checked brief as a file of the server, outside every project (`<data>/serve-briefs/<hash>.json`), and the
/// arguments that read it with its paths relative to the project (`--brief-base`).
fn brief_args(cx: &Cx, brief: &Value) -> Result<(PathBuf, Vec<String>), Resp> {
    let text = brief.to_string();
    let dir = crate::provision::data_dir().join("serve-briefs");
    let f = dir.join(format!(
        "{}.json",
        &blake3::hash(text.as_bytes()).to_hex()[..16]
    ));
    std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&f, text))
        .map_err(|e| problem(500, &e.to_string()))?;
    let args = vec![
        "make".to_string(),
        "--brief".into(),
        f.display().to_string(),
        "--brief-base".into(),
        cx.root.display().to_string(),
    ];
    Ok((f, args))
}

/// `POST /v1/plans` (scope read): a brief in the body, `make --brief <file> --plan`. Nothing is written in the project,
/// and the server's own copy is removed after the plan. The plan id keeps the brief, in memory, for `POST /v1/runs`.
fn plan_brief(cx: &Cx, body: &Value) -> Resp {
    if let Err(r) = check_brief(cx, body) {
        return r;
    }
    let (f, mut args) = match brief_args(cx, body) {
        Ok(x) => x,
        Err(r) => return r,
    };
    args.push("--plan".into());
    let (status, v) = call(cx, &args);
    let _ = std::fs::remove_file(&f);
    if let Some(id) = v["plan_id"].as_str().filter(|i| i.starts_with("p_")) {
        cx.st
            .briefs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.to_string(), (cx.root.clone(), body.clone()));
    }
    json_resp(status, &v)
}

/// `POST /v1/runs`: a brief, or `{"plan_id": ...}` of `POST /v1/plans` in this project; `make --detach`, 202 with the
/// run id. A paid plan comes back as 402 and waits for an approve (`planned`). `Idempotency-Key` is
/// `--idempotency-key`: the same brief with the same key is the same run. The brief file stays in `<data>/serve-briefs`
/// (the run and a later approve read it).
fn start_run(cx: &Cx, req: &Req, body: &Value) -> Resp {
    let brief = match body.get("plan_id").and_then(Value::as_str) {
        Some(id) => {
            let held = cx
                .st
                .briefs
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(id)
                .cloned();
            match held {
                Some((root, b)) if root == cx.root => b,
                _ => return problem(404, "not a plan of POST /v1/plans in this project"),
            }
        }
        None => {
            if let Err(r) = check_brief(cx, body) {
                return r;
            }
            body.clone()
        }
    };
    let mut args = match brief_args(cx, &brief) {
        Ok((_, a)) => a,
        Err(r) => return r,
    };
    args.push("--detach".into());
    if let Some(k) = req.headers.get("idempotency-key") {
        if k.is_empty()
            || k.len() > 64
            || !k
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        {
            return problem(400, "an Idempotency-Key is 1 to 64 letters, digits, - _ .");
        }
        args.extend(["--idempotency-key".into(), k.clone()]);
    }
    let mut r = planned(cx, args);
    if r.status == 200 {
        r.status = 202;
    }
    r
}

/// The project folders: name, runs by state, the newest run.
fn projects(st: &State) -> Value {
    let list: Vec<Value> = st
        .projects
        .iter()
        .map(|(name, root)| {
            // ponytail: the newest 1000 runs are counted; a count over all needs a SQL query.
            let runs = crate::run::list(root, 1000);
            let mut by = serde_json::Map::new();
            for r in &runs {
                let k = r["status"].as_str().unwrap_or("unknown").to_string();
                let n = by.get(&k).and_then(Value::as_u64).unwrap_or(0) + 1;
                by.insert(k, json!(n));
            }
            json!({"name": name, "runs": by, "newest": runs.first()})
        })
        .collect();
    json!({"ok": true, "projects": list})
}

/// `GET /v1/runs/{id}/events?after=N`: the run's events after line N, one JSON event per line, and in
/// `X-Next-After` the N to ask next.
fn events(cx: &Cx, id: &str, after: Option<&String>) -> Resp {
    if known_run(cx, id).is_none() {
        return problem(404, "no such run");
    }
    let Some(after) = after.map_or(Some(0), |a| a.parse::<usize>().ok()) else {
        return problem(400, "after is a line number");
    };
    let text = std::fs::read_to_string(run_dir(cx, id).join("events.jsonl")).unwrap_or_default();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let rest = lines.get(after..).unwrap_or(&[]);
    let mut body = rest.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    let mut r = resp(200, "application/x-ndjson", body);
    r.extra
        .push(("X-Next-After", (after + rest.len()).to_string()));
    r
}

fn api(cx: &Cx, req: &Req, parts: &[&str], body: &Value) -> Resp {
    match (req.method.as_str(), parts) {
        ("GET", ["v1", "projects"]) => json_resp(200, &projects(cx.st)),
        // The read-only commands, as an agent runs them.
        (
            "GET",
            ["v1", c @ ("providers" | "tools" | "voices" | "templates" | "licenses" | "doctor")],
        ) => {
            let (status, v) = call(cx, &[c.to_string()]);
            json_resp(status, &v)
        }
        ("POST", ["v1", "plans"]) => plan_brief(cx, body),
        ("POST", ["v1", "runs"]) => start_run(cx, req, body),
        ("GET", ["v1", "runs", id, "events"]) => events(cx, id, req.query.get("after")),
        ("POST", ["v1", "tools", name]) => tool(cx, name, body),
        ("POST", ["v1", "chat"]) => crate::serve_chat::chat(cx, body),
        ("POST", ["v1", "tokens"]) => {
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct TokenRequest {
                scopes: Vec<String>,
                name: Option<String>,
            }
            let request = match serde_json::from_value::<TokenRequest>(body.clone()) {
                Ok(r) => r,
                Err(e) => return problem(400, &format!("Invalid token request: {e}")),
            };
            match token_add(&request.scopes, request.name.as_deref()) {
                Ok((row, t)) => json_resp(
                    200,
                    &json!({"ok": true, "id": row.id, "scopes": row.scopes, "token": t,
                        "next": ["The token is shown only now: keep it."]}),
                ),
                Err(e) => problem(400, &e),
            }
        }
        ("DELETE", ["v1", "tokens", id]) => match token_revoke(id) {
            Ok(true) => json_resp(200, &json!({"ok": true, "revoked": id})),
            Ok(false) => problem(404, "no such token"),
            Err(e) => problem(500, &e),
        },
        ("GET", ["v1", "runs"]) => json_resp(
            200,
            &json!({"ok": true, "runs": crate::run::list(&cx.root, 200)}),
        ),
        ("GET", ["v1", "runs", id]) => {
            let Some(run) = known_run(cx, id) else {
                return problem(404, "no such run");
            };
            let dir = run_dir(cx, id);
            let request = read_json(&dir.join("request.json"));
            json_resp(
                200,
                &json!({"ok": true, "run": run, "result": read_json(&dir.join("result.json")),
                    "brief": crate::review::brief_of(&request), "starts": read_json(&dir.join("scenes.json")),
                    "takes": read_json(&dir.join("takes.json")),
                    // The stills of `make --storyboard`, as `status` gives them: each one is shown as it lands.
                    "storyboard": crate::run::storyboard(&dir)}),
            )
        }
        ("GET", ["v1", "runs", id, "files", name]) => {
            let Some(run) = known_run(cx, id) else {
                return problem(404, "no such run");
            };
            let still = name
                .strip_prefix("still-")
                .and_then(|n| n.parse::<u64>().ok());
            let p = if *name == "wave" {
                // The picture of the run's sound under the captions list (`review --edit` makes the same one).
                match crate::review::waveform(&cx.root, &run_dir(cx, id), id) {
                    Some(w) => w,
                    None => return problem(404, "this run has no sound"),
                }
            } else if *name == "video" {
                match run["video"].as_str() {
                    Some(v) => cx.root.join(v),
                    None => return problem(404, "this run has no video"),
                }
            } else if let Some(n) = still {
                // `still-<scene>`: the file the run's own storyboard event names; `send_file` keeps it in the project.
                let file = crate::run::storyboard(&run_dir(cx, id)).and_then(|b| {
                    b.as_array()?
                        .iter()
                        .find(|x| x["scene"] == n && x["done"] == true)
                        .and_then(|x| x["file"].as_str().map(PathBuf::from))
                });
                match file {
                    Some(f) => f,
                    None => return problem(404, "this still is not made yet"),
                }
            } else if file_name_ok(name) {
                run_dir(cx, id).join(name)
            } else {
                return problem(400, "not a file the page may show");
            };
            send_file(cx, &p, req.headers.get("range"))
        }
        ("POST", ["v1", "runs", id, "timeline"]) => timeline(cx, id, body),
        ("POST", ["v1", "runs", id, "captions"]) => captions(cx, id, body),
        // The cues, read through the command an agent uses.
        ("GET", ["v1", "runs", id, "captions"]) => match known_run(cx, id) {
            Some(_) => {
                let (status, v) = call(cx, &["captions".into(), id.to_string()]);
                json_resp(status, &v)
            }
            None => problem(404, "no such run"),
        },
        ("POST", ["v1", "runs", id, "cancel"]) => {
            if known_run(cx, id).is_none() {
                return problem(404, "no such run");
            }
            answer(cx, vec!["cancel".into(), id.to_string()])
        }
        ("POST", ["v1", "plans", plan, "approve"]) => {
            // Only a plan that this server held, and only once; it runs in its own project, whatever the query says.
            let max = match body.get("max_spend") {
                None | Some(Value::Null) => None,
                Some(m) => match m.as_f64().filter(|x| x.is_finite() && *x >= 0.0) {
                    Some(x) => Some(x),
                    None => return problem(400, "max_spend is a number of USD"),
                },
            };
            let held = cx
                .st
                .pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(*plan);
            match held {
                Some((root, mut a)) => {
                    a.push("--approve".into());
                    a.push(plan.to_string());
                    if let Some(m) = max {
                        a.extend(["--max-spend".into(), format!("{m}")]);
                    }
                    let own = Cx {
                        st: cx.st,
                        root,
                        scopes: cx.scopes.clone(),
                    };
                    answer(&own, a)
                }
                None => problem(404, "not a plan this server holds"),
            }
        }
        _ => problem(404, "no such route"),
    }
}

/// `scriptvox serve [--port N] [--projects DIR...]`: prints one line `{"url": ...}` (the address with its token),
/// then serves until stopped or idle for 4 hours.
pub fn run(port: u16, dirs: &[PathBuf]) -> Envelope {
    let dirs = if dirs.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        dirs.to_vec()
    };
    let mut projects: Vec<(String, PathBuf)> = Vec::new();
    for d in &dirs {
        let root = match d.canonicalize() {
            Ok(r) if r.is_dir() => r,
            _ => {
                return Envelope::fail(
                    "serve",
                    Exit::Usage,
                    format!("{} is not a folder", d.display()),
                    Some("Give --projects an existing project folder.".into()),
                )
            }
        };
        let name = root
            .file_name()
            .map_or("project".into(), |n| n.to_string_lossy().into_owned());
        if projects.iter().any(|(n, _)| *n == name) {
            return Envelope::fail(
                "serve",
                Exit::Usage,
                format!("two project folders are named {name}"),
                Some("A request picks a project by its folder name: give folders with different names.".into()),
            );
        }
        projects.push((name, root));
    }
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            return Envelope::fail(
                "serve",
                Exit::Usage,
                format!("cannot listen on 127.0.0.1:{port}: {e}"),
                Some("Give another --port, or 0 for a free one.".into()),
            )
        }
    };
    let (Ok(addr), Ok(tok), Ok(exe)) = (listener.local_addr(), token(), std::env::current_exe())
    else {
        return Envelope::fail(
            "serve",
            Exit::Error,
            "cannot start the server".to_string(),
            None,
        );
    };
    let st = Arc::new(State {
        token: tok,
        port: addr.port(),
        projects,
        exe,
        pending: Mutex::new(HashMap::new()),
        briefs: Mutex::new(HashMap::new()),
        confirms: Mutex::new(HashMap::new()),
        last: Mutex::new(Instant::now()),
    });
    let url = format!("http://127.0.0.1:{}/#t={}", st.port, st.token);
    // The first line is an envelope, as every command gives (agent-safe): an agent reads the address from it. The
    // token is new at each start and is not stored.
    let mut first = Envelope::ok("serve")
        .with("url", json!(url))
        .with("port", json!(st.port))
        .with(
            "projects",
            json!(st.projects.iter().map(|p| &p.0).collect::<Vec<_>>()),
        );
    first.status = "running";
    first.next = vec![format!("Open {url} in a browser. Stop with Ctrl+C.")];
    println!("{}", serde_json::to_string(&first).unwrap_or_default());
    eprintln!("scriptvox: serving at {url} (127.0.0.1 only). Stop with Ctrl+C.");
    let _ = listener.set_nonblocking(true);
    loop {
        match listener.accept() {
            Ok((mut s, _)) => {
                let st = Arc::clone(&st);
                std::thread::spawn(move || {
                    let _ = s.set_nonblocking(false);
                    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
                    let r = match read_req(&mut s) {
                        Ok(req) => route(&st, &req),
                        Err(code) => problem(code, reason(code)),
                    };
                    write_resp(&mut s, &r);
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if st.last.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > IDLE {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    Envelope::ok("serve").with("stopped", json!("idle for 4 hours"))
}

const PAGE: &str = include_str!("../serve/index.html");
const APP_JS: &str = include_str!("../serve/app.js");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_ids_stay_inside_the_project() {
        assert!(
            run_id_ok("r_1a2b3c.2") && !run_id_ok("../x") && !run_id_ok("r/1") && !run_id_ok("")
        );
        assert!(file_name_ok("scene1.mp4") && file_name_ok("takes.png"));
        for bad in [
            "../a.mp4",
            ".hidden.mp4",
            "a/b.mp4",
            "request.json",
            "x.sh",
            "",
        ] {
            assert!(!file_name_ok(bad), "{bad}");
        }
        assert_eq!(
            (status_of(0), status_of(4), status_of(2), status_of(10)),
            (200, 402, 400, 422)
        );
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
        assert_eq!(pct_decode("a%20b%2Fc+d"), "a b/c d");
    }

    #[test]
    fn an_address_is_seen_inside_json_text() {
        assert!(has_address("https://a.example/x.mp3"));
        assert!(has_address(r#"{"music":"https:\/\/a.example\/x.mp3"}"#));
        assert!(has_address(
            r#"--patch={"scenes":[{"media":"http:\/\/a.example"}]}"#
        ));
        assert!(!has_address(r#"{"music":"calm"}"#) && !has_address("16:9"));
    }

    /// `tool` checks the tool's scope for every caller (the chat too), not only the route.
    #[test]
    fn tool_checks_the_scope_of_the_tool() {
        let st = State {
            token: String::new(),
            port: 0,
            projects: vec![],
            exe: PathBuf::new(),
            pending: Mutex::new(HashMap::new()),
            briefs: Mutex::new(HashMap::new()),
            confirms: Mutex::new(HashMap::new()),
            last: Mutex::new(Instant::now()),
        };
        let cx = |s: &str| Cx {
            st: &st,
            root: PathBuf::from("/nowhere"),
            scopes: vec![s.to_string()],
        };
        let refused = |s: &str, name: &str, body: Value| {
            tool_check(&cx(s), name, &body).err().map(|r| r.status)
        };
        assert_eq!(refused("write", "status", json!({})), Some(403));
        assert_eq!(
            refused("read", "timeline", json!({"run": "r_1", "order": "2,1"})),
            Some(403)
        );
        assert_eq!(refused("read", "status", json!({})), None);
    }
}

#[test]
fn loaded_page_has_no_start_warning() {
    assert!(!include_str!("../serve/index.html").contains("Open this page from"));
}
