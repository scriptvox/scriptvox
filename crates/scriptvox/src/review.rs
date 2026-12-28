//! `scriptvox review` (MILESTONE-RIVALS M4, first slice, docs/specs/review.md): one local, read-only HTML page of the
//! project's runs, newest first: each video to play, its gates, its cost and length, and the next command. No server,
//! no script in the page, nothing from the network: open the file in a browser.

use crate::envelope::Envelope;
use crate::exit::Exit;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// A file path as a `file://` address for the page (spaces and the characters that break an attribute encoded).
fn file_url(p: &Path) -> String {
    let abs = std::path::absolute(p).unwrap_or(p.to_path_buf());
    let s = abs.to_string_lossy().replace('\\', "/");
    let enc: String = s
        .chars()
        .map(|c| match c {
            ' ' => "%20".into(),
            '#' => "%23".into(),
            '%' => "%25".into(),
            '"' => "%22".into(),
            '?' => "%3F".into(),
            c => c.to_string(),
        })
        .collect();
    if enc.starts_with('/') {
        format!("file://{enc}")
    } else {
        format!("file:///{enc}")
    }
}

/// The run's request as a brief that `resume --brief` takes: only fields of the brief schema, no empty ones, and no
/// `script` beside `scenes`.
pub fn brief_of(request: &Value) -> Value {
    let schema = crate::brief::schema("brief").unwrap_or_default();
    let top: Vec<String> = schema["properties"]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    let scene_keys: Vec<String> = schema["$defs"]["Scene"]["properties"]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    let empty = |v: &Value| {
        v.is_null() || v == &json!(false) || v == &json!([]) || v == &json!({}) || v == &json!("")
    };
    let mut out = serde_json::Map::new();
    for k in &top {
        if let Some(v) = request.get(k).filter(|v| !empty(v)) {
            out.insert(k.clone(), v.clone());
        }
    }
    if let Some(scenes) = request["scenes"].as_array() {
        out.remove("script");
        let clean: Vec<Value> = scenes
            .iter()
            .map(|s| {
                let mut m = serde_json::Map::new();
                for k in &scene_keys {
                    if let Some(v) = s.get(k).filter(|v| !empty(v)) {
                        m.insert(k.clone(), v.clone());
                    }
                }
                Value::Object(m)
            })
            .collect();
        out.insert("scenes".into(), json!(clean));
    }
    Value::Object(out)
}

/// SRT cues as {start, end, text}.
pub fn cues(srt: &str) -> Vec<Value> {
    let t = |s: &str| -> Option<f64> {
        let (hms, ms) = s.trim().split_once(',')?;
        let p: Vec<f64> = hms
            .split(':')
            .map(|x| x.parse().ok())
            .collect::<Option<_>>()?;
        let ms: f64 = ms.parse().ok()?;
        (p.len() == 3).then(|| p[0] * 3600.0 + p[1] * 60.0 + p[2] + ms / 1000.0)
    };
    srt.replace("\r\n", "\n")
        .split("\n\n")
        .filter_map(|b| {
            let mut l = b.trim().lines();
            l.next()?;
            let (a, z) = l.next()?.split_once("-->")?;
            Some(json!({"start": t(a)?, "end": t(z)?, "text": l.collect::<Vec<_>>().join("\n")}))
        })
        .collect()
}

/// JSON inside a `<script type="application/json">`: no `</` can close it.
fn embed(v: &Value) -> String {
    v.to_string().replace("</", "<\\/")
}

/// The editor of one run (`review --edit`): its scenes and its captions, saved by the page as files to download. The
/// page sends nothing anywhere; a person runs the command it shows.
fn editor(id: &str, brief: &Value, cues: &[Value], wave: Option<&Path>) -> String {
    let wave = wave
        .map(|w| {
            format!(
                "<img class=\"wave\" alt=\"\" src=\"{}\">",
                esc(&file_url(w))
            )
        })
        .unwrap_or_default();
    format!(
        "<details class=\"ed\" data-run=\"{id}\"><summary>Edit this run</summary>\
<script type=\"application/json\" class=\"brief\">{}</script><script type=\"application/json\" class=\"cues\">{}</script>\
<h3>Scenes</h3><div class=\"scenes\"></div><button class=\"save-brief\">Save the brief</button><p class=\"cmd\"></p>\
<h3>Captions</h3>{wave}<div class=\"subs\"></div><button class=\"save-srt\">Save the captions</button><p class=\"cmd2\"></p></details>",
        embed(brief),
        embed(&json!(cues)),
        id = esc(id)
    )
}

