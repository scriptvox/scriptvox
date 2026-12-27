//! `scriptvox export <run> --bundle <folder or .zip>` (docs/specs/export-bundle.md): the export folder plus the run's
//! brief, its receipt, its storyboard or takes sheet, and a static `index.html` that opens from any computer: relative
//! links only, no script, no `file://`.

use crate::envelope::Envelope;
use crate::exit::Exit;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The two picture parts a bundle copies from the project: the run's `takes.png` and its storyboard.
fn parts(run: &str) -> [(PathBuf, &'static str); 2] {
    // The run id names folders: only an id that `safe_id` accepts (no separator, no `..`).
    let run = if crate::run::safe_id(run) { run } else { "-" };
    [
        (
            Path::new(".scriptvox/runs").join(run).join("takes.png"),
            "takes.png",
        ),
        (
            Path::new("scriptvox-out")
                .join(format!("{run}-storyboard"))
                .join("storyboard.png"),
            "storyboard.png",
        ),
    ]
}

/// Before anything is written: every part is a plain file, reached through folders that are not links. A copy
/// follows a link, so the bundle takes nothing else.
pub fn check(run: &str) -> std::io::Result<()> {
    parts(run).iter().try_for_each(|(from, _)| {
        from.parent()
            .map_or(Ok(()), |d| {
                crate::fs_safe::no_links(Path::new("."), d, false)
            })
            .and_then(|_| crate::fs_safe::plain_file(from))
    })
}

/// Adds the run's parts and the page to `folder` (already an export folder), then zips it when `zip` is given.
pub fn finish(mut env: Envelope, run: &str, folder: &Path, zip: Option<&Path>) -> Envelope {
    let dir = Path::new(".scriptvox/runs").join(if crate::run::safe_id(run) { run } else { "-" });
    let read = |p: &Path| -> Value {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null)
    };
    let req = read(&dir.join("request.json"));
    if req.is_object() {
        let brief = crate::review::brief_of(&req);
        let _ = std::fs::write(
            folder.join("brief.json"),
            serde_json::to_string_pretty(&brief).unwrap_or_default(),
        );
    }
    // The plan that ran: plan id, rows, pins, cost and the stock it took. Its paths of this machine become the
    // bundle's own file names.
    let mut receipt = read(&dir.join("receipt.json"));
    if receipt.is_object() {
        receipt["video"] = json!("video.mp4");
        receipt["credits"] = json!(folder
            .join("credits.txt")
            .is_file()
            .then_some("credits.txt"));
        let _ = std::fs::write(
            folder.join("receipt.json"),
            serde_json::to_string_pretty(&receipt).unwrap_or_default(),
        );
    }
    // `check` ran before the export folder was written; checked again here, just before the copies.
    if let Err(e) = check(run) {
        return Envelope::fail("export", Exit::Usage, e.to_string(), None);
    }
    for (from, name) in parts(run) {
        if from.is_file() {
            let _ = std::fs::copy(&from, folder.join(name));
        }
    }
    let meta = read(&folder.join("metadata.json"));
    let mut files = list(folder);
    files.retain(|f| f != "index.html");
    let page = page(
        &meta,
        &files,
        &std::fs::read_to_string(folder.join("credits.txt")).unwrap_or_default(),
    );
    if let Err(e) = std::fs::write(folder.join("index.html"), page) {
        return Envelope::fail(
            "export",
            Exit::Error,
            format!("{}: {e}", folder.display()),
            Some("Check the folder.".into()),
        );
    }
    files.push("index.html".into());
    files.sort();
    let abs = |p: &Path| json!(std::path::absolute(p).unwrap_or(p.to_path_buf()));
    let mut at = abs(folder);
    if let Some(z) = zip {
        if let Err(e) = zip_folder(folder, &files, z) {
            return Envelope::fail(
                "export",
                Exit::Error,
                format!("{}: {e}", z.display()),
                Some("Check the folder.".into()),
            );
        }
        at = abs(z);
        env.artifacts.insert("bundle_folder".into(), abs(folder));
    }
    env.artifacts.insert("bundle".into(), at);
    env.with("bundle_files", json!(files))
}

