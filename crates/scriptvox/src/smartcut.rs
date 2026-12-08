//! `edit --keep "0:10-0:25@copy"`: cut without re-encoding the whole picture. Each kept part is encoded only from its
//! start to the first keyframe and from the last keyframe to its end; the rest is the source's own packets. The sound
//! is cut and encoded once. Our own design in Rust after reading how LosslessCut does its smart cut (GPL-2.0, licence
//! backlog row 9); see docs/specs/smart-cut.md.
//!
//! What is ours: frame counts from the packet times (variable frame rate), the source's time base, encoder settings
//! matched to the source, and a check of the joined file (clean decode, exact frame count, the frames at each seam equal
//! to the source's). Any doubt falls back to the normal encode, and the answer says why.

use crate::engine_ffmpeg::Ffmpeg;
use serde_json::{json, Value};
use std::path::Path;

/// One piece of the output picture: frames `[first, last)` of the source, by index in time order.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub first: usize,
    pub last: usize,
    pub copy: bool,
}

/// The pieces for kept ranges, given every frame time of the source (sorted) and which frames are keyframes. A part
/// copies from its first keyframe at or after its start to its last keyframe at or before its end; the frames
/// outside that are encoded. A part with no keyframe inside is encoded whole.
pub fn plan(times: &[f64], key: &[bool], ranges: &[(f64, f64)]) -> Vec<Piece> {
    let mut out = Vec::new();
    for &(a, b) in ranges {
        let first = times.partition_point(|&t| t < a - 1e-6);
        let last = times.partition_point(|&t| t < b - 1e-6);
        if last <= first {
            continue;
        }
        let k1 = (first..last).find(|&i| key[i]);
        let k2 = (first..last).rev().find(|&i| key[i]);
        match (k1, k2) {
            (Some(k1), Some(k2)) if k2 > k1 => {
                if k1 > first {
                    out.push(Piece {
                        first,
                        last: k1,
                        copy: false,
                    });
                }
                out.push(Piece {
                    first: k1,
                    last: k2,
                    copy: true,
                });
                out.push(Piece {
                    first: k2,
                    last,
                    copy: false,
                });
            }
            _ => out.push(Piece {
                first,
                last,
                copy: false,
            }),
        }
    }
    out
}

/// The source's picture stream as the encoded parts must match it.
struct Source {
    times: Vec<f64>,
    key: Vec<bool>,
    encoder: &'static str,
    profile: Option<String>,
    level: Option<String>,
    pix_fmt: String,
    timescale: String,
    colour: Vec<String>,
}

