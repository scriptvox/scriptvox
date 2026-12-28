//! Read-only inventory for an edit. See docs/specs/analyze-folder.md.
use super::{fail, Args, Envelope, Exit, Ffmpeg};
use crate::shots::{diff, shift, H, STEP, W};
use crate::{find_index, media, media_gate, provision};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const MAX_CLIPS: usize = 200;
const MAX_SECONDS: f64 = 7200.0;

pub(super) fn run(a: Args) -> Envelope {
    for (set, flag) in [
        (a.like.is_some(), "--like"),
        (a.song.is_some(), "--song"),
        (a.beats, "--beats"),
        (a.transcript, "--transcript"),
        (a.shots, "--shots"),
        (a.plan, "--plan"),
        (a.per_shot, "--per-shot"),
        (a.style, "--style"),
        (a.concepts.is_some(), "--concepts"),
        (a.terms.is_some(), "--terms"),
    ] {
        if set {
            return fail(
                Exit::Usage,
                format!("{flag} needs one file."),
                "Give a video file or drop this option.",
            );
        }
    }
    if !(0.0..=1.0).contains(&a.threshold) {
        return fail(
            Exit::Usage,
            "Invalid --threshold.",
            "Use --threshold from 0 to 1.",
        );
    }
    let roots = find_index::read_roots();
    let Ok(dir) = a.input.canonicalize() else {
        return fail(
            Exit::Usage,
            "Cannot resolve the folder.",
            "Give a readable folder.",
        );
    };
    if !find_index::allowed(&dir, &roots) {
        return fail(
            Exit::Usage,
            "Folder outside MCP roots.",
            "Give a folder within the read roots.",
        );
    }
    let limit = || {
        fail(
            Exit::Usage,
            format!(
                "A folder can have at most {MAX_CLIPS} clips and {MAX_SECONDS} seconds in total."
            ),
            "Split the clips into smaller folders.",
        )
    };
    let mut paths = Vec::new();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) => return fail(Exit::Usage, e.to_string(), "Give a readable folder."),
    };
    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => return fail(Exit::Usage, e.to_string(), "Check folder permissions."),
        };
        let p = entry.path();
        if media::kind_of(&p) == Some(media::Kind::Video)
            && !entry.file_type().is_ok_and(|t| t.is_dir())
        {
            paths.push(p);
            if paths.len() > MAX_CLIPS {
                return limit();
            }
        }
    }
    if paths.is_empty() {
        return fail(
            Exit::Usage,
            "No video clips in the folder.",
            "Give a folder with video clips.",
        );
    }
    let ff = match Ffmpeg::locate(a.use_system, false) {
        Ok(f) => f,
        Err(e) => return crate::engine_ffmpeg::locate_failure("analyze", e),
    };
    let mut env = Envelope::ok("analyze");
    let mut clips = Vec::new();
    let mut total = 0.0;
    // Probe the entire set before decoding or calling the local speech plugin.
    let mut pending = Vec::new();
    // Repeat the check before each pass. A file can change while earlier clips decode.
    let readable = |path: &Path| {
        path.to_str().is_some()
            && !path.is_symlink()
            && path.canonicalize().is_ok_and(|p| p == path)
            && find_index::allowed(path, &roots)
    };
    let count = paths.len();
    for (i, path) in paths.into_iter().enumerate() {
        if i.is_multiple_of(10) {
            eprintln!("scriptvox: probe clip {}/{count}", i + 1);
        }
        let probe = if readable(&path) {
            probe(&ff, &path)
        } else {
            Err("Refused a link or an inaccessible path.".into())
        };
        if let Ok((duration, _)) = &probe {
            total += duration;
            if total > MAX_SECONDS {
                return limit();
            }
        }
        pending.push((path, probe));
    }
    for (i, (path, probe)) in pending.into_iter().enumerate() {
        eprintln!("scriptvox: analyze clip {}/{count}", i + 1);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let result = probe.and_then(|(duration, mut row)| {
            if !readable(&path) {
                return Err("Path changed.".into());
            }
            let (shots, bad) = picture(
                &ff,
                &path,
                duration,
                a.threshold,
                row["fps"].as_f64().unwrap_or_default(),
            )?;
            row["shots"] = shots;
            row["unusable"] = bad;
            row["speech"] = json!(if row["has_audio"] == false {
                "no"
            } else if provision::whisper_ready() && readable(&path) {
                eprintln!("scriptvox: check speech on clip {}/{count}", i + 1);
                speech(&ff, &path, duration, a.lang.as_deref()).unwrap_or("not_checked")
            } else {
                "not_checked"
            });
            Ok(row)
        });
        let mut row = result.unwrap_or_else(|message| {
            env.findings.push(json!({
                "gate":"clip", "status":"warn", "path":name, "detail":message,
                "fix":"Check the clip or skip it."
            }));
            json!({"finding":message})
        });
        row["path"] = json!(name);
        clips.push(row);
    }
    fn time(r: &Value) -> &str {
        r["shot_at"].as_str().unwrap_or("~")
    }
    clips.sort_by(|a, b| {
        time(a)
            .cmp(time(b))
            .then_with(|| a["path"].as_str().cmp(&b["path"].as_str()))
    });
    env.with("clips", Value::Array(clips))
}