/// The editor's own script: no network, it only builds files to download from what the page holds.
const EDITOR_JS: &str = r#"
const LOOKS = ["", "warm", "cool", "film", "punchy", "mono", "sketch", "lineart"];
const dl = (name, text, type) => { const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([text], {type})); a.download = name; document.body.append(a); a.click(); a.remove(); };
const field = (tag, value, cls) => { const e = document.createElement(tag); if (cls) e.className = cls; e.value = value ?? ""; return e; };
const ts = (s) => { const ms = Math.round(s * 1000), h = Math.floor(ms / 3600000), m = Math.floor(ms / 60000) % 60, x = Math.floor(ms / 1000) % 60; return `${String(h).padStart(2,"0")}:${String(m).padStart(2,"0")}:${String(x).padStart(2,"0")},${String(ms % 1000).padStart(3,"0")}`; };
for (const ed of document.querySelectorAll("details.ed")) {
  const run = ed.dataset.run, brief = JSON.parse(ed.querySelector(".brief").textContent), cues = JSON.parse(ed.querySelector(".cues").textContent);
  const box = ed.querySelector(".scenes");
  const draw = () => {
    box.replaceChildren();
    (brief.scenes || []).forEach((sc, i) => {
      const row = document.createElement("div"); row.className = "scene";
      const n = document.createElement("b"); n.textContent = String(i + 1);
      const words = field("textarea", sc.script); words.oninput = () => { sc.script = words.value; };
      const card = field("input", sc.card && sc.card.text, "card"); card.placeholder = "card text"; card.disabled = !sc.card;
      card.oninput = () => { sc.card.text = card.value; };
      const look = document.createElement("select"); for (const l of LOOKS) { const o = document.createElement("option"); o.value = l; o.textContent = l || "no own look"; look.append(o); }
      look.value = sc.look || ""; look.onchange = () => { if (look.value) sc.look = look.value; else delete sc.look; };
      const btn = (t, f) => { const b = document.createElement("button"); b.textContent = t; b.onclick = () => { f(); draw(); }; return b; };
      const up = btn("up", () => { if (i > 0) [brief.scenes[i - 1], brief.scenes[i]] = [brief.scenes[i], brief.scenes[i - 1]]; });
      const down = btn("down", () => { if (i < brief.scenes.length - 1) [brief.scenes[i + 1], brief.scenes[i]] = [brief.scenes[i], brief.scenes[i + 1]]; });
      const del = btn("remove", () => { brief.scenes.splice(i, 1); });
      row.append(n, words, card, look, up, down, del); box.append(row);
    });
  };
  draw();
  ed.querySelector(".save-brief").onclick = () => { const f = `${run}-brief.json`; dl(f, JSON.stringify(brief, null, 2), "application/json"); ed.querySelector(".cmd").textContent = `scriptvox resume ${run} --brief ${f}`; };
  const subs = ed.querySelector(".subs");
  cues.forEach((c) => {
    const row = document.createElement("div"); row.className = "cue";
    const a = field("input", c.start.toFixed(2), "t"), z = field("input", c.end.toFixed(2), "t"), t = field("textarea", c.text);
    a.oninput = () => { c.start = Number(a.value); }; z.oninput = () => { c.end = Number(z.value); }; t.oninput = () => { c.text = t.value; };
    row.append(a, z, t); subs.append(row);
  });
  ed.querySelector(".save-srt").onclick = () => {
    const srt = cues.filter((c) => c.text.trim() && c.end > c.start).map((c, i) => `${i + 1}
${ts(c.start)} --> ${ts(c.end)}
${c.text.trim()}
`).join("\n");
    const f = `${run}-captions.srt`; dl(f, srt, "text/plain"); ed.querySelector(".cmd2").textContent = `scriptvox edit <the video without captions> --captions-file ${f}`;
  };
}
"#;