fn probe(ff: &Ffmpeg, input: &Path) -> Result<Source, String> {
    let run = |args: &[&str]| -> Result<String, String> {
        let o = std::process::Command::new(&ff.ffprobe)
            .args(["-v", "error", "-select_streams", "v:0"])
            .args(args)
            .args(crate::media_gate::input(input)?)
            .output()
            .map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let s: Value = serde_json::from_str(&run(&[
        "-show_entries",
        "stream=codec_name,profile,level,pix_fmt,time_base,color_primaries,color_transfer,color_space,color_range",
        "-of",
        "json",
    ])?)
    .map_err(|e| e.to_string())?;
    let s = &s["streams"][0];
    let text = |k: &str| {
        s[k].as_str()
            .filter(|v| !v.is_empty() && *v != "unknown")
            .map(str::to_string)
    };
    let (encoder, profile) = match text("codec_name").as_deref() {
        Some("h264") => {
            let p = text("profile").map(|p| p.to_lowercase());
            let p = match p.as_deref() {
                Some("high") | Some("main") => p,
                Some("constrained baseline") | Some("baseline") => Some("baseline".into()),
                other => {
                    return Err(format!(
                        "H.264 profile {other:?} is not one the encoder can match"
                    ))
                }
            };
            ("libx264", p)
        }
        Some("hevc") => (
            "libx265",
            text("profile")
                .filter(|p| p == "Main" || p == "Main 10")
                .map(|p| p.to_lowercase().replace(' ', "")),
        ),
        other => {
            return Err(format!(
                "the picture is {}, and a copy cut matches only H.264 and HEVC",
                other.unwrap_or("unknown")
            ))
        }
    };
    let level = s["level"].as_i64().filter(|l| *l > 0).map(|l| {
        if encoder == "libx265" {
            format!("{:.1}", l as f64 / 30.0)
        } else {
            format!("{:.1}", l as f64 / 10.0)
        }
    });
    let timescale = text("time_base")
        .and_then(|t| t.split_once('/').map(|(_, d)| d.to_string()))
        .ok_or("the picture has no time base")?;
    let mut colour = Vec::new();
    for (k, flag) in [
        ("color_primaries", "-color_primaries"),
        ("color_transfer", "-color_trc"),
        ("color_space", "-colorspace"),
        ("color_range", "-color_range"),
    ] {
        if let Some(v) = text(k) {
            colour.extend([flag.to_string(), v]);
        }
    }
    let mut frames: Vec<(f64, bool)> =
        run(&["-show_entries", "packet=pts_time,flags", "-of", "csv=p=0"])?
            .lines()
            .filter_map(|l| {
                let mut f = l.split(',');
                let t = f.next()?.trim().parse::<f64>().ok()?;
                Some((t, f.next().is_some_and(|x| x.contains('K'))))
            })
            .collect();
    frames.sort_by(|a, b| a.0.total_cmp(&b.0));
    if frames.is_empty() {
        return Err("no picture packets with times".into());
    }
    Ok(Source {
        times: frames.iter().map(|f| f.0).collect(),
        key: frames.iter().map(|f| f.1).collect(),
        encoder,
        profile,
        level,
        pix_fmt: text("pix_fmt").ok_or("the picture has no pixel format")?,
        timescale,
        colour,
    })
}

/// The cut, checked. `Ok(info)` when the file at `out` passed; `Err(reason)` when the caller must encode normally.
pub fn run(
    ff: &Ffmpeg,
    input: &Path,
    ranges: &[(f64, f64)],
    out: &Path,
    work: &Path,
) -> Result<Value, String> {
    let src = probe(ff, input)?;
    if ff.probe_encoder(src.encoder).is_err() {
        return Err(format!(
            "this FFmpeg has no {} to match the source",
            src.encoder
        ));
    }
    let pieces = plan(&src.times, &src.key, ranges);
    if !pieces.iter().any(|p| p.copy) {
        return Err("no kept part holds two keyframes, so nothing can be copied".into());
    }
    let _ = std::fs::create_dir_all(work);
    let t = |i: usize| src.times[i];
    let mut list = String::new();
    let (mut copied, mut encoded) = (0.0, 0.0);
    for (n, p) in pieces.iter().enumerate() {
        let part =
            std::path::absolute(work.join(format!("piece-{n}.mp4"))).map_err(|e| e.to_string())?;
        let frames = (p.last - p.first).to_string();
        // Encode: an accurate seek keeps frames at or after the time, so a hair before the first. Copy: exactly the
        // keyframe's own time (a later time shifts the packets below zero and the file's edit list drops a frame).
        let at = if p.copy {
            t(p.first)
        } else {
            t(p.first) - 0.0005
        };
        let mut args: Vec<String> = vec![
            "-ss".into(),
            format!("{:.6}", at.max(0.0)),
            "-i".into(),
            input.display().to_string(),
        ];
        args.extend(["-map", "0:v:0", "-an", "-sn", "-dn", "-frames:v", &frames].map(String::from));
        if p.copy {
            args.extend(["-c:v", "copy"].map(String::from));
        } else {
            // crf 16 on the seam frames measured 0.06 mean grey-level difference from the source (8 Dec 2026).
            args.extend(
                [
                    "-c:v",
                    src.encoder,
                    "-preset",
                    "medium",
                    "-crf",
                    "16",
                    "-pix_fmt",
                    &src.pix_fmt,
                ]
                .map(String::from),
            );
            if let Some(pr) = &src.profile {
                args.extend(["-profile:v".into(), pr.clone()]);
            }
            if let Some(l) = &src.level {
                args.extend(["-level:v".into(), l.clone()]);
            }
            args.extend(src.colour.iter().cloned());
        }
        args.extend([
            "-video_track_timescale".into(),
            src.timescale.clone(),
            part.display().to_string(),
        ]);
        ff.run(Path::new("."), &args, None)?;
        let end = if p.last < src.times.len() {
            t(p.last)
        } else {
            t(p.last - 1)
        };
        *(if p.copy { &mut copied } else { &mut encoded }) += end - t(p.first);
        // A concat list line: the quote escaped as the format wants; a line break in a path would start a new line.
        let path = part.to_string_lossy();
        if path.contains(['\n', '\r']) {
            return Err("the work folder's path holds a line break".into());
        }
        list.push_str(&format!("file '{}'\n", path.replace('\'', "'\\''")));
    }
    let list_file = work.join("pieces.txt");
    std::fs::write(&list_file, list).map_err(|e| e.to_string())?;
    let picture = std::path::absolute(work.join("picture.mp4")).map_err(|e| e.to_string())?;
    ff.run(
        Path::new("."),
        &[
            "-protocol_whitelist",
            "file",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
        ]
        .iter()
        .map(|s| s.to_string())
        .chain([
            list_file.display().to_string(),
            "-c".into(),
            "copy".into(),
            picture.display().to_string(),
        ])
        .collect::<Vec<_>>(),
        None,
    )?;
    // The sound, cut once on the picture's own frame times and encoded as one piece onto the joined picture.
    let total = ff.duration(input).unwrap_or(f64::INFINITY);
    let spans: Vec<(f64, f64)> = ranges
        .iter()
        .filter_map(|&(a, b)| {
            let first = src.times.partition_point(|&x| x < a - 1e-6);
            let last = src.times.partition_point(|&x| x < b - 1e-6);
            (last > first).then(|| (t(first), src.times.get(last).copied().unwrap_or(total)))
        })
        .collect();
    let mut args: Vec<String> = vec!["-i".into(), picture.display().to_string()];
    if ff.has_stream(input, "audio") {
        let cut: Vec<String> = spans
            .iter()
            .enumerate()
            .map(|(i, (a, b))| {
                let end = if b.is_finite() {
                    format!(":end={b:.6}")
                } else {
                    String::new()
                };
                format!("[1:a:0]atrim=start={a:.6}{end},asetpts=PTS-STARTPTS[a{i}]")
            })
            .collect();
        let joined: String = (0..spans.len()).map(|i| format!("[a{i}]")).collect();
        args.extend([
            "-i".into(),
            input.display().to_string(),
            "-filter_complex".into(),
            format!(
                "{};{joined}concat=n={}:v=0:a=1[a]",
                cut.join(";"),
                spans.len()
            ),
            "-map".into(),
            "0:v".into(),
            "-map".into(),
            "[a]".into(),
            "-c:v".into(),
            "copy".into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "192k".into(),
        ]);
    } else {
        args.extend(["-map", "0:v", "-c:v", "copy"].map(String::from));
    }
    args.extend([
        "-movflags".into(),
        "+faststart".into(),
        out.display().to_string(),
    ]);
    ff.run(Path::new("."), &args, None)?;
    let want: usize = pieces.iter().map(|p| p.last - p.first).sum();
    check(ff, input, out, &src.times, &pieces, want)?;
    let r = |v: f64| (v * 100.0).round() / 100.0;
    Ok(
        json!({"used": true, "copied_s": r(copied), "encoded_s": r(encoded), "pieces": pieces.len(), "frames": want,
        "checked": "clean decode, frame count, every seam frame against the source",
        "limit": "the file header describes the first encoded piece; a hardware player that trusts only the header may fail on the copied part"}),
    )
}

/// The joined file decodes with no error, holds exactly the planned frames, and the two frames on each side of every
/// seam equal the source's.
fn check(
    ff: &Ffmpeg,
    input: &Path,
    out: &Path,
    times: &[f64],
    pieces: &[Piece],
    want: usize,
) -> Result<(), String> {
    let o = ff
        .command()
        .args(["-v", "error"])
        .args(crate::media_gate::input(out)?)
        .args(["-map", "0:v:0", "-f", "framemd5", "-"])
        .output()
        .map_err(|e| e.to_string())?;
    let errors = String::from_utf8_lossy(&o.stderr);
    if !o.status.success() || !errors.trim().is_empty() {
        return Err(format!(
            "the joined file does not decode cleanly: {}",
            errors.lines().next().unwrap_or("ffmpeg failed")
        ));
    }
    let got = String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter(|l| !l.starts_with('#'))
        .count();
    if got != want {
        return Err(format!(
            "the joined file holds {got} frames, and {want} were planned"
        ));
    }
    let grab = |file: &Path, seek: &[String], select: String| -> Vec<u8> {
        ff.command()
            .args(["-v", "error"])
            .args(seek)
            .args(crate::media_gate::input(file).unwrap_or_default())
            .args([
                "-vf",
                &format!("select={select},scale=160:90"),
                "-frames:v",
                "1",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "gray",
                "-",
            ])
            .output()
            .map(|o| o.stdout)
            .unwrap_or_default()
    };
    let mut at = 0;
    for w in pieces.windows(2) {
        at += w[0].last - w[0].first;
        for (o_n, s_n) in [(at - 1, w[0].last - 1), (at, w[1].first)] {
            let (x, y) = (
                grab(out, &[], format!("eq(n\\,{o_n})")),
                grab(
                    input,
                    &[
                        "-ss".into(),
                        format!("{:.6}", (times[s_n] - 0.0005).max(0.0)),
                    ],
                    "eq(n\\,0)".into(),
                ),
            );
            let d = x
                .iter()
                .zip(&y)
                .map(|(a, b)| a.abs_diff(*b) as f64)
                .sum::<f64>()
                / x.len().max(1) as f64;
            if x.is_empty() || x.len() != y.len() || d > 1.0 {
                return Err(format!(
                    "the frame at {:.3} s differs from the source after the join (mean {d:.2})",
                    times[s_n]
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 30 fps, a keyframe every 2 s.
    fn grid(seconds: usize) -> (Vec<f64>, Vec<bool>) {
        let times: Vec<f64> = (0..seconds * 30).map(|i| i as f64 / 30.0).collect();
        let key = (0..times.len()).map(|i| i % 60 == 0).collect();
        (times, key)
    }

    #[test]
    fn a_part_between_keys_is_head_copy_tail() {
        let (t, k) = grid(40);
        let p = plan(&t, &k, &[(10.3, 25.0)]);
        assert_eq!(
            p,
            vec![
                Piece {
                    first: 309,
                    last: 360,
                    copy: false
                },
                Piece {
                    first: 360,
                    last: 720,
                    copy: true
                },
                Piece {
                    first: 720,
                    last: 750,
                    copy: false
                },
            ]
        );
        assert_eq!(p.iter().map(|x| x.last - x.first).sum::<usize>(), 441);
    }

    #[test]
    fn a_start_on_a_key_has_no_head() {
        let (t, k) = grid(40);
        let p = plan(&t, &k, &[(12.0, 25.0)]);
        assert!(p[0].copy && p[0].first == 360, "{p:?}");
    }

    #[test]
    fn a_part_inside_one_gop_is_encoded_whole() {
        let (t, k) = grid(40);
        assert_eq!(
            plan(&t, &k, &[(12.5, 13.5)]),
            vec![Piece {
                first: 375,
                last: 405,
                copy: false
            }]
        );
    }

    #[test]
    fn uneven_frame_times_count_by_time() {
        // A phone's variable rate: the gaps differ, the plan follows the times and never a fixed rate.
        let times = vec![0.0, 0.03, 0.07, 0.1, 0.2, 0.21, 0.25, 0.4, 0.45, 0.5];
        let key = vec![
            true, false, false, false, true, false, false, true, false, false,
        ];
        let p = plan(&times, &key, &[(0.05, 0.48)]);
        assert_eq!(
            p,
            vec![
                Piece {
                    first: 2,
                    last: 4,
                    copy: false
                },
                Piece {
                    first: 4,
                    last: 7,
                    copy: true
                },
                Piece {
                    first: 7,
                    last: 9,
                    copy: false
                },
            ]
        );
    }
}
