//! `clips --by signals`: highlights from footage with no speech, by FFmpeg and our own measures only (no service).
//! Licence backlog row 17 (G092). Ideas from reading VideoHighlighter (AGPL-3.0, `modules/audio/loudness_bursts.py`,
//! `reaction_bursts.py`, `modules/segments/motion_curve.py`): loudness against a rolling median in robust standard
//! deviations, so it does not depend on how loud the file was mastered; a cut is not motion. Our own code and our own
//! score: each shot gets three signals and a mark from 0 to 10. Spec: `docs/specs/clips-signals.md`.

use std::path::Path;

use serde_json::{json, Value};

use crate::engine_ffmpeg::Ffmpeg;

/// Median absolute deviation to a standard deviation, for a normal spread.
const MAD_SIGMA: f64 = 1.4826;
/// Seconds on each side of "normal around here" for the loudness.
const LOUD_HALF: usize = 60;
/// A z-score counts up to this; one very loud second does not drown the other signals.
const Z_CAP: f64 = 4.0;
/// Sound below this is silence: no excursion is read from it.
const FLOOR_DB: f64 = -70.0;

/// The loudness of each second in dBFS (mono, 8 kHz). Empty when the video has no sound.
pub fn loudness(ff: &Ffmpeg, video: &Path) -> Result<Vec<f64>, String> {
    let o = ff
        .command()
        .args(["-hide_banner", "-nostdin", "-v", "error"])
        .args(crate::media_gate::input(video)?)
        .args(["-vn", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
        .output()
        .map_err(|e| format!("cannot start FFmpeg: {e}"))?;
    // One second is 16,000 bytes; each is read once, no copy of the samples is kept.
    Ok(o.stdout
        .chunks(16_000)
        .map(|sec| {
            let s = sec.as_chunks::<2>().0;
            let sum: f64 = s
                .iter()
                .map(|b| (f64::from(i16::from_le_bytes(*b)) / 32768.0).powi(2))
                .sum();
            let rms = (sum / s.len().max(1) as f64).sqrt();
            (20.0 * rms.max(1e-9).log10()).max(FLOOR_DB)
        })
        .collect())
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Each value in robust standard deviations above the median: of the values within `half` places on each side, or of
/// all when `half` is `None`. A flat neighbourhood gets a spread of `floor`, so tiny wiggles do not score.
pub fn robust_z(values: &[f64], half: Option<usize>, floor: f64) -> Vec<f64> {
    (0..values.len())
        .map(|i| {
            let (lo, hi) = half.map_or((0, values.len()), |h| {
                (i.saturating_sub(h), (i + h + 1).min(values.len()))
            });
            let mut w = values[lo..hi].to_vec();
            let m = median(&mut w);
            let mut dev: Vec<f64> = w.iter().map(|v| (v - m).abs()).collect();
            let s = (MAD_SIGMA * median(&mut dev)).max(floor);
            (values[i] - m) / s
        })
        .collect()
}

/// The three signals of each shot and its mark: `loud` (the loudest second against the two minutes around it), `motion`
/// (how much the picture changes inside the shot, against the other shots), `pace` (cuts in the 10 s around the shot,
/// against the rest of the video), each a z-score from 0 to 4; the mark is their mean on 0 to 10.
pub fn score(spans: &[(f64, f64)], loud_db: &[f64], motion: &[f64]) -> Vec<(u64, Value)> {
    let loud_z = robust_z(loud_db, Some(LOUD_HALF), 1.5);
    let motion_z = robust_z(motion, None, 0.005);
    let pace: Vec<f64> = spans
        .iter()
        .map(|&(s, e)| {
            let mid = (s + e) / 2.0;
            spans.iter().filter(|x| (x.0 - mid).abs() <= 5.0).count() as f64
        })
        .collect();
    let pace_z = robust_z(&pace, None, 0.5);
    let clamp = |z: f64| z.clamp(0.0, Z_CAP);
    spans
        .iter()
        .enumerate()
        .map(|(i, &(s, e))| {
            let secs = (s.floor() as usize)..(e.ceil() as usize).max(s.floor() as usize + 1);
            let (peak_at, loud) = secs.filter_map(|t| loud_z.get(t).map(|z| (t, *z))).fold(
                (s.floor() as usize, 0.0f64),
                |b, x| if x.1 > b.1 { x } else { b },
            );
            let (l, m, p) = (clamp(loud), clamp(motion_z[i]), clamp(pace_z[i]));
            let mark = ((l + m + p) / 3.0 / Z_CAP * 10.0).round() as u64;
            let r = |x: f64| (x * 10.0).round() / 10.0;
            (
                mark,
                json!({"loud": r(l), "loud_at": peak_at, "motion": r(m), "pace": r(p)}),
            )
        })
        .collect()
}

/// Why a shot scored, in words, for the answer: the strongest signal first.
pub fn why(signals: &Value) -> String {
    let mut parts: Vec<(f64, String)> = vec![
        (
            signals["loud"].as_f64().unwrap_or(0.0),
            format!("loud at {} s", signals["loud_at"]),
        ),
        (
            signals["motion"].as_f64().unwrap_or(0.0),
            "a lot of motion".into(),
        ),
        (
            signals["pace"].as_f64().unwrap_or(0.0),
            "fast cutting".into(),
        ),
    ];
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    let strong: Vec<String> = parts
        .into_iter()
        .filter(|p| p.0 >= 1.0)
        .map(|p| format!("{} ({:.1})", p.1, p.0))
        .collect();
    if strong.is_empty() {
        "nothing stands out".into()
    } else {
        strong.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_stands_out_from_its_own_neighbourhood() {
        // Quiet at -40 dB, a 2 s burst at -12 dB: the burst scores; the level of the whole file does not matter.
        let mut db = vec![-40.0; 60];
        db[30] = -12.0;
        db[31] = -12.0;
        let z = robust_z(&db, Some(LOUD_HALF), 1.5);
        assert!(z[30] > 4.0 && z[10].abs() < 0.01);
        let louder: Vec<f64> = db.iter().map(|d| d + 20.0).collect();
        assert_eq!(robust_z(&louder, Some(LOUD_HALF), 1.5), z);
    }

    #[test]
    fn the_loud_moving_shot_marks_highest() {
        let spans = [(0.0, 10.0), (10.0, 20.0), (20.0, 30.0)];
        let mut db = vec![-40.0; 30];
        db[14] = -10.0;
        let s = score(&spans, &db, &[0.01, 0.2, 0.01]);
        assert!(s[1].0 > s[0].0 && s[1].0 > s[2].0, "{s:?}");
        assert_eq!(s[1].1["loud_at"], 14);
        assert!(why(&s[1].1).starts_with("loud at 14 s"), "{}", why(&s[1].1));
        assert_eq!(why(&s[0].1), "nothing stands out");
    }
}
