//! `scriptvox packs` (docs/specs/packs.md): element packs made by others, kept in the data folder. A pack is a folder
//! with `pack.toml` (name, licence, source, author, files) and its HTML templates (the contract of `html/`: page clock,
//! `window.scriptvoxReady`, `window.scriptvoxData`, `/*BOOT*/` for our helpers) and Lottie files. A brief uses one as
//! `html: "pack:<pack>/<file>.html"`, or a Lottie file in `html_data.file` of the `lottie` template. The licence and
//! source are data for the credits, never a gate.

use crate::envelope::Envelope;
use crate::exit::Exit;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pack {
    pub name: String,
    pub licence: String,
    pub source: String,
    pub author: String,
    pub files: Vec<String>,
}

/// The file kinds a pack may hold: the ones the browser part serves.
const KINDS: [&str; 22] = [
    "html", "htm", "css", "js", "mjs", "json", "geojson", "svg", "png", "jpg", "jpeg", "webp",
    "gif", "avif", "woff", "woff2", "ttf", "otf", "mp4", "webm", "mp3", "wav",
];
const MAX_FILE: u64 = 5_000_000;
const MAX_PACK: u64 = 50_000_000;

pub fn root() -> PathBuf {
    crate::provision::data_dir().join("packs")
}

fn safe_name(n: &str) -> bool {
    (1..=40).contains(&n.len())
        && !n.starts_with('-')
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A file name of `pack.toml`: relative, no `..`, no dot part, `/` only, an allowed kind.
fn safe_file(f: &str) -> bool {
    let p = Path::new(f);
    !f.is_empty()
        && !f.contains('\\')
        && p.components().all(|c| matches!(c, std::path::Component::Normal(s) if !s.to_string_lossy().starts_with('.')))
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| KINDS.contains(&e.to_ascii_lowercase().as_str()))
}

fn read_toml(folder: &Path) -> Result<Pack, String> {
    let t = std::fs::read_to_string(folder.join("pack.toml"))
        .map_err(|e| format!("{}: {e}", folder.join("pack.toml").display()))?;
    let p: Pack = toml::from_str(&t).map_err(|e| format!("pack.toml: {e}"))?;
    if !safe_name(&p.name) {
        return Err(format!(
            "pack name \"{}\": use a-z, 0-9 and -, at most 40",
            p.name
        ));
    }
    if let Some(f) = p.files.iter().find(|f| !safe_file(f)) {
        return Err(format!(
            "file \"{f}\": a relative path inside the pack, no dot part, one of: {}",
            KINDS.join(", ")
        ));
    }
    if p.files.is_empty() {
        return Err("pack.toml lists no files".into());
    }
    Ok(p)
}

fn fail(msg: impl Into<String>, fix: &str) -> Envelope {
    Envelope::fail("packs", Exit::Usage, msg, Some(fix.into()))
}

/// `packs add <folder>`: checks the pack and copies its listed files into the data folder. The same name again
/// replaces the old copy.
pub fn add(folder: &Path) -> Envelope {
    let pack = match read_toml(folder) {
        Ok(p) => p,
        Err(e) => return fail(e, "Give a folder with a pack.toml: name, licence, source, author, files (see `scriptvox packs --help`)."),
    };
    let Ok(base) = folder.canonicalize() else {
        return fail(
            format!("{} is not a folder", folder.display()),
            "Give the pack's folder.",
        );
    };
    let mut total = 0;
    for f in &pack.files {
        let p = folder.join(f);
        // A real file inside the pack: no symbolic link, nothing that resolves outside.
        let meta = std::fs::symlink_metadata(&p);
        let inside = p.canonicalize().is_ok_and(|r| r.starts_with(&base));
        match meta {
            Ok(m) if m.is_file() && inside => {
                if m.len() > MAX_FILE {
                    return fail(
                        format!("{f}: over 5 MB"),
                        "Keep each file of a pack at most 5 MB.",
                    );
                }
                total += m.len();
            }
            _ => {
                return fail(
                    format!("{f}: not a file inside the pack"),
                    "List only files of the pack folder, not links.",
                )
            }
        }
    }
    if total > MAX_PACK {
        return fail("the pack is over 50 MB", "Split it into smaller packs.");
    }
    let to = root().join(&pack.name);
    let tmp = root().join(format!(".{}.new", pack.name));
    let copy = || -> std::io::Result<()> {
        let _ = std::fs::remove_dir_all(&tmp);
        for f in &pack.files {
            let d = tmp.join(f);
            std::fs::create_dir_all(d.parent().unwrap_or(&tmp))?;
            std::fs::copy(folder.join(f), d)?;
        }
        std::fs::write(
            tmp.join("pack.toml"),
            toml::to_string(&pack).unwrap_or_default(),
        )?;
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(&tmp, &to)
    };
    if let Err(e) = copy() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Envelope::fail(
            "packs",
            Exit::Error,
            format!("{}: {e}", to.display()),
            Some("Check the data folder.".into()),
        );
    }
    let mut env = Envelope::ok("packs")
        .with("pack", json!(pack))
        .with("use", json!(uses(&pack)));
    env.artifacts.insert("pack_dir".into(), json!(to));
    env
}

