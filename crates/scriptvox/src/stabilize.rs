//! `edit --stabilize`: a shaky clip made steady (licence backlog row 21, G103). The correction is FFmpeg's vidstab, two
//! passes, used as it is (a separate component). What is ours, in Rust after reading how Concat measures camera
//! movement (AGPL-3.0, not its code): the shake before and after, from the frame-to-frame shift of small grey frames,
//! so the answer says how much steadier the result is. Spec: docs/specs/edit-stabilize.md.

use crate::engine_ffmpeg::Ffmpeg;
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;

/// The frames the shake is measured on: small and grey, so a long video costs little.
const W: usize = 160;
const H: usize = 90;
/// The farthest shift looked for between two frames, in pixels of the small frame (10 percent of its width).
const REACH: i32 = 16;
/// Frames in the moving average that is taken as the intended camera path.
const PATH: usize = 15;

/// The shift of `b` against `a` (where a still point of `a` went in `b`), by the least mean difference over the part
/// both frames share. A frame with too little texture gives no clear minimum and counts as no movement.
pub fn shift(a: &[u8], b: &[u8]) -> (i32, i32) {
    let mut best: (f64, i32, i32) = (f64::MAX, 0, 0);
    let mut worst = 0.0f64;
    for dy in -REACH / 2..=REACH / 2 {
        for dx in -REACH..=REACH {
            let (mut sum, mut n) = (0u64, 0u64);
            // Every second pixel each way: a quarter of the work, still well under a pixel of error at this size.
            for y in (0..H as i32).step_by(2) {
                let y2 = y + dy;
                if !(0..H as i32).contains(&y2) {
                    continue;
                }
                for x in (0..W as i32).step_by(2) {
                    let x2 = x + dx;
                    if !(0..W as i32).contains(&x2) {
                        continue;
                    }
                    sum += a[y as usize * W + x as usize].abs_diff(b[y2 as usize * W + x2 as usize])
                        as u64;
                    n += 1;
                }
            }
            let m = sum as f64 / n.max(1) as f64;
            worst = worst.max(m);
            if m < best.0 - 1e-9
                || ((m - best.0).abs() <= 1e-9 && dx.abs() + dy.abs() < best.1.abs() + best.2.abs())
            {
                best = (m, dx, dy);
            }
        }
    }
    // A flat frame: every shift scores about the same.
    if worst - best.0 < 1.0 {
        return (0, 0);
    }
    (best.1, best.2)
}

/// The shake: the camera path (each frame's shift added up) less its moving average, as the root mean square, in
/// percent of the frame's width. 0 for a still camera or a smooth pan.
pub fn shake(shifts: &[(i32, i32)]) -> f64 {
    if shifts.len() < PATH {
        return 0.0;
    }
    let mut path = Vec::with_capacity(shifts.len());
    let (mut x, mut y) = (0.0, 0.0);
    for &(dx, dy) in shifts {
        x += dx as f64;
        y += dy as f64;
        path.push((x, y));
    }
    let half = PATH / 2;
    let mut sum = 0.0;
    for i in 0..path.len() {
        // Centred, and narrower near the ends, so a straight pan averages to itself.
        let k = half.min(i).min(path.len() - 1 - i);
        let (a, b) = (i - k, i + k + 1);
        let n = (b - a) as f64;
        let (mx, my) = path[a..b]
            .iter()
            .fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
        sum += (path[i].0 - mx).powi(2) + (path[i].1 - my).powi(2);
    }
    (sum / path.len() as f64).sqrt() / W as f64 * 100.0
}

/// The shake of a video, read as small grey frames one after another (one frame kept in memory).
pub fn measure(ff: &Ffmpeg, video: &Path) -> Result<f64, String> {
    let mut child = ff
        .command()
        .args(["-v", "error"])
        .args(crate::media_gate::input(video)?)
        .args([
            "-map",
            "0:v:0",
            "-vf",
            &format!("scale={W}:{H}:flags=area,format=gray"),
            "-f",
            "rawvideo",
            "-",
        ])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start FFmpeg: {e}"))?;
    let mut out = child.stdout.take().ok_or("no frames")?;
    let (mut prev, mut cur) = (vec![0u8; W * H], vec![0u8; W * H]);
    let mut shifts = Vec::new();
    let mut first = true;
    while out.read_exact(&mut cur).is_ok() {
        if !first {
            shifts.push(shift(&prev, &cur));
        }
        first = false;
        std::mem::swap(&mut prev, &mut cur);
    }
    let _ = child.wait();
    Ok(shake(&shifts))
}

