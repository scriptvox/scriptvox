//! `scriptvox timeline <run>` (agent-first, owner 2 Dec 2026; docs/specs/timeline.md): a run's scenes as JSON, and
//! edits by scene number (order, trim, retime, words, media, take, remove), written as a brief that `resume` makes
//! again. The `serve` page sends the same edits through this command; it has no edit of its own.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The edits, each by the scene numbers of the run (1-based), before any reorder.
#[derive(Debug, Default, Clone)]
pub struct Edits {
    /// The new order, as scene numbers: `3,1,2`. A scene left out is removed.
    pub order: Option<Vec<usize>>,
    /// `2=1.5:6` the part of scene 2's clip that plays (`media_from`, `media_to`); `2=1.5:` from 1.5 to the end.
    pub trim: Vec<String>,
    /// `4=3.5` the length of a scene with no words.
    pub seconds: Vec<String>,
    /// `1=New words` the words of scene 1.
    pub text: Vec<String>,
    /// `2=clips/b.mp4` another clip or picture for scene 2 (inside the project).
    pub media: Vec<String>,
    /// `3` remove scene 3.
    pub remove: Vec<usize>,
    /// `2=a kite at dusk` new words for scene 2's generated shot: a new clip or still is made (and priced).
    pub prompt: Vec<String>,
}

impl Edits {
    pub fn is_empty(&self) -> bool {
        self.order.is_none()
            && self.trim.is_empty()
            && self.seconds.is_empty()
            && self.text.is_empty()
            && self.media.is_empty()
            && self.remove.is_empty()
            && self.prompt.is_empty()
    }
}

fn read_json(p: &Path) -> Value {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// An error and its own fix (agent-first eval 3 Dec night: every error had the same fix). `<run>` in the fix is the
/// run's id.
pub type Fail = (String, String);

fn bad(m: impl Into<String>, fix: impl Into<String>) -> Fail {
    (m.into(), fix.into())
}

const RUNS: &str =
    "`scriptvox status --json` lists the runs; give the run_id of one that `make` made.";
const SCENES: &str = "`scriptvox timeline <run> --json` shows the scenes and their numbers.";

/// The run's request, or why there is none.
pub fn request(project: &Path, run: &str) -> Result<Value, Fail> {
    if !crate::run::safe_id(run) {
        return Err(bad(format!("{run} is not a run id"), RUNS));
    }
    let r = read_json(
        &project
            .join(".scriptvox/runs")
            .join(run)
            .join("request.json"),
    );
    if r.is_null() {
        return Err(bad(format!("{run} has no saved request"), RUNS));
    }
    Ok(r)
}

/// The scenes of a run as an agent reads them: number, words, start, end and length, what shows, the clip part,
/// the generate prompt and the takes made.
pub fn show(project: &Path, run: &str) -> Result<Value, Fail> {
    let req = request(project, run)?;
    let dir = project.join(".scriptvox/runs").join(run);
    let starts: Vec<f64> = read_json(&dir.join("scenes.json"))
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let total = read_json(&dir.join("result.json"))["metrics"]["duration_s"].as_f64();
    let takes = read_json(&dir.join("takes.json"));
    let brief = crate::review::brief_of(&req);
    let scenes: Vec<Value> = brief["scenes"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, s)| {
            let r2 = |x: f64| (x * 100.0).round() / 100.0;
            let start = starts.get(i).copied().map(r2);
            let end = starts.get(i + 1).copied().or(total).map(r2);
            let shows = if s.get("media").is_some() {
                "media"
            } else if s.get("generate").is_some() {
                "generate"
            } else if s.get("stock").is_some() {
                "stock"
            } else if s.get("html").is_some() {
                "html"
            } else {
                "background"
            };
            let made: Vec<Value> = takes
                .as_array()
                .into_iter()
                .flatten()
                .filter(|t| t["scene"] == i + 1)
                .map(|t| json!({"take": t["take"], "used": t["used"]}))
                .collect();
            json!({"scene": i + 1, "script": s["script"], "start": start, "end": end,
                "length": start.zip(end).map(|(a, b)| ((b - a) * 100.0).round() / 100.0),
                "shows": shows, "media": s["media"], "media_from": s["media_from"], "media_to": s["media_to"],
                "seconds": s["seconds"], "prompt": s["generate"]["prompt"], "takes": made})
        })
        .collect();
    Ok(json!({"run": run, "duration_s": total, "scenes": scenes}))
}

fn split_eq(s: &str) -> Result<(usize, &str), Fail> {
    const FIX: &str = "Write it as <scene number>=<value>, like 2=New words. `scriptvox timeline <run> --json` gives the numbers.";
    let (n, v) = s
        .split_once('=')
        .ok_or_else(|| bad(format!("{s:?}: give <scene>=<value>"), FIX))?;
    let n: usize = n
        .trim()
        .parse()
        .map_err(|_| bad(format!("{s:?}: the scene is a number"), FIX))?;
    Ok((n, v.trim()))
}

fn num(v: &str, what: &str) -> Result<f64, Fail> {
    v.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x >= 0.0)
        .ok_or_else(|| {
            bad(
                format!("{what} {v:?} is not a number of seconds"),
                "Give seconds as a number, like 1.5.",
            )
        })
}