/// How a brief names each file of the pack.
fn uses(p: &Pack) -> Vec<String> {
    p.files
        .iter()
        .filter_map(|f| match Path::new(f).extension()?.to_str()? {
            "html" | "htm" => Some(format!("\"html\": \"pack:{}/{f}\"", p.name)),
            "json" => Some(format!(
                "\"html\": \"template:lottie\", \"html_data\": {{\"file\": \"pack:{}/{f}\"}}",
                p.name
            )),
            _ => None,
        })
        .collect()
}

/// `packs list`: every pack in the data folder, with its licence and source.
pub fn list() -> Envelope {
    let mut packs: Vec<Value> = std::fs::read_dir(root())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| read_toml(&e.path()).ok())
        .map(|p| json!({"name": p.name, "licence": p.licence, "source": p.source, "author": p.author, "files": p.files, "use": uses(&p)}))
        .collect();
    packs.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Envelope::ok("packs").with("packs", json!(packs))
}

/// `pack:<pack>/<file>`: the pack and the file, both checked, or an error to show. None: not a pack reference.
pub fn resolve(spec: &str) -> Option<Result<(Pack, String), String>> {
    let rest = spec.strip_prefix("pack:")?;
    let (name, file) = rest.split_once('/').unwrap_or((rest, ""));
    Some((|| {
        if !safe_name(name) {
            return Err(format!("\"{spec}\": no such pack name"));
        }
        let p = read_toml(&root().join(name))
            .map_err(|_| format!("no pack \"{name}\": run `scriptvox packs add <folder>` first"))?;
        if !p.files.iter().any(|f| f == file) {
            return Err(format!(
                "pack \"{name}\" has no file \"{file}\" (it has: {})",
                p.files.join(", ")
            ));
        }
        Ok((p, file.to_string()))
    })())
}

/// The `pack:` references of one scene: its `html`, and `file` of its `html_data`.
pub fn refs(html: Option<&Path>, data: Option<&Value>) -> Vec<String> {
    html.and_then(|h| h.to_str())
        .into_iter()
        .chain(data.and_then(|d| d["file"].as_str()))
        .filter(|s| s.starts_with("pack:"))
        .map(String::from)
        .collect()
}

/// The first bad `pack:` reference of a scene, as a message.
pub fn check(html: Option<&Path>, data: Option<&Value>) -> Option<String> {
    refs(html, data).iter().find_map(|r| resolve(r)?.err())
}

/// The content of every pack file a scene uses, for the plan id. Empty with no pack: an old brief keeps its id.
pub fn id_part(html: Option<&Path>, data: Option<&Value>) -> String {
    refs(html, data)
        .iter()
        .filter_map(|r| resolve(r)?.ok())
        .map(|(p, f)| {
            let h = crate::store::hash_file(&root().join(&p.name).join(&f)).unwrap_or_default();
            format!("pack:{}/{f}={h};{};", p.name, p.licence)
        })
        .collect()
}

