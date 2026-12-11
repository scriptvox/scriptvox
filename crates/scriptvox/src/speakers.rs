//! Speaker labels with no paid row (licence backlog row 7, G020; docs/specs/speakers.md): `analyze --speakers` with
//! no speech row that tells speakers apart transcribes locally, takes a voice print of each sentence
//! (`scriptvox-speakers`, on the CPU), groups them, and writes `S1`, `S2` on the words in the order they first speak.

use crate::provision::{install, installed, pin};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const PIN: &str = "speakers-wespeaker";

fn weights() -> Option<PathBuf> {
    Some(installed(&pin(PIN)?)?.remove(0))
}

/// True when `setup speakers` has run.
pub fn ready() -> bool {
    weights().is_some()
}

/// `setup speakers`: the pinned voice print weights, checked by their sha256.
pub fn install_files(progress: &dyn Fn(&str)) -> Result<(), String> {
    install(&pin(PIN).ok_or(format!("no pin for {PIN}"))?, progress).map(|_| ())
}

/// 16 kHz mono 16-bit WAV samples (what `analyze` makes from the source).
fn samples(wav: &Path) -> Result<Vec<f32>, String> {
    let b = std::fs::read(wav).map_err(|e| format!("{}: {e}", wav.display()))?;
    let at = b
        .windows(4)
        .position(|w| w == b"data")
        .ok_or("the sound file has no data chunk")?
        + 8;
    Ok(b.get(at..)
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
        .collect())
}

/// Puts `speaker` (`S1`, `S2`, ...) on each word: one voice print per sentence of `words`, grouped. Returns how many
/// speakers were heard.
pub fn label(wav: &Path, words: &mut [Value]) -> Result<usize, String> {
    let net =
        scriptvox_speakers::VoicePrint::load(&weights().ok_or("run `scriptvox setup speakers`")?)
            .map_err(|e| e.to_string())?;
    let pcm = samples(wav)?;
    let said = crate::analyze::sentences(words);
    let spans: Vec<(f64, f64)> = said
        .iter()
        .map(|s| {
            (
                s["start"].as_f64().unwrap_or(0.0),
                s["end"].as_f64().unwrap_or(0.0),
            )
        })
        .collect();
    let rate = f64::from(scriptvox_speakers::RATE);
    let prints: Vec<Option<Vec<f32>>> = spans
        .iter()
        .map(|&(a, b)| {
            let (i, j) = ((a * rate) as usize, ((b * rate) as usize).min(pcm.len()));
            (b - a >= scriptvox_speakers::MIN_PRINT_S && i < j)
                .then(|| net.embed(&pcm[i..j]).ok())
                .flatten()
        })
        .collect();
    let who = scriptvox_speakers::speakers(&spans, &prints, scriptvox_speakers::SAME_SPEAKER);
    for w in words.iter_mut() {
        let mid = (w["start"].as_f64().unwrap_or(0.0) + w["end"].as_f64().unwrap_or(0.0)) / 2.0;
        let k = spans
            .iter()
            .position(|&(a, b)| mid >= a && mid <= b)
            .or_else(|| {
                (0..spans.len()).min_by(|&x, &y| {
                    let d = |i: usize| (mid - (spans[i].0 + spans[i].1) / 2.0).abs();
                    d(x).total_cmp(&d(y))
                })
            });
        if let Some(n) = k.and_then(|k| who[k]) {
            w["speaker"] = json!(format!("S{}", n + 1));
        }
    }
    Ok(who.iter().flatten().max().map_or(0, |m| m + 1))
}