/// One run's card. `result`: its result.json, or Null for a run with none yet.
fn card(run: &Value, result: &Value) -> String {
    let id = esc(run["id"].as_str().unwrap_or(""));
    let status = run["status"].as_str().unwrap_or("");
    let class = match status {
        "ok" => "ok",
        "running" => "run",
        _ => "bad",
    };
    let m = &result["metrics"];
    let num = |k: &str, unit: &str| {
        m[k].as_f64()
            .map(|v| format!("{v:.2}{unit}"))
            .unwrap_or_default()
    };
    let video = run["video"]
        .as_str()
        .filter(|v| Path::new(v).is_file())
        .map(|v| {
            format!(
                "<video controls preload=\"metadata\" src=\"{}\"></video>",
                esc(&file_url(Path::new(v)))
            )
        })
        .unwrap_or_else(|| "<div class=\"none\">no video</div>".into());
    let rows: String = result["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let s = f["status"].as_str().unwrap_or("");
            format!(
                "<tr class=\"{}\"><td>{}</td><td>{}</td><td>{}</td></tr>",
                esc(s),
                esc(f["gate"].as_str().unwrap_or("")),
                esc(s),
                esc(f["detail"].as_str().unwrap_or(""))
            )
        })
        .collect();
    let next: String = result["next"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str())
        .map(|n| format!("<code>{}</code>", esc(n)))
        .collect();
    let stage = run["stage"]
        .as_str()
        .map(|s| format!(" Now: {}.", esc(s)))
        .unwrap_or_default();
    let board = run["storyboard"]
        .as_str()
        .map(|s| {
            format!(
                "<img class=\"board\" alt=\"storyboard\" src=\"{}\">",
                esc(&file_url(Path::new(s)))
            )
        })
        .unwrap_or_default();
    let queue = match status {
        "running" => format!("<p class=\"q\">Running.{stage} <code>scriptvox wait {id}</code><code>scriptvox cancel {id}</code></p>"),
        "died" => format!("<p class=\"q\">Stopped before it ended. <code>scriptvox resume {id}</code></p>"),
        _ => String::new(),
    };
    let error = result["error"]["message"]
        .as_str()
        .map(|e| format!("<p class=\"err\">{}</p>", esc(e)))
        .unwrap_or_default();
    format!(
        "<section><h2>{id} <span class=\"pill {class}\">{}</span></h2><p class=\"meta\">{} · {} · started {} · {}{}</p>{queue}{board}{video}{error}<table>{rows}</table><div class=\"next\">{next}</div>{}</section>\n",
        esc(status),
        esc(run["command"].as_str().unwrap_or("")),
        num("duration_s", " s"),
        esc(run["started"].as_str().unwrap_or("")),
        num("cost_usd", ""),
        if m["cost_usd"].is_number() { " USD" } else { "" },
        run["editor"].as_str().unwrap_or("")
    )
}

/// The whole page for these runs (each with its result.json).
pub fn page(project: &str, runs: &[(Value, Value)]) -> String {
    page_with(project, runs, false)
}

/// The page; with `edit`, the editor's own script may run (still no network: `connect-src` stays none).
pub fn page_with(project: &str, runs: &[(Value, Value)], edit: bool) -> String {
    page_live(project, runs, edit, false)
}

