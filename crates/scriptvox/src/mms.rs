//! Meta MMS-TTS voices: one opt-in local model a language, on the CPU, in its own plugin process
//! (`scriptvox setup voice-mms --lang <code>`, docs/specs/voice-mms.md). The table `registry/mms.toml` holds each
//! language's Hugging Face revision and the sha256 of its 5 files; the voice rows come from it.

use crate::provision::{self, Pin};
use serde::Deserialize;
use std::path::PathBuf;
use std::process::Command;

pub const ENGINE: &str = "mms";
const TABLE: &str = include_str!("../../../registry/mms.toml");
/// The licence of the weights, as data on the rows (never a gate).
pub const LICENCE: &str = "CC-BY-NC-4.0";

#[derive(Deserialize)]
pub struct Lang {
    /// The ScriptVox language code (ISO 639-1 when there is one).
    pub code: String,
    /// The model id after `facebook/mms-tts-`, also the voice id.
    pub id: String,
    /// English name first, then the language's own name, lower case, joined by `|`.
    pub names: String,
    pub script: String,
    pub revision: String,
    /// Measured on the sample line (docs/specs/voice-mms.md).
    pub words_per_s: f64,
    pub sample: String,
    pub sample_source: String,
    pub files: Vec<File>,
}

#[derive(Deserialize)]
pub struct File {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Deserialize)]
struct Table {
    lang: Vec<Lang>,
}

pub fn langs() -> &'static [Lang] {
    static T: std::sync::OnceLock<Vec<Lang>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        toml::from_str::<Table>(TABLE)
            .expect("registry/mms.toml parses")
            .lang
    })
}

pub fn find(code: &str) -> Option<&'static Lang> {
    langs().iter().find(|l| l.code == code)
}

/// The voice rows: one a language, local, free, word times spread by letter count.
pub fn voices() -> Vec<crate::voices::Voice> {
    langs()
        .iter()
        .map(|l| crate::voices::Voice {
            engine: ENGINE.into(),
            id: l.id.clone(),
            lang: l.code.clone(),
            gender: "one voice (MMS has one speaker a language)".into(),
            network: false,
            cost: "free".into(),
            timing: "estimated".into(),
            terms: format!(
                "local; Meta MMS-TTS weights {LICENCE} (facebook/mms-tts-{})",
                l.id
            ),
            key: None,
            commercial: false,
            model: Some(format!("facebook/mms-tts-{}@{}", l.id, &l.revision[..7])),
            usd_per_1k_chars: None,
            price_checked: None,
            price_source: None,
            takes_ipa: false,
            takes_tags: vec![],
            say: Default::default(),
            sample: None,
        })
        .collect()
}

/// The pinned files of one language: the address names the revision, and each file is checked by its sha256.
pub fn pins(l: &Lang) -> Vec<Pin> {
    l.files
        .iter()
        .map(|f| Pin {
            name: format!("mms-{}-{}", l.id, f.name),
            version: l.revision[..7].to_string(),
            target: "any".into(),
            url: format!(
                "https://huggingface.co/facebook/mms-tts-{}/resolve/{}/{}",
                l.id, l.revision, f.name
            ),
            sha256: f.sha256.clone(),
            size: f.size,
            licence: LICENCE.into(),
            strip: 0,
            bins: vec![f.name.clone()],
            raw: true,
            mirror: String::new(),
        })
        .collect()
}

macro_rules! plugin_files {
    ($($p:literal),* $(,)?) => { &[$(($p, include_str!(concat!("../../../plugins/mms/", $p)))),*] };
}

/// The plugin sources (Apache-2.0).
pub const FILES: &[(&str, &str)] = plugin_files![
    "pyproject.toml",
    "uv.lock",
    "scriptvox_mms/__init__.py",
    "scriptvox_mms/__main__.py"
];

pub fn plugin_dir() -> PathBuf {
    provision::data_dir()
        .join("plugins")
        .join("mms")
        .join(format!(
            "{}-{:016x}",
            env!("CARGO_PKG_VERSION"),
            provision::fnv(FILES)
        ))
}

/// One folder a model, its 5 files linked in: the model loader reads a folder.
pub fn models_dir() -> PathBuf {
    provision::data_dir().join("mms")
}

/// The plugin is prepared and every file of this voice is in its folder.
pub fn ready(id: &str) -> bool {
    let Some(l) = langs().iter().find(|l| l.id == id) else {
        return false;
    };
    plugin_dir().join(".scriptvox-ready").is_file()
        && l.files
            .iter()
            .all(|f| models_dir().join(&l.id).join(&f.name).is_file())
}