/// The two vidstab passes into `out`, the sound copied, and the shake before and after.
pub fn run(
    ff: &Ffmpeg,
    input: &Path,
    out: &Path,
    work: &Path,
    pad_to: Option<f64>,
) -> Result<Value, String> {
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let work = std::path::absolute(work).map_err(|e| e.to_string())?;
    let input = std::path::absolute(input).map_err(|e| e.to_string())?;
    let out = std::path::absolute(out).map_err(|e| e.to_string())?;
    let before = measure(ff, &input)?;
    // FFmpeg runs in the work folder, so the motion file is a plain relative name inside the filter text.
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut detect = s(&["-i"]);
    detect.push(input.display().to_string());
    detect.extend(s(&[
        "-map",
        "0:v:0",
        "-vf",
        "vidstabdetect=shakiness=6:accuracy=15:result=motion.trf",
        "-f",
        "null",
        "-",
    ]));
    ff.run(&work, &detect, None)?;
    let mut fix = s(&["-i"]);
    fix.push(input.display().to_string());
    // smoothing 15 frames each way; optzoom 1: the least zoom that shows no empty edge; a light sharpen for the
    // softening that the move and zoom bring.
    fix.extend(s(&[
        "-map", "0:v:0", "-map", "0:a?", "-vf",
        "vidstabtransform=input=motion.trf:smoothing=15:optzoom=1:interpol=bicubic,unsharp=5:5:0.6:3:3:0.3,format=yuv420p",
        "-c:v", "libx264", "-preset", "medium", "-crf", "18", "-movflags", "+faststart",
    ]));
    if let Some(end) = pad_to {
        fix.extend(s(&["-af", &format!("apad=whole_dur={end}"), "-c:a", "aac"]));
    } else {
        fix.extend(s(&["-c:a", "copy"]));
    }
    fix.push(out.display().to_string());
    ff.run(&work, &fix, None)?;
    let after = measure(ff, &out)?;
    let r = |v: f64| (v * 100.0).round() / 100.0;
    Ok(
        json!({"shake_before_pct": r(before), "shake_after_pct": r(after),
        "note": "shake: how far the picture jumps around its smoothed path, in percent of the width; the edges are zoomed in just enough to hide the moved borders"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of pseudo-random texture, moved by (dx, dy).
    fn frame(dx: i32, dy: i32) -> Vec<u8> {
        let mut f = vec![0u8; W * H];
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                let (sx, sy) = ((x - dx) as u32, (y - dy) as u32);
                f[y as usize * W + x as usize] =
                    (sx.wrapping_mul(2654435761) ^ sy.wrapping_mul(40503)).wrapping_shr(7) as u8;
            }
        }
        f
    }

    #[test]
    fn shift_finds_the_move() {
        assert_eq!(shift(&frame(0, 0), &frame(3, -2)), (3, -2));
        assert_eq!(shift(&frame(0, 0), &frame(-7, 4)), (-7, 4));
    }

    #[test]
    fn a_flat_frame_counts_as_still() {
        let flat = vec![128u8; W * H];
        assert_eq!(shift(&flat, &flat), (0, 0));
    }

    #[test]
    fn a_pan_is_not_shake_and_a_jitter_is() {
        let pan = vec![(2, 0); 60];
        assert!(shake(&pan) < 0.01, "{}", shake(&pan));
        let jitter: Vec<(i32, i32)> = (0..60)
            .map(|i| if i % 2 == 0 { (4, -3) } else { (-4, 3) })
            .collect();
        assert!(shake(&jitter) > 1.0, "{}", shake(&jitter));
    }
}