/// The page; `live`: it reloads itself every 5 s while `review --live` writes it again.
pub fn page_live(project: &str, runs: &[(Value, Value)], edit: bool, live: bool) -> String {
    let refresh = if live {
        "<meta http-equiv=\"refresh\" content=\"5\">"
    } else {
        ""
    };
    let (policy, script) = if edit {
        (
            "default-src 'none'; script-src 'unsafe-inline'; media-src file:; img-src file:; style-src 'unsafe-inline'",
            format!("<script>{EDITOR_JS}</script>"),
        )
    } else {
        (
            "default-src 'none'; media-src file:; img-src file:; style-src 'unsafe-inline'",
            String::new(),
        )
    };
    let cards: String = runs.iter().map(|(r, res)| card(r, res)).collect();
    let body = if cards.is_empty() {
        "<p class=\"none\">No runs in this project yet. Make one: <code>scriptvox make --brief brief.json</code></p>".to_string()
    } else {
        cards
    };
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"{policy}\">{refresh}<title>ScriptVox runs: {p}</title><style>\
body{{margin:0;background:#11151c;color:#e8eaf0;font:15px/1.45 system-ui,sans-serif}}main{{max-width:980px;margin:0 auto;padding:24px}}\
h1{{font-size:22px}}section{{background:#1a202b;border-radius:12px;padding:16px 18px;margin:0 0 18px}}h2{{font-size:17px;margin:0 0 4px}}\
.meta{{color:#9aa3b2;margin:0 0 10px}}video{{max-width:100%;max-height:420px;border-radius:8px;background:#000}}\
.pill{{font-size:12px;padding:2px 8px;border-radius:10px;vertical-align:middle}}.ok{{background:#1f5f3a}}.run{{background:#5f531f}}.bad{{background:#6b2430}}\
table{{border-collapse:collapse;width:100%;margin-top:10px;font-size:13px}}td{{padding:3px 6px;border-top:1px solid #2a3240;vertical-align:top}}\
tr.warn td:nth-child(2){{color:#f2c94c}}tr.fail td:nth-child(2){{color:#ff6b6b}}tr.pass td:nth-child(2){{color:#7ed99b}}\
code{{display:inline-block;background:#0b0e13;padding:2px 6px;border-radius:6px;margin:6px 6px 0 0}}.err{{color:#ff8a8a}}.none{{color:#9aa3b2}}\
.ed{{margin-top:12px}}.scene,.cue{{display:flex;gap:6px;margin:6px 0;align-items:flex-start}}.ed textarea{{flex:1;min-height:38px;background:#0b0e13;color:#e8eaf0;border:1px solid #2a3240;border-radius:6px}}\
.ed input,.ed select{{background:#0b0e13;color:#e8eaf0;border:1px solid #2a3240;border-radius:6px}}.ed input.t{{width:70px}}.ed input.card{{width:180px}}.wave{{width:100%;height:80px;object-fit:fill}}.board{{max-width:100%;border-radius:8px;margin:0 0 10px}}.q{{color:#f2c94c}}\
</style></head><body><main><h1>ScriptVox runs: {p}</h1>\n{body}</main>{script}</body></html>\n",
        p = esc(project)
    )
}

pub fn run(out: Option<PathBuf>, limit: usize, edit: bool) -> Envelope {
    write_page(out, limit, edit, false)
}

/// `review --live`: the page is written again every 3 s while a run of the project works, and reloads itself; it ends
/// when no run works (at most 2 hours).
pub fn live(out: Option<PathBuf>, limit: usize, edit: bool) -> Envelope {
    let started = std::time::Instant::now();
    loop {
        let env = write_page(out.clone(), limit, edit, true);
        let working = crate::run::list(Path::new("."), limit.clamp(1, 500))
            .iter()
            .any(|r| r["status"] == "running");
        if !env.ok || !working || started.elapsed().as_secs() > 7200 {
            // The last page does not reload: nothing changes any more.
            return write_page(out, limit, edit, false);
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

fn write_page(out: Option<PathBuf>, limit: usize, edit: bool, live: bool) -> Envelope {
    let project = Path::new(".");
    let runs: Vec<(Value, Value)> = crate::run::list(project, limit.clamp(1, 500))
        .into_iter()
        .map(|r| {
            let id = r["id"].as_str().unwrap_or("").to_string();
            let dir = project.join(".scriptvox/runs").join(&id);
            let read = |n: &str| -> Value {
                std::fs::read_to_string(dir.join(n))
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok())
                    .unwrap_or(Value::Null)
            };
            let res = read("result.json");
            let mut r = r;
            if r["status"] == "running" {
                r["stage"] = json!(crate::supervise::progress(project, &id).0);
            }
            let board = Path::new("scriptvox-out")
                .join(format!("{id}-storyboard"))
                .join("storyboard.png");
            if board.is_file() {
                r["storyboard"] = json!(std::path::absolute(&board).unwrap_or(board));
            }
            if edit && r["command"] == "make" {
                let brief = brief_of(&read("request.json"));
                let c =
                    cues(&std::fs::read_to_string(dir.join("captions.srt")).unwrap_or_default());
                let wave = waveform(Path::new("."), &dir, &id);
                r["editor"] = json!(editor(&id, &brief, &c, wave.as_deref()));
            }
            (r, res)
        })
        .collect();
    let name = std::env::current_dir()
        .ok()
        .and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let out = out.unwrap_or_else(|| PathBuf::from("scriptvox-out/review.html"));
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        // A relative page path (the default one too) sits in the project: no folder on the way may be a link.
        let chain = if d.is_relative() {
            crate::fs_safe::no_links(Path::new("."), d, false)
        } else {
            Ok(())
        };
        if let Err(e) = chain.and_then(|_| std::fs::create_dir_all(d)) {
            return Envelope::fail(
                "review",
                Exit::Error,
                format!("{}: {e}", d.display()),
                Some("Give --out a file in a writable folder.".into()),
            );
        }
    }
    if let Err(e) = crate::fs_safe::plain_file(&out)
        .and_then(|_| std::fs::write(&out, page_live(&name, &runs, edit, live)))
    {
        return Envelope::fail(
            "review",
            Exit::Error,
            format!("{}: {e}", out.display()),
            Some("Give --out a file in an existing writable folder.".into()),
        );
    }
    let mut env = Envelope::ok("review").with("runs", json!(runs.len()));
    env.artifacts.insert("page".into(), json!(out));
    env.next = vec![format!("Open {} in a browser.", out.display())];
    env
}

/// A picture of the run's sound for the caption editor: `<project>/scriptvox-out/review/<id>-wave.png`. None with no sound.
pub fn waveform(project: &Path, dir: &Path, id: &str) -> Option<PathBuf> {
    let sound = ["mix.wav", "master.wav", "voice.wav"]
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())?;
    // FFmpeg opens the picture's path itself: no link may be on the way to it.
    crate::fs_safe::no_links(project, Path::new("scriptvox-out/review"), true).ok()?;
    let ff = crate::engine_ffmpeg::Ffmpeg::locate(false, false).ok()?;
    let out = std::path::absolute(
        project
            .join("scriptvox-out/review")
            .join(format!("{id}-wave.png")),
    )
    .ok()?;
    std::fs::create_dir_all(out.parent()?).ok()?;
    let args: Vec<String> = vec![
        "-i".into(),
        std::path::absolute(&sound).ok()?.display().to_string(),
        "-filter_complex".into(),
        "showwavespic=s=1200x120:colors=#7aa2ff".into(),
        "-frames:v".into(),
        "1".into(),
        out.display().to_string(),
    ];
    ff.run(Path::new("."), &args, None).ok()?;
    Some(out)
}

