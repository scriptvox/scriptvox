//! Fit a subtitle file that is early, late or on another frame rate to the speech of its video
//! (`edit --captions-file late.srt@sync`). See docs/specs/subsync.md: the design is ours, written in Rust after
//! reading how AutoSubSync and the tools it drives solve this (licence backlog row 22, 8 Dec 2026).
//!
//! The speech is the complement of FFmpeg's silences. A fit is a frame-rate scale and a shift per cue. Each cue scores
//! the seconds it overlaps speech after the move; the shifts come from one pass of dynamic programming over a grid
//! of shifts, where a cue may take another shift than the cue before it only at a fixed cost. So one shift wins
//! unless the file truly jumps (an ad break cut out, a scene added).

/// Grid of the speech mask and of the shifts, in seconds.
const STEP: f64 = 0.05;
/// What a change of shift between two cues costs, in seconds of overlap: a jump must buy more than this.
const SPLIT_COST: f64 = 2.5;
/// Frame-rate changes a subtitle file can carry from another release: the scale on its times.
const SCALES: [f64; 7] = [
    1.0,
    25.0 / 23.976,
    23.976 / 25.0,
    25.0 / 24.0,
    24.0 / 25.0,
    24.0 / 23.976,
    23.976 / 24.0,
];

/// The fit of one file: its scale, the shift of each cue, and the share of cue time on speech before and after.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Fit {
    pub scale: f64,
    pub shifts: Vec<f64>,
    pub on_speech_before: f64,
    pub on_speech_after: f64,
    /// Share of the video that is speech: near 0 or near 1 means the sound gives little to fit on.
    pub speech_share: f64,
}

impl Fit {
    /// The distinct shifts in cue order (one value for a plain offset; more after a jump).
    pub fn jumps(&self) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        for &s in &self.shifts {
            if out.last().is_none_or(|l| (l - s).abs() > 1e-9) {
                out.push(s);
            }
        }
        out
    }

    /// A cue's new time.
    pub fn at(&self, cue: usize, t: f64) -> f64 {
        (t * self.scale + self.shifts[cue]).max(0.0)
    }
}

/// Speech spans: what is not silence in `[0, total]`.
pub fn speech(silences: &[(f64, f64)], total: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut at = 0.0;
    for &(s, e) in silences {
        if s > at {
            out.push((at, s.min(total)));
        }
        at = at.max(e);
    }
    if total > at {
        out.push((at, total));
    }
    out
}

/// Seconds of speech before each grid step, so the speech inside any span is two lookups.
struct Mask {
    sum: Vec<f64>,
}

impl Mask {
    fn new(speech: &[(f64, f64)], total: f64) -> Self {
        let n = (total / STEP).ceil() as usize + 1;
        let mut on = vec![0.0; n];
        for &(s, e) in speech {
            let (a, b) = (
                (s / STEP).floor() as usize,
                ((e / STEP).ceil() as usize).min(n),
            );
            for v in on.iter_mut().take(b).skip(a.min(b)) {
                *v = STEP;
            }
        }
        let mut sum = Vec::with_capacity(n + 1);
        sum.push(0.0);
        for v in on {
            sum.push(sum.last().copied().unwrap_or(0.0) + v);
        }
        Mask { sum }
    }

    /// Seconds of speech in `[a, b]`; outside the video there is none.
    fn within(&self, a: f64, b: f64) -> f64 {
        let last = self.sum.len() - 1;
        let i = |t: f64| ((t / STEP).round().max(0.0) as usize).min(last);
        let (a, b) = (i(a), i(b));
        if b > a {
            self.sum[b] - self.sum[a]
        } else {
            0.0
        }
    }
}