fn probe(ff: &Ffmpeg, path: &Path) -> Result<(f64, Value), String> {
    let gate = media_gate::check(path)?;
    if gate.kind != media_gate::Kind::Clip {
        return Err("Expected a video container.".into());
    }
    let entries = concat!(
        "format=duration:format_tags=creation_time:",
        "stream=codec_type,width,height,avg_frame_rate,r_frame_rate:",
        "stream_tags=rotate,creation_time:stream_side_data=rotation"
    );
    let out = Command::new(&ff.ffprobe)
        .args(["-v", "error", "-of", "json", "-show_entries", entries])
        .args(gate.args())
        .arg("-i")
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Cannot read the video container.".into());
    }
    let doc: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let streams = doc["streams"].as_array().ok_or("No streams.")?;
    let v = streams
        .iter()
        .find(|s| s["codec_type"] == "video")
        .ok_or("No video stream.")?;
    let duration = doc["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.0)
        .ok_or("Unknown clip length.")?;
    let fps = ["avg_frame_rate", "r_frame_rate"].iter().find_map(|k| {
        let (n, d) = v[*k].as_str()?.split_once('/')?;
        let rate = n.parse::<f64>().ok()? / d.parse::<f64>().ok()?;
        (rate.is_finite() && rate > 0.0).then_some(rate)
    });
    let rotation = v["side_data_list"]
        .as_array()
        .and_then(|list| list.iter().find_map(|s| s["rotation"].as_i64()))
        .or_else(|| v["tags"]["rotate"].as_str()?.parse().ok())
        .unwrap_or(0);
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    // SQLite normalizes offsets and fractional seconds to the same UTC format as utc_ms.
    let created = [&doc["format"], v].iter().find_map(|s| {
        let stamp = s["tags"]["creation_time"].as_str()?;
        if !stamp.contains('T') {
            return None;
        }
        rusqlite::Connection::open_in_memory()
            .ok()?
            .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ',?1)", [stamp], |r| {
                r.get::<_, String>(0)
            })
            .ok()
    });
    let (at, source) = match created {
        Some(t) => (t, "creation_time"),
        None => (
            crate::run::utc_ms(meta.modified().map_err(|e| e.to_string())?),
            "file_modified",
        ),
    };
    Ok((
        duration,
        json!({"duration_s":duration,"width":v["width"],"height":v["height"],"bytes":meta.len(),
        "rotation":rotation,"fps":fps,"shot_at":at,"time_source":source,"has_audio":streams.iter().any(|s|s["codec_type"]=="audio")}),
    ))
}

fn picture(
    ff: &Ffmpeg,
    path: &Path,
    duration: f64,
    threshold: f64,
    fps: f64,
) -> Result<(Value, Value), String> {
    use std::io::Read;
    use std::process::Stdio;
    // Sample before scaling. Run both the scene test and quality checks on the small frames.
    let filter = super::scene_filter(&format!("scale={W}:{H},format=gray,"));
    let mut command = ff.command();
    if fps >= 24.0 {
        // Reference frames suffice for the four samples per second on ordinary phone video.
        command.args(["-skip_frame", "noref"]);
    }
    let mut child = command
        .args([
            "-hide_banner",
            "-nostdin",
            "-nostats",
            "-t",
            &duration.to_string(),
        ])
        .args(media_gate::input(path)?)
        .args([
            "-map",
            "0:v:0",
            "-vf",
            &filter,
            "-frames:v",
            &((duration / STEP).ceil() as usize).to_string(),
            "-f",
            "rawvideo",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Drain the log and raw frames concurrently. Report elapsed media time even for one long clip.
    let mut stdout = child.stdout.take().expect("piped frames");
    let (tx, rx) = std::sync::mpsc::channel();
    let mut stderr = child.stderr.take().expect("piped log");
    let log = std::thread::spawn(move || {
        let mut data = Vec::new();
        stderr.read_to_end(&mut data).map(|_| data)
    });
    let reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        let mut last = std::time::Instant::now();
        let mut buf = [0; W * H * 8];
        loop {
            let n = stdout.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                return Ok::<_, String>(data);
            }
            let frames = data.len() / (W * H);
            data.extend_from_slice(&buf[..n]);
            if data.len() / (W * H) > frames {
                let _ = tx.send(());
            }
            if last.elapsed().as_secs() >= 5 {
                let at = (data.len() / (W * H)) as f64 * STEP;
                eprintln!("scriptvox: analyzed {at:.0}/{duration:.0} seconds");
                last = std::time::Instant::now();
            }
        }
    });
    let status = crate::engine_ffmpeg::wait_watched(
        &mut child,
        rx,
        crate::engine_ffmpeg::watchdog(duration),
    )
    .map_err(|e| e.watchdog_message().unwrap_or_else(|| format!("{e:?}")))?;
    let stderr = log
        .join()
        .map_err(|_| "Cannot read video log.")?
        .map_err(|e| e.to_string())?;
    let data = reader.join().map_err(|_| "Cannot read video frames.")??;
    let frames = data.as_chunks::<{ W * H }>().0;
    if !status.success() || frames.is_empty() {
        return Err("Cannot decode video frames.".into());
    }
    let scores = super::parse_scores(&String::from_utf8_lossy(&stderr));
    let cuts = super::pick_cuts(&scores, threshold);
    let mut shots = Vec::new();
    let mut bad = Vec::new();
    for (from, to) in super::shot_stats(&cuts, duration).0 {
        shots.push(json!({"from":from,"to":to}));
        let first = ((from / STEP) as usize).min(frames.len());
        let end = ((to / STEP).ceil() as usize).clamp(first, frames.len());
        measure(&frames[first..end], from, to, &mut bad);
    }
    Ok((Value::Array(shots), Value::Array(bad)))
}