/// The plugin process: the worker's RPC module and the plugin on the path, the CPU only.
pub fn command() -> Result<Command, String> {
    let wdir = provision::worker_dir()?;
    let pdir = plugin_dir();
    let mut c = provision::plugin_command(&pdir, "scriptvox_mms")?;
    let sep = if cfg!(windows) { ";" } else { ":" };
    c.env(
        "PYTHONPATH",
        format!("{}{sep}{}", wdir.display(), pdir.display()),
    )
    .env("SCRIPTVOX_MMS_MODELS", models_dir())
    .env("CUDA_VISIBLE_DEVICES", "")
    .env("HF_HUB_OFFLINE", "1")
    .env("TRANSFORMERS_OFFLINE", "1");
    Ok(c)
}

/// `setup voice-mms --lang`: download one language's pinned files, link them into its folder, prepare the plugin.
pub fn install(l: &Lang, progress: &dyn Fn(&str)) -> Result<(), String> {
    let model = models_dir().join(&l.id);
    std::fs::create_dir_all(&model).map_err(|e| e.to_string())?;
    for p in pins(l) {
        let bin = provision::install(&p, progress)?.remove(0);
        let to = model.join(&p.bins[0]);
        let _ = std::fs::remove_file(&to);
        std::fs::hard_link(&bin, &to)
            .or_else(|_| std::fs::copy(&bin, &to).map(|_| ()))
            .map_err(|e| e.to_string())?;
    }
    let dir = plugin_dir();
    for (rel, body) in FILES {
        let f = dir.join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(f, body).map_err(|e| e.to_string())?;
    }
    provision::worker_dir()?;
    provision::prepare_worker(&dir, progress)
}

/// A language code from a name in the table (`hausa`, `тоҷикӣ`).
pub fn code_of(name: &str) -> Option<&'static str> {
    langs()
        .iter()
        .find(|l| l.names.split('|').any(|n| n == name))
        .map(|l| l.code.as_str())
}

/// The first sentence of the sample line: the preview text of the language.
pub fn preview(code: &str) -> Option<String> {
    let s = &find(code)?.sample;
    let end = s
        .char_indices()
        .find(|&(i, c)| matches!(c, '.' | '።' | '।' | '؟' | '?') && i > 20)
        .map_or(s.len(), |(i, c)| i + c.len_utf8());
    Some(s[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table is whole: unique codes and ids, a 40-hex revision, the 5 files with a 64-hex sha256, a sample in the
    /// language, a measured rate, and no code that an Edge row already speaks (MMS adds languages, it does not stand
    /// in for Edge).
    #[test]
    fn the_mms_table_is_whole_and_adds_only_new_languages() {
        let hex = |s: &str, n: usize| s.len() == n && s.chars().all(|c| c.is_ascii_hexdigit());
        let edge: Vec<String> = crate::voices::all()
            .into_iter()
            .filter(|v| v.engine != ENGINE)
            .flat_map(|v| {
                v.lang
                    .split(',')
                    .map(|l| l.trim().to_string())
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        for l in langs() {
            assert!(seen.insert(&l.code), "{} twice", l.code);
            assert!(!edge.contains(&l.code), "{} already has a voice", l.code);
            assert!(hex(&l.revision, 40), "{}", l.code);
            let names: Vec<&str> = l.files.iter().map(|f| f.name.as_str()).collect();
            assert_eq!(
                names,
                [
                    "config.json",
                    "model.safetensors",
                    "special_tokens_map.json",
                    "tokenizer_config.json",
                    "vocab.json"
                ],
                "{}",
                l.code
            );
            assert!(
                l.files.iter().all(|f| hex(&f.sha256, 64) && f.size > 0),
                "{}",
                l.code
            );
            assert!((0.8..4.0).contains(&l.words_per_s), "{}", l.code);
            assert!(l.sample.split_whitespace().count() >= 8, "{}", l.code);
            assert_eq!(
                code_of(l.names.split('|').next().unwrap()),
                Some(l.code.as_str())
            );
            let p = &pins(l)[1];
            assert_eq!(
                p.url,
                format!(
                    "https://huggingface.co/facebook/mms-tts-{}/resolve/{}/model.safetensors",
                    l.id, l.revision
                )
            );
        }
    }
}
