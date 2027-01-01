//! `scriptvox persona` (docs/specs/persona.md): saved people an agent keeps and uses by name. A persona is
//! `<data>/personas/<name>/persona.json` with its pictures copied in beside it, each named by its sha256. A brief
//! takes one as `"character": {"persona": "maya"}` (or in `characters`), and a scene as `"media": "persona:maya"` or
//! `"persona:maya:2"`. The brief loads it into plain fields (`merge`), so `request.json` holds the full values and the
//! persona's content hash.

use crate::envelope::Envelope;
use crate::exit::Exit;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MAX_PICTURES: usize = 4;
const MAX_PICTURE: u64 = 10_000_000;
const MAX_ABOUT: usize = 400;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Picture {
    pub file: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Persona {
    pub name: String,
    pub pictures: Vec<Picture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_sample: Option<Picture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

impl Persona {
    /// sha256 over what a run takes from the persona: the pictures in order, voice, look and about. No path, no time.
    pub fn hash(&self) -> String {
        use sha2::{Digest, Sha256};
        let shas: Vec<&str> = self.pictures.iter().map(|p| p.sha256.as_str()).collect();
        let mut data =
            json!({"pictures": shas, "voice": self.voice, "look": self.look, "about": self.about});
        if let Some(sample) = &self.voice_sample {
            data["voice_sample"] = json!(sample.sha256);
        }
        let t = data.to_string();
        Sha256::digest(t.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn view(&self) -> Value {
        let dir = root().join(&self.name);
        json!({"name": self.name, "sha256": self.hash(), "voice": self.voice, "look": self.look, "about": self.about,
            "voice_sample": self.voice_sample.as_ref().map(|s|json!({"file":dir.join(&s.file),"sha256":s.sha256})),
            "pictures": self.pictures.iter().map(|p| json!({"file": dir.join(&p.file), "sha256": p.sha256})).collect::<Vec<_>>(),
            "use": {"character": {"persona": self.name}, "media": format!("persona:{}", self.name)}})
    }
}

pub fn root() -> PathBuf {
    crate::provision::data_dir().join("personas")
}

/// Set by `scriptvox mcp` (with roots) and `serve` on the child when the saved personas are outside their folders.
/// Then no persona is read, written or taken as a stored file: the real guard under the roots, whatever the gate
/// made of the arguments.
pub const OFF_VAR: &str = "SCRIPTVOX_PERSONA_OFF";
pub const OFF_MSG: &str =
    "personas are off here: the saved personas are outside the folders of this server";
pub const OFF_FIX: &str = "Put the pictures in the brief as project files, or ask the person to start the server with the data folder's personas/ inside --read-root (and --write-root to add or remove).";

/// Any value turns off reading; `write` turns off only `add` and `remove`.
pub fn off() -> bool {
    std::env::var_os(OFF_VAR).is_some_and(|v| !v.is_empty() && v != "write")
}

fn write_off() -> bool {
    std::env::var_os(OFF_VAR).is_some_and(|v| !v.is_empty())
}

/// True when `personas/` is inside none of these folders: the child gets `OFF_VAR`.
pub fn outside(roots: &[PathBuf]) -> bool {
    let r = root();
    let r = r.canonicalize().unwrap_or(r);
    !roots.iter().any(|x| r.starts_with(x))
}

fn safe_name(n: &str) -> bool {
    (1..=40).contains(&n.len())
        && !n.starts_with('-')
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `file` is `<sha256>.<ext>` with 64 lower hex, `sha256` is that same stem, and the extension is a-z or 0-9.
fn stored_name_ok(file: &str, sha256: &str) -> bool {
    let hex = |s: &str| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    file.split_once('.').is_some_and(|(stem, ext)| {
        hex(stem)
            && stem == sha256
            && !ext.is_empty()
            && ext
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// A saved persona, its name checked first and each picture's sha256 checked again.
pub fn load(name: &str) -> Result<Persona, String> {
    if !safe_name(name) {
        return Err(format!(
            "persona \"{name}\": a name is a-z, 0-9 and -, at most 40"
        ));
    }
    let dir = root().join(name);
    let text = std::fs::read_to_string(dir.join("persona.json"))
        .map_err(|_| format!("persona \"{name}\" is not saved"))?;
    let p: Persona = serde_json::from_str(&text)
        .map_err(|e| format!("persona \"{name}\": persona.json: {e}"))?;
    if p.pictures.is_empty() || p.name != name {
        return Err(format!("persona {name}: invalid record"));
    }
    for pic in p.pictures.iter().chain(&p.voice_sample) {
        // Fail closed, before any path is built: the name must be `<sha256>.<ext>` as `add` writes it, so a
        // hand-edited persona.json cannot point out of its folder.
        if !stored_name_ok(&pic.file, &pic.sha256) {
            return Err(format!(
                "persona \"{name}\": picture name {:?} is not one that `persona add` writes",
                pic.file
            ));
        }
        let got = crate::provision::sha256_of(&dir.join(&pic.file)).unwrap_or_default();
        if got != pic.sha256 {
            return Err(format!(
                "persona \"{name}\": picture {} changed or is missing",
                pic.file
            ));
        }
    }
    Ok(p)
}

fn fail(msg: impl Into<String>, fix: &str) -> Envelope {
    Envelope::fail("persona", Exit::Usage, msg, Some(fix.into()))
}

pub struct AddArgs {
    pub name: String,
    pub pictures: Vec<PathBuf>,
    pub voice_sample: Option<PathBuf>,
    pub voice: Option<String>,
    pub look: Option<String>,
    pub about: Option<String>,
}

/// Save a persona. The same name again replaces it (the old pictures stay on disk until `remove`, so an older
/// run's request still finds them).
pub fn add(a: AddArgs) -> Envelope {
    if write_off() {
        return fail(OFF_MSG, OFF_FIX);
    }
    if !safe_name(&a.name) {
        return fail(
            format!("persona name \"{}\"", a.name),
            "Use a-z, 0-9 and -, at most 40.",
        );
    }
    if a.pictures.is_empty() || a.pictures.len() > MAX_PICTURES {
        return fail(
            format!("{} pictures", a.pictures.len()),
            "Give 1 to 4 pictures with --picture.",
        );
    }
    if let Some(v) = &a.voice {
        let ok = v.split_once(':').is_some_and(|(e, i)| {
            crate::voices::all().iter().any(|row| row.engine == e)
                && !i.is_empty()
                && !v.contains(char::is_whitespace)
        });
        if !ok {
            return fail(
                format!("voice \"{v}\""),
                "Give the voice as engine:id, for example kokoro-rust:af_heart (`scriptvox voices` lists them).",
            );
        }
    }
    if let Some(l) = &a.look {
        if !crate::media::LOOKS.iter().any(|(n, _)| n == l) {
            let names: Vec<&str> = crate::media::LOOKS.iter().map(|(n, _)| *n).collect();
            return fail(
                format!("look \"{l}\""),
                &format!("Use one of: {}.", names.join(", ")),
            );
        }
    }
    if a.about
        .as_ref()
        .is_some_and(|t| t.chars().count() > MAX_ABOUT)
    {
        return fail(
            "about is too long",
            "Describe the person in at most 400 characters.",
        );
    }
    // The pictures are part of the project, as the files a brief names; each is plain picture data by its first bytes.
    let project = Path::new(".").canonicalize().unwrap_or_default();
    let store = root();
    let dir = store.join(&a.name);
    if store.is_symlink() || dir.is_symlink() {
        return fail(
            "Linked persona folder",
            "Use a folder inside the persona store.",
        );
    }
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return fail(e.to_string(), "Check the persona folder.");
    }
    let Ok(store) = store.canonicalize() else {
        return fail("Cannot resolve persona store", "Check the persona folder.");
    };
    if !dir.canonicalize().is_ok_and(|p| p == store.join(&a.name)) {
        return fail("Persona outside the store", "Check the persona folder.");
    }
    let voice_sample = if let Some(sample) = a.voice_sample {
        if !sample.canonicalize().is_ok_and(|p| p.starts_with(&project)) {
            return fail(
                "Voice sample outside the project",
                "Copy the sample into the project.",
            );
        }
        let (bytes, _) = match crate::generate::voice_reference(&sample, 30) {
            Ok(data) => data,
            Err(mut e) => {
                e.command = "persona".into();
                return *e;
            }
        };
        use sha2::Digest;
        let sha256 = sha2::Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let ext = sample
            .canonicalize()
            .unwrap_or(sample)
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let file = format!("{sha256}.{ext}");
        let saved = {
            use std::io::Write;
            let path = dir.join(&file);
            match std::fs::File::create_new(&path) {
                Ok(mut f) => f.write_all(&bytes),
                Err(e)
                    if e.kind() == std::io::ErrorKind::AlreadyExists
                        && !path.is_symlink()
                        && crate::provision::sha256_of(&path).ok().as_ref() == Some(&sha256) =>
                {
                    Ok(())
                }
                Err(e) => Err(e),
            }
        };
        if let Err(e) = saved {
            return fail(e.to_string(), "Check the persona folder.");
        }
        Some(Picture { file, sha256 })
    } else {
        None
    };
    let mut pics = Vec::new();
    for f in &a.pictures {
        let real = match f.canonicalize() {
            Ok(r) => r,
            Err(_) => return fail(format!("{} does not exist", f.display()), "Check the path."),
        };
        if !real.starts_with(&project) {
            return fail(
                format!("{} is outside this project folder", f.display()),
                "Copy the picture into the project.",
            );
        }
        if crate::media::kind_of(&real) != Some(crate::media::Kind::Image)
            || std::fs::metadata(&real).map_or(0, |m| m.len()) > MAX_PICTURE
        {
            return fail(
                format!("{} is not a picture of at most 10 MB", f.display()),
                "Give a PNG, JPEG or WebP file.",
            );
        }
        if let Err(why) = crate::media_gate::check(&real) {
            return fail(why, "Give a real picture file.");
        }
        let sha = match crate::provision::sha256_of(&real) {
            Ok(s) => s,
            Err(e) => return fail(format!("{}: {e}", f.display()), "Check the file."),
        };
        let ext = real
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let name = format!("{sha}.{ext}");
        if let Err(e) = std::fs::copy(&real, dir.join(&name)) {
            return Envelope::fail(
                "persona",
                Exit::Error,
                format!("{}: {e}", dir.display()),
                None,
            );
        }
        pics.push(Picture {
            file: name,
            sha256: sha,
        });
    }
    let replaced = dir.join("persona.json").is_file();
    let p = Persona {
        name: a.name,
        pictures: pics,
        voice_sample,
        voice: a.voice,
        look: a.look,
        about: a.about.filter(|t| !t.trim().is_empty()),
    };
    let text = serde_json::to_string_pretty(&p).unwrap_or_default();
    if let Err(e) = std::fs::write(dir.join("persona.json"), text) {
        return Envelope::fail(
            "persona",
            Exit::Error,
            format!("{}: {e}", dir.display()),
            None,
        );
    }
    let mut env = Envelope::ok("persona")
        .with("persona", p.view())
        .with("replaced", json!(replaced));
    env.next = vec![format!(
        "Put \"character\": {{\"persona\": \"{n}\"}} in a brief (voice, look, words; generated scenes start from the picture) \
         and \"media\": \"persona:{n}\" in each scene that shows the picture with no image row, then scriptvox plan --brief b.json --json",
        n = p.name
    )];
    env
}

pub fn list() -> Envelope {
    let mut all: Vec<Value> = std::fs::read_dir(root())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| load(&e.file_name().to_string_lossy()).ok())
        .map(|p| p.view())
        .collect();
    all.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Envelope::ok("persona").with("personas", json!(all))
}

pub fn show(name: &str) -> Envelope {
    match load(name) {
        Ok(p) => Envelope::ok("persona").with("persona", p.view()),
        Err(e) => fail(e, "Run `scriptvox persona list` for the saved names."),
    }
}

pub fn remove(name: &str) -> Envelope {
    if write_off() {
        return fail(OFF_MSG, OFF_FIX);
    }
    // Not `load`: a persona with a broken picture can still be removed.
    if !safe_name(name) || !root().join(name).join("persona.json").is_file() {
        return fail(
            format!("persona \"{name}\" is not saved"),
            "Run `scriptvox persona list` for the saved names.",
        );
    }
    match std::fs::remove_dir_all(root().join(name)) {
        Ok(()) => Envelope::ok("persona").with("removed", json!(name)),
        Err(e) => Envelope::fail("persona", Exit::Error, format!("{name}: {e}"), None),
    }
}

/// `persona:<name>` or `persona:<name>:<n>` (n from 1): the stored picture. None: not a persona reference.
fn picture_of(spec: &str) -> Option<Result<PathBuf, String>> {
    let rest = spec.strip_prefix("persona:")?;
    let (name, n) = match rest.rsplit_once(':') {
        Some((name, n)) => (name, n.parse::<usize>().unwrap_or(0)),
        None => (rest, 1),
    };
    Some(load(name).and_then(|p| {
        let pic = n
            .checked_sub(1)
            .and_then(|i| p.pictures.get(i))
            .ok_or(format!(
                "persona \"{name}\" has {} pictures, not {n}",
                p.pictures.len()
            ))?;
        Ok(root().join(name).join(&pic.file))
    }))
}

/// Fill a brief (as JSON, before it is read) from the personas it names. In each `character` with `persona`: `file`
/// (first picture), `prompt` (about) and `name`, when the character does not set them, and `persona_sha256` always.
/// The first persona's voice and look fill `tts`, `voice` and `look` when the brief sets none. A scene `media` of
/// `persona:<name>[:<n>]` becomes the stored picture. The brief wins.
pub fn merge(v: &mut Value) -> Result<(), String> {
    if off() && named_in(v) {
        return Err(OFF_MSG.into());
    }
    let mut first: Option<Persona> = None;
    let mut cast: Vec<&mut Value> = Vec::new();
    let obj = v.as_object_mut().ok_or("a brief is a JSON object")?;
    let (mut character, mut characters) = (obj.remove("character"), obj.remove("characters"));
    cast.extend(character.iter_mut());
    if let Some(Value::Array(l)) = characters.as_mut() {
        cast.extend(l.iter_mut());
    }
    for c in cast {
        let Some(name) = c.get("persona").and_then(|n| n.as_str()).map(String::from) else {
            continue;
        };
        let p = load(&name)?;
        let file = root().join(&name).join(&p.pictures[0].file);
        let c = c.as_object_mut().ok_or("a character is a JSON object")?;
        c.entry("file").or_insert(json!(file));
        if let Some(sample) = &p.voice_sample {
            c.entry("voice_sample")
                .or_insert_with(|| json!(root().join(&name).join(&sample.file)));
        }
        if let Some(about) = &p.about {
            c.entry("prompt").or_insert(json!(about));
        }
        c.entry("name").or_insert(json!(name));
        c.insert("persona_sha256".into(), json!(p.hash()));
        first.get_or_insert(p);
    }
    if let Some(c) = character {
        obj.insert("character".into(), c);
    }
    if let Some(c) = characters {
        obj.insert("characters".into(), c);
    }
    let unset = |o: &serde_json::Map<String, Value>, k: &str| o.get(k).is_none_or(|x| x.is_null());
    if let Some(p) = first {
        if let Some((engine, id)) = p.voice.as_deref().and_then(|x| x.split_once(':')) {
            if unset(obj, "tts") && unset(obj, "voice") {
                obj.insert("tts".into(), json!(engine));
                obj.insert("voice".into(), json!(id));
            }
        }
        if let Some(l) = &p.look {
            if unset(obj, "look") {
                obj.insert("look".into(), json!(l));
            }
        }
    }
    for s in obj
        .get_mut("scenes")
        .and_then(|s| s.as_array_mut())
        .into_iter()
        .flatten()
    {
        if let Some(m) = s.get_mut("media") {
            if let Some(r) = m.as_str().and_then(picture_of) {
                *m = json!(r?);
            }
        }
    }
    Ok(())
}

/// The JSON names a saved persona: a `persona` field or a `persona:` string anywhere. MCP roots check this.
pub fn named_in(v: &Value) -> bool {
    match v {
        Value::String(s) => s.starts_with("persona:"),
        Value::Array(a) => a.iter().any(named_in),
        Value::Object(o) => o.iter().any(|(k, x)| k == "persona" || named_in(x)),
        _ => false,
    }
}

/// A stored persona picture: `make` takes it as a project file.
pub fn is_stored(real: &Path) -> bool {
    !off() && root().canonicalize().is_ok_and(|r| real.starts_with(r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_persona_without_a_sample_still_loads() {
        let sha = "a".repeat(64);
        let old = json!({"name":"amy","pictures":[{"file":format!("{sha}.png"),"sha256":sha}]});
        let p: Persona = serde_json::from_value(old.clone()).unwrap();
        assert!(p.voice_sample.is_none());
        assert_eq!(serde_json::to_value(p).unwrap(), old);
    }

    #[test]
    fn names_are_checked_before_any_path() {
        assert!(load("../x").unwrap_err().contains("a-z, 0-9"));
        assert!(load("Maya").unwrap_err().contains("a-z, 0-9"));
        assert!(!safe_name("-x") && safe_name("maya-2"));
        let mut v = json!({"character": {"persona": "../../etc"}});
        assert!(merge(&mut v).unwrap_err().contains("a-z, 0-9"));
        let mut v = json!({"scenes": [{"media": "persona:a/b"}]});
        assert!(merge(&mut v).unwrap_err().contains("a-z, 0-9"));
    }

    #[test]
    fn a_stored_picture_name_fails_closed() {
        let h = "a".repeat(64);
        assert!(stored_name_ok(&format!("{h}.png"), &h));
        assert!(!stored_name_ok("../x", ""));
        assert!(!stored_name_ok(".png", ""));
        assert!(!stored_name_ok(&format!("{h}.png"), ""));
        assert!(!stored_name_ok(&format!("{h}.png"), &"b".repeat(64)));
        assert!(!stored_name_ok(
            &format!("{}.png", "A".repeat(64)),
            &"A".repeat(64)
        ));
        assert!(!stored_name_ok(&format!("{h}./png"), &h));
        assert!(!stored_name_ok(&h, &h));
    }

    #[test]
    fn the_hash_covers_pictures_voice_look_and_about() {
        let mut p = Persona {
            name: "maya".into(),
            pictures: vec![Picture {
                file: "a.png".into(),
                sha256: "a".into(),
            }],
            voice_sample: None,
            voice: Some("kokoro-rust:af_heart".into()),
            look: None,
            about: None,
        };
        let h = p.hash();
        p.name = "other".into();
        assert_eq!(p.hash(), h, "the name is not content");
        p.look = Some("warm".into());
        assert_ne!(p.hash(), h);
    }
}