/// Copies the pack into the run folder (`pack-<name>/`, inside the project, so the page route serves it) and gives
/// the copied file. An HTML file gets our helpers in place of `/*BOOT*/`.
fn into_run(spec: &str, run_dir: &Path) -> Result<PathBuf, String> {
    let (p, file) = resolve(spec).ok_or("not a pack reference")??;
    let to = run_dir.join(format!("pack-{}", p.name));
    for f in &p.files {
        let d = to.join(f);
        std::fs::create_dir_all(d.parent().unwrap_or(&to)).map_err(|e| e.to_string())?;
        std::fs::copy(root().join(&p.name).join(f), &d).map_err(|e| e.to_string())?;
    }
    let out = to.join(&file);
    if matches!(
        Path::new(&file).extension().and_then(|e| e.to_str()),
        Some("html" | "htm")
    ) {
        let body = std::fs::read_to_string(&out).map_err(|e| e.to_string())?;
        std::fs::write(&out, body.replace("/*BOOT*/", crate::browser::BOOT))
            .map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// The page and data of one scene for the render: a pack page copied into the run folder, and a pack file in
/// `html_data.file` given as its path in the run folder (the `lottie` template loads it from there).
pub fn for_render(
    html: &Path,
    data: Option<&Value>,
    run_dir: &Path,
) -> Result<(Option<PathBuf>, Option<Value>), String> {
    let page = match html.to_str().filter(|h| h.starts_with("pack:")) {
        Some(h) => Some(into_run(h, run_dir)?),
        None => None,
    };
    let mut data = data.cloned();
    if let Some(d) = data.as_mut() {
        if let Some(f) = d["file"]
            .as_str()
            .filter(|f| f.starts_with("pack:"))
            .map(String::from)
        {
            let p = into_run(&f, run_dir)?;
            d["file"] = json!(project_path(&p, Path::new("."))?);
        }
    }
    Ok((page, data))
}

/// The page loads a data file from the project root (the page route's root), so its path is relative to it. The run
/// folder may be given as an absolute path (3 Dec 2026: the first real run failed on that).
fn project_path(p: &Path, project: &Path) -> Result<String, String> {
    let p = p.canonicalize().map_err(|e| e.to_string())?;
    let base = project.canonicalize().map_err(|e| e.to_string())?;
    let rel = p
        .strip_prefix(&base)
        .map_err(|_| "the run folder is outside the project")?;
    Ok(rel.to_string_lossy().replace('\\', "/"))
}

/// The packs that the scenes use: one credits line each, and the list for the receipt.
pub fn used<'a>(scenes: impl Iterator<Item = (Option<&'a Path>, Option<&'a Value>)>) -> Vec<Pack> {
    let mut out: Vec<Pack> = Vec::new();
    for (h, d) in scenes {
        for r in refs(h, d) {
            if let Some(Ok((p, _))) = resolve(&r) {
                if !out.iter().any(|x| x.name == p.name) {
                    out.push(p);
                }
            }
        }
    }
    out
}

pub fn credit(p: &Pack) -> String {
    format!(
        "Element pack \"{}\" by {}, {}, {}",
        p.name, p.author, p.licence, p.source
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_files_stay_inside_the_pack() {
        assert!(
            safe_name("my-pack2")
                && !safe_name("../x")
                && !safe_name("A")
                && !safe_name("-x")
                && !safe_name("")
        );
        assert!(safe_file("t.html") && safe_file("lottie/ball.json"));
        for bad in [
            "../t.html",
            "/etc/t.html",
            ".env.json",
            "a/.git/x.json",
            "x.exe",
            "a\\b.html",
            "t",
            "",
        ] {
            assert!(!safe_file(bad), "{bad}");
        }
        assert!(resolve("template:bars").is_none());
        assert!(resolve("pack:../x/y.html").unwrap().is_err());
        assert_eq!(
            refs(
                Some(Path::new("template:lottie")),
                Some(&json!({"file": "pack:a/b.json"}))
            ),
            ["pack:a/b.json"]
        );
        assert_eq!(id_part(Some(Path::new("p.html")), None), "");
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join(".scriptvox/runs/r_1/pack-a/b.json");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "{}").unwrap();
        let abs = std::path::absolute(&f).unwrap();
        assert_eq!(
            project_path(&abs, t.path()).unwrap(),
            ".scriptvox/runs/r_1/pack-a/b.json"
        );
        assert!(project_path(t.path(), f.parent().unwrap()).is_err());
    }
}