/// Every file under `folder`, as relative paths with `/`.
fn list(folder: &Path) -> Vec<String> {
    fn walk(root: &Path, d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => walk(root, &p, out),
                Ok(t) if t.is_file() => {
                    if let Ok(r) = p.strip_prefix(root) {
                        out.push(r.to_string_lossy().replace('\\', "/"));
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(folder, folder, &mut out);
    out.sort();
    out
}

/// A relative link for a file of the bundle: each part of the path encoded.
fn href(f: &str) -> String {
    f.split('/')
        .map(|s| {
            s.bytes()
                .map(|b| match b {
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                        (b as char).to_string()
                    }
                    b => format!("%{b:02X}"),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The bundle's page: the video, its sheet, the credits and every file. No script, nothing from outside. No `<track>`:
/// the captions are in the picture already, and Chrome refuses a track from a `file:` page.
pub fn page(meta: &Value, files: &[String], credits: &str) -> String {
    let esc = crate::review::esc;
    let has = |f: &str| files.iter().any(|x| x == f);
    let title = meta["title"].as_str().unwrap_or("ScriptVox video");
    let poster = if has("cover.jpg") {
        " poster=\"cover.jpg\""
    } else {
        ""
    };
    let sheets: String = ["storyboard.png", "takes.png"]
        .iter()
        .filter(|f| has(f))
        .map(|f| {
            format!(
                "<h2>{}</h2><img alt=\"{f}\" src=\"{f}\">",
                if *f == "takes.png" {
                    "Takes"
                } else {
                    "Storyboard"
                }
            )
        })
        .collect();
    let credits = if credits.trim().is_empty() {
        String::new()
    } else {
        format!("<h2>Credits</h2><pre>{}</pre>", esc(credits.trim()))
    };
    let terms = format!(
        "<p class=\"meta\">{} · commercial_ok: {} · {}</p>",
        meta["duration_s"]
            .as_f64()
            .map(|s| format!("{s:.1} s"))
            .unwrap_or_default(),
        esc(&meta["commercial_ok"].to_string()),
        esc(meta["made_with"].as_str().unwrap_or("scriptvox"))
    );
    let links: String = files
        .iter()
        .map(|f| format!("<li><a href=\"{}\">{}</a></li>", esc(&href(f)), esc(f)))
        .collect();
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'self' file:; script-src 'none'; style-src 'unsafe-inline'\">\
<title>{t}</title><style>body{{margin:0;background:#11151c;color:#e8eaf0;font:15px/1.45 system-ui,sans-serif}}main{{max-width:980px;margin:0 auto;padding:24px}}\
h1{{font-size:22px}}h2{{font-size:17px}}.meta{{color:#9aa3b2}}video,img{{max-width:100%;max-height:640px;border-radius:8px;background:#000}}\
pre{{white-space:pre-wrap;background:#1a202b;padding:12px;border-radius:8px}}a{{color:#8ab4ff}}</style></head><body><main>\
<h1>{t}</h1>{terms}<video controls preload=\"metadata\" src=\"video.mp4\"{poster}></video>{sheets}{credits}<h2>Files</h2><ul>{links}</ul>\
</main></body></html>\n",
        t = esc(title)
    )
}

/// The listed files of `folder` into one zip, by the same relative names.
fn zip_folder(folder: &Path, files: &[String], out: &Path) -> Result<(), String> {
    let f = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for name in files {
        z.start_file(name.as_str(), opts)
            .map_err(|e| e.to_string())?;
        let mut src = std::fs::File::open(folder.join(name)).map_err(|e| e.to_string())?;
        std::io::copy(&mut src, &mut z).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// The folder for `--bundle`: the path itself, or for `x.zip` the folder `x` beside it.
pub fn folder_of(bundle: &Path) -> (PathBuf, bool) {
    let zip = bundle
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    (
        if zip {
            bundle.with_extension("")
        } else {
            bundle.to_path_buf()
        },
        zip,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_links_only_relative_files_and_the_zip_lists_the_same() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("b");
        std::fs::create_dir_all(f.join("hls")).unwrap();
        for n in [
            "video.mp4",
            "captions.vtt",
            "credits.txt",
            "metadata.json",
            "hls/index.m3u8",
            "takes.png",
        ] {
            std::fs::write(f.join(n), n).unwrap();
        }
        std::fs::write(
            f.join("metadata.json"),
            r#"{"title":"A <b>test</b>","duration_s":3.0}"#,
        )
        .unwrap();
        let env = finish(
            Envelope::ok("export"),
            "r_none",
            &f,
            Some(&d.path().join("b.zip")),
        );
        let page = std::fs::read_to_string(f.join("index.html")).unwrap();
        assert!(
            !page.contains("file://")
                && !page.contains("<script")
                && !page.contains(&d.path().display().to_string())
        );
        assert!(page.contains("A &lt;b&gt;test"), "{page}");
        // Every src and href is a file of the bundle.
        for part in page.split(['"']).collect::<Vec<_>>().windows(2) {
            if part[0].ends_with("src=")
                || part[0].ends_with("href=")
                || part[0].ends_with("poster=")
            {
                assert!(f.join(part[1]).is_file(), "{}", part[1]);
            }
        }
        let files: Vec<String> = serde_json::from_value(env.extra["bundle_files"].clone()).unwrap();
        assert!(
            files.contains(&"index.html".to_string())
                && files.contains(&"hls/index.m3u8".to_string())
        );
        let z = zip::ZipArchive::new(std::fs::File::open(d.path().join("b.zip")).unwrap()).unwrap();
        let mut names: Vec<String> = z.file_names().map(|n| n.unwrap().into_owned()).collect();
        names.sort();
        assert_eq!(names, files);
        assert_eq!(
            folder_of(Path::new("x/out.ZIP")),
            (PathBuf::from("x/out"), true)
        );
        assert_eq!(
            folder_of(Path::new("x/out")),
            (PathBuf::from("x/out"), false)
        );
    }
}