// Keep runs separate at cuts. Each column holds a reading only when it crosses the threshold.
fn measure(frames: &[[u8; W * H]], from: f64, to: f64, bad: &mut Vec<Value>) {
    let mut values = vec![[None; 4]; frames.len()];
    let mut last: Option<(i32, i32)> = None;
    for (i, frame) in frames.iter().enumerate() {
        let mean = frame.iter().map(|&p| p as u32).sum::<u32>() as f64 / (W * H) as f64;
        let mut edges = 0.0;
        for y in 1..H - 1 {
            for x in 1..W - 1 {
                let j = y * W + x;
                let p = |k: usize| frame[k] as f64;
                edges += (4.0 * p(j) - p(j - 1) - p(j + 1) - p(j - W) - p(j + W)).powi(2);
            }
        }
        let detail = edges / ((W - 2) * (H - 2)) as f64;
        values[i][0] = (mean < 25.0).then_some(mean);
        values[i][1] = (mean >= 25.0 && detail < 80.0).then_some(detail);
        if i == 0 {
            continue;
        }
        let prev = &frames[i - 1];
        let delta = diff(prev, frame, 0, 0) * 255.0;
        // A small moving object on a fixed background is weak evidence for camera shake.
        let changed = prev
            .iter()
            .zip(frame)
            .filter(|(a, b)| a.abs_diff(**b) >= 8)
            .count();
        let motion = if changed < W * H / 5 {
            (0, 0)
        } else {
            shift(prev, frame)
        };
        if let Some((x, y)) = last {
            let change = f64::from(motion.0 - x).hypot(f64::from(motion.1 - y));
            values[i - 1][2] = (change >= 4.0).then_some(change);
        }
        last = Some(motion);
        if delta < 0.5 {
            values[i - 1][3] = Some(delta);
        }
    }
    for (col, reason) in ["dark", "blurred", "shaky", "frozen"].iter().enumerate() {
        let minimum = if col == 3 { 1.0 } else { 0.5 };
        let mut start = 0;
        let mut sum = 0.0;
        for i in 0..=values.len() {
            if let Some(v) = values.get(i).and_then(|r| r[col]) {
                sum += v;
                continue;
            }
            let begin = from + start as f64 * STEP;
            // A frozen interval includes the last matching frame.
            let end = to.min(from + (i + usize::from(col == 3)) as f64 * STEP);
            if end - begin >= minimum {
                let value = (sum / (i - start) as f64 * 100.0).round() / 100.0;
                bad.push(json!({"from":begin,"to":end,"reason":reason,"value":value}));
            }
            start = i + 1;
            sum = 0.0;
        }
    }
}

// Use only the installed CPU plugin. The normal transcript route can choose a remote row
// and writes a search index in the working directory, which might be the source folder.
fn speech(ff: &Ffmpeg, path: &Path, duration: f64, lang: Option<&str>) -> Option<&'static str> {
    let temp = std::env::temp_dir().canonicalize().ok()?;
    if temp.starts_with(path.parent()?) {
        return None;
    }
    let dir = temp.join(format!("scriptvox-speech-{:x}", getrandom::u64().ok()?));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir).ok()?;
    let check = || {
        let wav = dir.join("input.wav");
        let doc = dir.join("words.json");
        let status = ff
            .command()
            .args(["-nostdin", "-v", "error"])
            .args(media_gate::input(path).ok()?)
            .args([
                "-vn",
                "-t",
                &duration.to_string(),
                "-ac",
                "1",
                "-ar",
                "16000",
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&wav)
            .output()
            .ok()?;
        if !status.status.success() {
            return None;
        }
        let mut cmd = provision::whisper_command(provision::whisper_folder_now(lang)).ok()?;
        cmd.arg(wav)
            .arg(&doc)
            .env("UV_OFFLINE", "1")
            .env("HF_HUB_OFFLINE", "1");
        if let Some(l) = lang {
            cmd.args(["--lang", l]);
        }
        if !cmd.output().ok()?.status.success() {
            return None;
        }
        let result = super::read_json(&doc);
        Some(if result["words"].as_array()?.is_empty() {
            "no"
        } else {
            "yes"
        })
    };
    let answer = check();
    let _ = fs::remove_dir_all(dir);
    answer
}