/// The run's brief with the edits: every scene number is the run's own, then the order (and removes) is applied.
pub fn apply(project: &Path, req: &Value, e: &Edits) -> Result<Value, Fail> {
    let mut brief = crate::review::brief_of(req);
    let Some(scenes) = brief["scenes"].as_array().cloned() else {
        return Err(bad(
            "this run has no scenes: a timeline needs a brief with `scenes`",
            "Write its brief with `scenes`, then `scriptvox resume <run> --brief <file> --json`.",
        ));
    };
    let n = scenes.len();
    let mut scenes = scenes;
    let at = |k: usize| -> Result<usize, Fail> {
        (1..=n)
            .contains(&k)
            .then_some(k - 1)
            .ok_or_else(|| bad(format!("scene {k}: the run has scenes 1 to {n}"), SCENES))
    };
    for t in &e.trim {
        let (k, v) = split_eq(t)?;
        let i = at(k)?;
        let (a, b) = v.split_once(':').ok_or_else(|| {
            bad(
                format!("{t:?}: a trim is <scene>=<from>:<to>, like 2=1.5:6"),
                "Give the seconds of the clip to keep, like --trim 2=1.5:6 (or 2=1.5: to the end).",
            )
        })?;
        let s = &mut scenes[i];
        let m = s["media"].as_str().unwrap_or("");
        if !["mp4", "mov", "webm", "mkv", "m4v"]
            .iter()
            .any(|x| m.to_ascii_lowercase().ends_with(&format!(".{x}")))
        {
            return Err(bad(
                format!("scene {k} has no clip to trim (`media` is not a video)"),
                "Trim a scene whose `media` is a clip (see `timeline <run> --json`), or give it one with --media first.",
            ));
        }
        let from = if a.is_empty() { 0.0 } else { num(a, "from")? };
        s["media_from"] = json!(from);
        if b.is_empty() {
            if let Some(o) = s.as_object_mut() {
                o.remove("media_to");
            }
        } else {
            let to = num(b, "to")?;
            if to <= from + 0.1 {
                return Err(bad(
                    format!("{t:?}: the end must be after the start"),
                    "Give a <to> larger than <from>, like 2=1.5:6.",
                ));
            }
            s["media_to"] = json!(to);
        }
    }
    for t in &e.text {
        let (k, v) = split_eq(t)?;
        let i = at(k)?;
        scenes[i]["script"] = json!(v);
        if !v.is_empty() {
            if let Some(o) = scenes[i].as_object_mut() {
                o.remove("seconds");
            }
        } else if scenes[i].get("seconds").is_none() {
            scenes[i]["seconds"] = json!(3.0);
        }
    }
    for t in &e.seconds {
        let (k, v) = split_eq(t)?;
        let i = at(k)?;
        let x = num(v, "seconds")?;
        if !(0.2..=600.0).contains(&x) {
            return Err(bad(
                format!("{t:?}: seconds are 0.2 to 600"),
                "Give seconds from 0.2 to 600, like --seconds 3=4.",
            ));
        }
        if let Some(w) = scenes[i]["script"]
            .as_str()
            .map(str::trim)
            .filter(|w| !w.is_empty())
        {
            // Agent-first eval 5 Dec: "make scene 2 longer" had no path that keeps the words; a pause at their end does.
            return Err(bad(
                format!("scene {k} has words: it lasts as long as its words. Change the words, or set `--text {k}=` (empty) first"),
                format!("To hold scene {k} longer with its words, end them with a pause and keep the pace: --text {k}=\"{w} [pause 2]\" --keep-pace (MCP `keep_pace: true`). Or give --text {k}= (empty) with --seconds."),
            ));
        }
        scenes[i]["seconds"] = json!(x);
    }
    for t in &e.prompt {
        let (k, v) = split_eq(t)?;
        let i = at(k)?;
        if scenes[i].get("generate").is_none() || v.is_empty() {
            return Err(bad(
                format!("scene {k} has no `generate`, or the prompt is empty"),
                "Give words after the =, for a scene with a `prompt` in `timeline <run> --json`.",
            ));
        }
        scenes[i]["generate"]["prompt"] = json!(v);
    }
    for t in &e.media {
        let (k, v) = split_eq(t)?;
        let i = at(k)?;
        let p = project.join(v);
        let inside = p
            .canonicalize()
            .ok()
            .zip(project.canonicalize().ok())
            .is_some_and(|(f, r)| f.starts_with(r) && f.is_file());
        if !inside {
            return Err(bad(
                format!("{v}: give a file inside the project"),
                "Give the path of a file in the project folder, relative to it, like clips/b.mp4.",
            ));
        }
        let s = &mut scenes[i];
        if let Some(o) = s.as_object_mut() {
            for f in ["media_from", "media_to", "stock", "open_image", "generate"] {
                o.remove(f);
            }
        }
        s["media"] = json!(v);
    }
    let order: Vec<usize> = match &e.order {
        Some(o) => {
            let mut seen = std::collections::HashSet::new();
            for &k in o {
                at(k)?;
                if !seen.insert(k) {
                    return Err(bad(
                        format!("scene {k} is twice in --order"),
                        "Name each scene once, like --order 3,1,2 (a scene left out is removed).",
                    ));
                }
            }
            o.clone()
        }
        None => (1..=n).collect(),
    };
    for &k in &e.remove {
        at(k)?;
    }
    let kept: Vec<Value> = order
        .iter()
        .filter(|k| !e.remove.contains(k))
        .map(|&k| scenes[k - 1].clone())
        .collect();
    if kept.is_empty() {
        return Err(bad(
            "no scene is left",
            "Keep at least one scene: remove fewer, or name one in --order.",
        ));
    }
    brief["scenes"] = json!(kept);
    if let Some(o) = brief.as_object_mut() {
        o.remove("script");
    }
    Ok(brief)
}

