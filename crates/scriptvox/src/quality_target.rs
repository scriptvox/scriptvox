//! `export --format av1@93`: a copy at the highest CRF (the smallest file) whose picture still scores the asked VMAF.
//! Licence backlog row 26: the search idea (probe, bracket the target, interpolate the next probe, never probe a CRF
//! twice) learned from reading Av1an's target quality (GPL-3.0, `andean-condor/src/core/sequence/target_quality.rs`);
//! our own code for one whole video: short probes on parts spread over it, the worst part decides, and the full copy is
//! scored again after it is made. Spec: `docs/specs/export-quality.md`.

use std::path::Path;

use crate::engine_ffmpeg::Ffmpeg;

/// At most this many probe encodes.
pub const PROBES: usize = 6;
/// Seconds in each probe part.
const PART_S: f64 = 3.0;

/// `av1@93` as (format, VMAF target). `None` when there is no `@`.
pub fn parse(v: &str) -> Option<Result<(&str, f64), String>> {
    let (name, t) = v.split_once('@')?;
    Some(match t.parse::<f64>() {
        Ok(t) if (50.0..=99.0).contains(&t) && range(name).is_some() => Ok((name, t)),
        Ok(_) if range(name).is_none() => Err(format!(
            "format {name} has no quality target: av1, hevc and webm take @VMAF"
        )),
        _ => Err(format!(
            "{v}: the target is a VMAF score from 50 to 99, as in av1@93"
        )),
    })
}

/// The CRF range searched per format: from very good to very small.
pub fn range(name: &str) -> Option<(u32, u32)> {
    match name {
        "av1" => Some((18, 55)),
        "hevc" => Some((14, 40)),
        "webm" => Some((15, 55)),
        _ => None,
    }
}

/// The next CRF to probe, from the (crf, score) pairs so far; `None` when the bracket has no untried CRF.
/// A higher CRF gives a lower score. The bracket is the highest CRF that met the target and the lowest that missed it;
/// with a point on each side the next CRF is read off the line between them, else the middle of the bracket.
pub fn next(history: &[(u32, f64)], target: f64, (lo, hi): (u32, u32)) -> Option<u32> {
    let met = history.iter().filter(|h| h.1 >= target).max_by_key(|h| h.0);
    let missed = history.iter().filter(|h| h.1 < target).min_by_key(|h| h.0);
    let a = met.map_or(lo, |h| h.0);
    let b = missed.map_or(hi, |h| h.0);
    if b <= a + 1 && met.is_some() && missed.is_some() {
        return None;
    }
    let guess = match (met, missed) {
        (Some(&(c1, s1)), Some(&(c2, s2))) if s1 > s2 => {
            c1 as f64 + (s1 - target) / (s1 - s2) * (c2 - c1) as f64
        }
        _ => (a + b) as f64 / 2.0,
    };
    // Strictly inside the bracket and not tried yet; the nearest free CRF to the guess.
    let (first, last) = (
        if met.is_some() { a + 1 } else { a },
        if missed.is_some() { b - 1 } else { b },
    );
    if first > last {
        return None;
    }
    let g = (guess.round() as i64).clamp(first as i64, last as i64) as u32;
    (0..=last - first)
        .flat_map(|d| [g.checked_sub(d), g.checked_add(d)])
        .flatten()
        .find(|c| (first..=last).contains(c) && !history.iter().any(|h| h.0 == *c))
}

/// The CRF to use: the highest that met the target, else the lowest tried (the best the range gives).
pub fn pick(history: &[(u32, f64)], target: f64) -> Option<(u32, f64)> {
    history
        .iter()
        .filter(|h| h.1 >= target)
        .max_by_key(|h| h.0)
        .or_else(|| history.iter().min_by_key(|h| h.0))
        .copied()
}

/// The probe parts: (start, seconds). One part for a short video, else three at 20, 50 and 80 percent.
pub fn parts(secs: f64) -> Vec<(f64, f64)> {
    if secs <= PART_S * 4.0 {
        return vec![(0.0, secs)];
    }
    [0.2, 0.5, 0.8]
        .iter()
        .map(|f| ((secs * f - PART_S / 2.0).max(0.0), PART_S))
        .collect()
}

/// The mean VMAF of `encoded` against `source` from `start` for `secs` (`encoded` starts at 0 when `part`).
pub fn vmaf(
    ff: &Ffmpeg,
    encoded: &Path,
    source: &Path,
    start: f64,
    secs: f64,
    part: bool,
    subsample: u32,
) -> Result<f64, String> {
    let mut c = ff.command();
    c.args(["-hide_banner", "-nostdin", "-nostats"]);
    if !part {
        c.args(["-ss", &format!("{start:.3}")]);
    }
    c.arg("-t").arg(format!("{secs:.3}")).arg("-i").arg(encoded);
    c.args(["-ss", &format!("{start:.3}"), "-t", &format!("{secs:.3}")])
        .arg("-i")
        .arg(source);
    c.args([
        "-lavfi",
        &format!("[0:v]setpts=PTS-STARTPTS[a];[1:v]setpts=PTS-STARTPTS[b];[a][b]libvmaf=n_threads=2:n_subsample={subsample}"),
        "-f",
        "null",
        "-",
    ]);
    let o = c.output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&o.stderr);
    text.lines()
        .find_map(|l| l.split("VMAF score: ").nth(1))
        .and_then(|s| s.trim().parse().ok())
        .ok_or_else(|| format!("no VMAF score: {}", text.lines().last().unwrap_or("")))
}

#[cfg(test)]
mod tests {
    use super::*;

    // A made-up encoder: the score falls 1.1 per CRF step from 99 at CRF 18.
    fn score(c: u32) -> f64 {
        99.0 - 1.1 * (c as f64 - 18.0)
    }

    type Probe = (u32, f64);

    fn search(target: f64, r: (u32, u32)) -> (Vec<Probe>, Option<Probe>) {
        let mut h = Vec::new();
        while h.len() < PROBES {
            let Some(c) = next(&h, target, r) else { break };
            h.push((c, score(c)));
        }
        let p = pick(&h, target);
        (h, p)
    }

    #[test]
    fn finds_the_highest_crf_that_meets_the_target() {
        // 99 - 1.1 (c - 18) >= 93 holds up to c = 23.
        let (h, p) = search(93.0, (18, 55));
        assert_eq!(p.map(|p| p.0), Some(23), "{h:?}");
        assert!(h.len() <= PROBES);
        // No CRF is probed twice.
        let mut seen: Vec<u32> = h.iter().map(|h| h.0).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), h.len());
    }

    #[test]
    fn a_target_out_of_reach_gives_the_best_tried() {
        let (h, p) = search(99.5, (18, 55));
        assert_eq!(p.map(|p| p.0), Some(h.iter().map(|h| h.0).min().unwrap()));
        assert!(p.unwrap().1 < 99.5);
    }

    #[test]
    fn values_and_parts() {
        assert_eq!(parse("av1@93"), Some(Ok(("av1", 93.0))));
        assert!(parse("prores@93").unwrap().is_err());
        assert!(parse("av1@120").unwrap().is_err());
        assert_eq!(parse("av1"), None);
        assert_eq!(parts(10.0), vec![(0.0, 10.0)]);
        assert_eq!(parts(100.0).len(), 3);
    }
}