/// The best fit of `cues` (start, end) to `speech`, with shifts up to `reach` seconds either way.
pub fn fit(cues: &[(f64, f64)], speech: &[(f64, f64)], total: f64, reach: f64) -> Option<Fit> {
    let length: f64 = cues.iter().map(|(a, b)| (b - a).max(0.0)).sum();
    if cues.is_empty() || length <= 0.0 || total <= 0.0 {
        return None;
    }
    let mask = Mask::new(speech, total);
    let k = (reach / STEP).round() as i64;
    let shifts: Vec<f64> = (-k..=k).map(|i| i as f64 * STEP).collect();
    let before = cues.iter().map(|&(a, b)| mask.within(a, b)).sum::<f64>() / length;
    let mut best: Option<(f64, Fit)> = None;
    for scale in SCALES {
        let (score, picks) = path(cues, &mask, &shifts, scale);
        if best.as_ref().is_none_or(|(s, _)| score > *s + 1e-9) {
            let on: f64 = cues
                .iter()
                .zip(&picks)
                .map(|(&(a, b), &d)| mask.within(a * scale + d, b * scale + d))
                .sum();
            best = Some((
                score,
                Fit {
                    scale,
                    shifts: picks,
                    on_speech_before: before,
                    on_speech_after: on / length,
                    speech_share: 0.0,
                },
            ));
        }
    }
    let share = speech
        .iter()
        .map(|(a, b)| (b.min(total) - a.max(0.0)).max(0.0))
        .sum::<f64>()
        / total;
    let (_, mut f) = best?;
    f.speech_share = share;
    // A move must buy a clear gain over leaving the file as it is: 0.5 s of overlap, or 2 percent of the cue time.
    if (f.on_speech_after - before) * length < (0.5f64).max(0.02 * length) {
        f.scale = 1.0;
        f.shifts = vec![0.0; cues.len()];
        f.on_speech_after = before;
    }
    Some(f)
}

/// For one scale: the shift of each cue that gives the most overlap, less SPLIT_COST per change of shift. Returns
/// the total and the shifts. Each cue keeps its shift from the cue before for free, or takes the best shift of the
/// cue before at the cost; one table of choices is kept to walk back.
fn path(cues: &[(f64, f64)], mask: &Mask, shifts: &[f64], scale: f64) -> (f64, Vec<f64>) {
    let k = shifts.len();
    let gain = |c: usize, j: usize| {
        let (a, b) = cues[c];
        mask.within(a * scale + shifts[j], b * scale + shifts[j])
    };
    let mut row: Vec<f64> = (0..k).map(|j| gain(0, j)).collect();
    // `jumped[c][j]`: cue c took shift j by a jump from the best shift of cue c - 1, which `from[c]` holds.
    let mut jumped = vec![vec![false; k]; cues.len()];
    let mut from = vec![0usize; cues.len()];
    for c in 1..cues.len() {
        let (top, top_j) = best_of(&row, shifts);
        from[c] = top_j;
        let mut next = vec![0.0; k];
        for j in 0..k {
            let (stay, jump) = (row[j], top - SPLIT_COST);
            jumped[c][j] = jump > stay;
            next[j] = stay.max(jump) + gain(c, j);
        }
        row = next;
    }
    // The end: the best shift of the last cue, then back.
    let (score, mut j) = best_of(&row, shifts);
    let mut picks = vec![0.0; cues.len()];
    for c in (0..cues.len()).rev() {
        picks[c] = shifts[j];
        if c > 0 && jumped[c][j] {
            j = from[c];
        }
    }
    (score, picks)
}

/// The highest value; on a tie the smallest shift, so a flat score (speech everywhere, or nowhere) moves nothing.
fn best_of(row: &[f64], shifts: &[f64]) -> (f64, usize) {
    let mut out = (f64::MIN, 0);
    for (j, &v) in row.iter().enumerate() {
        if v > out.0 + 1e-9 || ((v - out.0).abs() <= 1e-9 && shifts[j].abs() < shifts[out.1].abs())
        {
            out = (v, j);
        }
    }
    out
}

/// The SRT text with each cue's times moved by `fit`, in cue order; everything else as it was.
pub fn retime(srt: &str, fit: &Fit) -> String {
    let mut cue = 0;
    let mut out = String::with_capacity(srt.len());
    for line in srt.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let times = body.split_once("-->").and_then(|(a, b)| {
            let (b, rest) = b.trim_start().split_once(' ').unwrap_or((b.trim(), ""));
            Some((crate::edit::srt_time(a)?, crate::edit::srt_time(b)?, rest))
        });
        match times {
            Some((a, b, rest)) if cue < fit.shifts.len() => {
                let mut l = format!("{} --> {}", clock(fit.at(cue, a)), clock(fit.at(cue, b)));
                if !rest.is_empty() {
                    l.push(' ');
                    l.push_str(rest);
                }
                l.push_str(&line[body.len()..]);
                out.push_str(&l);
                cue += 1;
            }
            _ => out.push_str(line),
        }
    }
    out
}

/// The cues of an SRT text as (start, end), in file order.
pub fn cues(srt: &str) -> Vec<(f64, f64)> {
    srt.lines()
        .filter_map(|l| {
            let (a, b) = l.split_once("-->")?;
            let b = b.split_whitespace().next()?;
            Some((crate::edit::srt_time(a)?, crate::edit::srt_time(b)?))
        })
        .collect()
}