/// Where the edited brief goes: the project folder (a brief's paths are read from its own folder).
pub fn brief_path(project: &Path) -> PathBuf {
    project.join("scriptvox-edit.json")
}

/// Keep the documented retry path when free. Another edit or a user's file
/// at that path must survive, and relative media still resolve in the project.
pub fn save_brief(project: &Path, brief: &Value) -> std::io::Result<PathBuf> {
    use std::io::Write;
    let body = serde_json::to_vec_pretty(brief)?;
    let mut path = brief_path(project);
    for n in 0.. {
        match std::fs::File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(&body)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if !path.is_symlink()
                    && path.is_file()
                    && std::fs::read(&path).is_ok_and(|old| old == body)
                {
                    return Ok(path);
                }
                path = project.join(format!("scriptvox-edit-{}.json", n + 1));
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_use_the_run_numbers_then_the_order() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("b.mp4"), b"x").unwrap();
        let req = json!({"tts": "none", "scenes": [
            {"script": "One.", "media": "a.png"},
            {"script": "Two.", "media": "clip.mp4", "media_from": 1.0, "media_to": 4.0},
            {"script": "", "seconds": 2.0, "media": "c.png"}]});
        let cleared = apply(
            d.path(),
            &req,
            &Edits {
                text: vec!["1=".into()],
                seconds: vec!["1=2.5".into()],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(cleared["scenes"][0]["seconds"], 2.5);
        let e = Edits {
            order: Some(vec![3, 1, 2]),
            trim: vec!["2=1.5:5.5".into()],
            seconds: vec!["3=4".into()],
            text: vec!["1=First.".into()],
            ..Default::default()
        };
        let b = apply(d.path(), &req, &e).unwrap();
        let s = b["scenes"].as_array().unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!(
            (s[0]["seconds"].as_f64(), s[1]["script"].as_str()),
            (Some(4.0), Some("First."))
        );
        assert_eq!(
            (s[2]["media_from"].as_f64(), s[2]["media_to"].as_f64()),
            (Some(1.5), Some(5.5))
        );
        // Remove, and a trim to the end.
        let e = Edits {
            remove: vec![1],
            trim: vec!["2=2:".into()],
            ..Default::default()
        };
        let b = apply(d.path(), &req, &e).unwrap();
        assert_eq!(b["scenes"].as_array().unwrap().len(), 2);
        assert!(b["scenes"][0].get("media_to").is_none());
        // Refused: a scene out of range, a trim of a picture, seconds on a scene with words, a twice in the order,
        // a media file outside the project.
        let mut fixes = std::collections::HashSet::new();
        for bad in [
            Edits {
                trim: vec!["9=1:2".into()],
                ..Default::default()
            },
            Edits {
                trim: vec!["1=1:2".into()],
                ..Default::default()
            },
            Edits {
                seconds: vec!["1=3".into()],
                ..Default::default()
            },
            Edits {
                order: Some(vec![1, 1, 2]),
                ..Default::default()
            },
            Edits {
                media: vec!["2=../x.mp4".into()],
                ..Default::default()
            },
            Edits {
                remove: vec![1, 2, 3],
                ..Default::default()
            },
        ] {
            let (m, fix) = apply(d.path(), &req, &bad).unwrap_err();
            fixes.insert(fix.clone());
            assert!(!fix.is_empty() && fix != m, "{bad:?}");
        }
        // Each error has its own fix (agent-first eval 3 Dec night: all had one).
        assert_eq!(fixes.len(), 6, "{fixes:?}");
        // A longer scene with words: the fix gives the command that keeps the words (eval 5 Dec).
        let longer = Edits {
            seconds: vec!["1=9".into()],
            ..Default::default()
        };
        let fix = apply(d.path(), &req, &longer).unwrap_err().1;
        assert!(
            fix.contains("--text 1=\"One. [pause 2]\" --keep-pace"),
            "{fix}"
        );
        assert!(request(d.path(), "nope")
            .unwrap_err()
            .1
            .contains("scriptvox status"));
        let e = Edits {
            media: vec!["2=b.mp4".into()],
            ..Default::default()
        };
        let b = apply(d.path(), &req, &e).unwrap();
        assert!(b["scenes"][1].get("media_from").is_none() && b["scenes"][1]["media"] == "b.mp4");
    }
}