/// `review --projects`: each project folder gets its own page (as `review` there), and one index page lists them all,
/// with the count of runs by state and the newest run. Read only, no script, no network.
pub fn projects(dirs: &[PathBuf], out: Option<PathBuf>, limit: usize, edit: bool) -> Envelope {
    let here = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => return Envelope::fail("review", Exit::Error, e.to_string(), None),
    };
    let mut rows = String::new();
    let mut listed = Vec::new();
    for d in dirs {
        let Ok(dir) = here.join(d).canonicalize() else {
            return Envelope::fail(
                "review",
                Exit::Usage,
                format!("{} is not a folder", d.display()),
                Some("Give project folders, each with a .scriptvox folder.".into()),
            );
        };
        if !dir.join(".scriptvox").is_dir() {
            return Envelope::fail(
                "review",
                Exit::Usage,
                format!(
                    "{} is not a ScriptVox project (no .scriptvox folder)",
                    dir.display()
                ),
                Some("Give the folders where you ran `scriptvox make`.".into()),
            );
        }
        let runs = crate::run::list(&dir, 500);
        let count = |st: &str| runs.iter().filter(|r| r["status"] == st).count();
        // The project's own page, made there; the working folder comes back after it.
        let made = std::env::set_current_dir(&dir).map(|_| run(None, limit, edit));
        let _ = std::env::set_current_dir(&here);
        if !made.as_ref().is_ok_and(|e| e.ok) {
            return Envelope::fail(
                "review",
                Exit::Error,
                format!("the page of {} failed", dir.display()),
                None,
            );
        }
        let page = dir.join("scriptvox-out/review.html");
        let newest = runs.first().map_or(String::new(), |r| {
            format!(
                "{} ({})",
                esc(r["id"].as_str().unwrap_or("")),
                esc(r["started"].as_str().unwrap_or(""))
            )
        });
        rows.push_str(&format!(
            "<tr><td><a href=\"{}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{newest}</td></tr>\n",
            esc(&file_url(&page)),
            esc(&dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            runs.len(),
            count("ok"),
            count("running"),
            runs.len() - count("ok") - count("running"),
        ));
        listed.push(json!({"folder": dir, "runs": runs.len(), "page": page}));
    }
    let out = out.unwrap_or_else(|| PathBuf::from("scriptvox-projects.html"));
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>ScriptVox projects</title><style>\
body{{margin:0;background:#11151c;color:#e8eaf0;font:15px/1.45 system-ui,sans-serif}}main{{max-width:980px;margin:0 auto;padding:24px}}\
table{{border-collapse:collapse;width:100%}}td,th{{padding:6px 8px;border-top:1px solid #2a3240;text-align:left}}a{{color:#8fb4ff}}th{{color:#9aa3b2;font-weight:600}}\
</style></head><body><main><h1>ScriptVox projects</h1><table><tr><th>Project</th><th>Runs</th><th>Done</th><th>Running</th><th>Failed or stopped</th><th>Newest</th></tr>\n{rows}</table></main></body></html>\n"
    );
    if let Err(e) = std::fs::write(&out, html) {
        return Envelope::fail(
            "review",
            Exit::Error,
            format!("{}: {e}", out.display()),
            Some("Give --out a file in an existing writable folder.".into()),
        );
    }
    let mut env = Envelope::ok("review").with("projects", json!(listed));
    env.artifacts.insert("page".into(), json!(out));
    env.next = vec![format!("Open {} in a browser.", out.display())];
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_waveform_is_not_written_through_a_link() {
        let d = tempfile::tempdir().unwrap();
        let (project, run) = (d.path().join("p"), d.path().join("run"));
        std::fs::create_dir_all(project.join("scriptvox-out/review")).unwrap();
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(run.join("voice.wav"), "x").unwrap();
        let target = d.path().join("outside.txt");
        std::fs::write(&target, "keep").unwrap();
        std::os::unix::fs::symlink(&target, project.join("scriptvox-out/review/r_1-wave.png"))
            .unwrap();
        assert_eq!(waveform(&project, &run, "r_1"), None);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
    }

    #[test]
    fn every_value_is_escaped_and_the_page_runs_no_script() {
        let run = json!({"id": "r_1", "command": "make", "status": "ok", "started": "2026-12-02 03:00", "video": "/nope.mp4"});
        let res = json!({"metrics": {"duration_s": 12.5, "cost_usd": 0.0},
            "findings": [{"gate": "words", "status": "warn", "detail": "<script>alert(1)</script> & \"x\""}],
            "next": ["scriptvox check r_1 --json"]});
        let p = page("my <proj>", &[(run, res)]);
        assert!(
            !p.contains("<script>")
                && p.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;x&quot;")
        );
        assert!(
            p.contains("default-src 'none'"),
            "a policy forbids script and the network"
        );
        assert!(p.contains("12.50 s") && p.contains("no video") && p.contains("my &lt;proj&gt;"));
        assert!(page("x", &[]).contains("No runs in this project yet"));
        assert_eq!(
            file_url(Path::new("/a b/v#1.mp4")),
            "file:///a%20b/v%231.mp4"
        );
    }

    /// The editor: a brief `resume --brief` takes (no run fields, no script beside scenes), cues from SRT, and JSON
    /// that cannot close its script tag; the page allows script but no network.
    #[test]
    fn the_editor_keeps_brief_fields_and_cannot_be_broken_out_of() {
        let req = json!({"script": "a b", "out": "x.mp4", "local_only": true, "aspect": "9:16", "music": null, "sfx": false,
            "scenes": [{"script": "a </script><b>", "media": "p.png", "seconds": null}]});
        let b = brief_of(&req);
        assert_eq!(
            b,
            json!({"aspect": "9:16", "scenes": [{"script": "a </script><b>", "media": "p.png"}]})
        );
        let c = cues("1\n00:00:00,100 --> 00:00:03,970\nFirst line\nsecond\n\n2\n00:00:04,000 --> 00:00:05,500\nNext\n");
        assert_eq!(c.len(), 2);
        assert_eq!(c[0]["text"], "First line\nsecond");
        assert!((c[1]["end"].as_f64().unwrap() - 5.5).abs() < 1e-9);
        let e = editor("r_1", &b, &c, None);
        assert!(!e.contains("</script><b>"), "{e}");
        let p = page_with("x", &[], true);
        assert!(
            p.contains("script-src 'unsafe-inline'")
                && !p.contains("connect-src")
                && p.contains("default-src 'none'")
        );
    }
}