fn clock(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02},{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Speech in bursts; the cues are the bursts moved by `by` and scaled by `scale`.
    type Spans = Vec<(f64, f64)>;

    fn case(by: f64, scale: f64) -> (Spans, Spans) {
        let speech: Vec<(f64, f64)> = (0..20)
            .map(|i| (5.0 + i as f64 * 7.3, 8.0 + i as f64 * 7.3 + (i % 3) as f64))
            .collect();
        let cues = speech
            .iter()
            .map(|&(a, b)| ((a - by) / scale, (b - by) / scale))
            .collect();
        (speech, cues)
    }

    #[test]
    fn a_late_file_gets_one_shift_back() {
        let (speech, cues) = case(-2.4, 1.0);
        let f = fit(&cues, &speech, 160.0, 10.0).unwrap();
        assert_eq!(f.scale, 1.0);
        assert_eq!(f.jumps().len(), 1, "{:?}", f.jumps());
        assert!((f.shifts[0] + 2.4).abs() < 0.06, "{:?}", f.shifts[0]);
        assert!(
            f.on_speech_before < 0.6 && f.on_speech_after > 0.97,
            "{f:?}"
        );
    }

    #[test]
    fn a_frame_rate_change_is_found() {
        let (speech, cues) = case(0.0, 25.0 / 23.976);
        let f = fit(&cues, &speech, 160.0, 10.0).unwrap();
        assert!((f.scale - 25.0 / 23.976).abs() < 1e-6, "{}", f.scale);
        assert!(f.on_speech_after > 0.97, "{f:?}");
    }

    #[test]
    fn a_cut_out_break_is_one_jump() {
        // The first ten cues are 1 s early, the rest 6 s late (a 7 s break the file still has).
        let (speech, mut cues) = case(0.0, 1.0);
        for (i, c) in cues.iter_mut().enumerate() {
            let by = if i < 10 { 1.0 } else { -6.0 };
            *c = (c.0 - by, c.1 - by);
        }
        let f = fit(&cues, &speech, 160.0, 10.0).unwrap();
        let j = f.jumps();
        assert_eq!(j.len(), 2, "{j:?}");
        assert!(
            (j[0] - 1.0).abs() < 0.06 && (j[1] + 6.0).abs() < 0.06,
            "{j:?}"
        );
    }

    #[test]
    fn a_fitted_file_moves_nothing() {
        let (speech, cues) = case(0.0, 1.0);
        let f = fit(&cues, &speech, 160.0, 10.0).unwrap();
        assert!(
            f.shifts.iter().all(|s| s.abs() < 1e-9) && f.scale == 1.0,
            "{f:?}"
        );
    }

    #[test]
    fn retime_moves_only_the_time_lines() {
        let srt = "1\n00:00:01,000 --> 00:00:02,500\nHello\n\n2\r\n00:00:03,000 --> 00:00:04,000 X1:0\r\nAgain\r\n";
        let f = Fit {
            scale: 1.0,
            shifts: vec![0.5, -1.0],
            on_speech_before: 0.0,
            on_speech_after: 0.0,
            speech_share: 0.0,
        };
        let out = retime(srt, &f);
        assert!(
            out.contains("00:00:01,500 --> 00:00:03,000\nHello"),
            "{out}"
        );
        assert!(
            out.contains("00:00:02,000 --> 00:00:03,000 X1:0\r\nAgain"),
            "{out}"
        );
        assert_eq!(cues(&out).len(), 2);
    }

    #[test]
    fn speech_everywhere_moves_nothing() {
        // A music bed: the whole video counts as speech, every shift ties, so the file stays as it is.
        let cues = vec![(4.0, 6.0), (9.0, 12.0), (20.0, 23.0)];
        let f = fit(&cues, &[(0.0, 60.0)], 60.0, 10.0).unwrap();
        assert!(
            f.shifts.iter().all(|s| *s == 0.0) && f.scale == 1.0,
            "{f:?}"
        );
        assert!(f.speech_share > 0.99);
    }

    #[test]
    fn no_speech_moves_nothing() {
        let cues = vec![(4.0, 6.0), (9.0, 12.0)];
        let f = fit(&cues, &[], 60.0, 10.0).unwrap();
        assert!(
            f.shifts.iter().all(|s| *s == 0.0) && f.scale == 1.0 && f.speech_share == 0.0,
            "{f:?}"
        );
    }

    #[test]
    fn speech_is_what_silence_leaves() {
        assert_eq!(
            speech(&[(1.0, 2.0), (5.0, 9.0)], 10.0),
            vec![(0.0, 1.0), (2.0, 5.0), (9.0, 10.0)]
        );
        assert_eq!(speech(&[(0.0, 10.0)], 10.0), vec![]);
    }
}
