//! `scriptvox generate`: one AI video clip from a generator row (phase 2, P2-002). Same money rules as `make`: a plan
//! with a `plan_id`, `--approve` for any cost above $0, a spend cap in the ledger, and a rerun that resumes the same
//! provider job instead of paying again.

use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::plan::{self, Plan, Stage};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Args {
    pub model: String,
    /// With `--model free|cheapest|best`: the kind of output. Default `video`.
    pub kind: Option<String>,
    pub prompt: String,
    pub audio: Option<PathBuf>,
    pub video: Option<PathBuf>,
    pub voice: Option<String>,
    pub lang: Option<String>,
    pub image: Option<PathBuf>,
    pub seconds: Option<f64>,
    pub aspect: String,
    pub out: Option<PathBuf>,
    pub wait_s: u64,
    pub approve: Option<String>,
    pub max_spend: Option<f64>,
    pub plan_only: bool,
    pub idempotency_key: Option<String>,
    /// The same seed and input give the same result on a row that takes one (G075).
    pub seed: Option<u64>,
    /// The picture the clip ends on (G074): needs `image` and a row with `takes_last_frame`.
    pub last_image: Option<PathBuf>,
    pub ref_image: Vec<PathBuf>,
    pub ref_voice: Vec<PathBuf>,
    /// A song (`music.gen` rows): the words to sing and how closely to follow the guide tune given as `audio`.
    pub song: Option<SongIn>,
    /// A swap or motion row: whose face `image` is, as for `presenter` and `face swap` (`faces::consent_of`).
    pub generated: bool,
    pub own: bool,
    pub consent: Option<PathBuf>,
    /// Internal (`providers test`): `image` is ScriptVox's own test pattern with no face, so a swap or motion row asks
    /// no consent.
    pub test_pattern: bool,
}

/// The sung part of a music request (`docs/specs/melody-first.md`).
#[derive(Debug, Clone, Default)]
pub struct SongIn {
    /// A lyrics file: `[verse]` text, as `scriptvox lyrics --out` writes it.
    pub lyrics: Option<PathBuf>,
    /// 0.1 to 1: how much of the guide tune stays (0.4 to 0.6 kept the tune best on 21 Nov 2026).
    pub strength: Option<f64>,
    pub bpm: Option<u32>,
}

/// The sung part of a music request: `lyrics`, `guide_url` (the guide tune), `strength`, `bpm`, and the row's caption
/// rule: a row with `caption_prefix` gets its prompt started with it, so an adapter hears the words it was trained on.
fn song_input(
    input: &mut serde_json::Value,
    g: &crate::generators::Generator,
    song: Option<&SongIn>,
    guide: Option<&str>,
) -> Result<(), Box<Envelope>> {
    if let Some(pre) = g.caption_prefix.as_deref() {
        let p = input["prompt"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_string();
        if !p.to_lowercase().starts_with(&pre.to_lowercase()) {
            input["prompt"] = json!(if p.is_empty() {
                pre.to_string()
            } else {
                format!("{pre}, {p}")
            });
        }
    }
    if let Some(u) = guide {
        if !g.takes_guide {
            return Err(Box::new(fail(
                Exit::Usage,
                format!(
                    "{} takes no guide tune: it would make the song without it",
                    g.name
                ),
                "Drop --audio, or use a row with `takes_guide` (acestep-xl-sft-self).",
            )));
        }
        input["guide_url"] = json!(u);
    }
    let Some(s) = song else { return Ok(()) };
    if let Some(p) = &s.lyrics {
        // Its text goes to the row's service: only a .txt file inside this project, like every other input file.
        let inside = std::env::current_dir()
            .and_then(std::fs::canonicalize)
            .ok()
            .zip(std::fs::canonicalize(p).ok())
            .is_some_and(|(cwd, full)| full.starts_with(cwd));
        let txt = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"));
        if !inside || !txt {
            return Err(Box::new(fail(
                Exit::Usage,
                format!("{} is not a .txt file inside this project", p.display()),
                "Copy the lyrics into the project folder as a .txt file first.",
            )));
        }
        match std::fs::read_to_string(p) {
            Ok(t) if !t.trim().is_empty() && t.len() <= 4096 => input["lyrics"] = json!(t),
            _ => {
                return Err(Box::new(fail(
                    Exit::Usage,
                    format!("{} is not a lyrics file of 1 to 4096 bytes", p.display()),
                    "Give [verse] text, for example from `scriptvox lyrics --out song.txt`.",
                )))
            }
        }
    }
    if let Some(x) = s.strength {
        if !(0.1..=1.0).contains(&x) || guide.is_none() {
            return Err(Box::new(fail(
                Exit::Usage,
                "--strength is 0.1 to 1 and needs the guide tune as --audio",
                "Give --audio guide.wav --strength 0.5.",
            )));
        }
        input["strength"] = json!(x);
    }
    if let Some(b) = s.bpm {
        input["bpm"] = json!(b);
    }
    Ok(())
}

fn fail(exit: Exit, msg: impl Into<String>, fix: impl Into<String>) -> Envelope {
    Envelope::fail("generate", exit, msg.into(), Some(fix.into()))
}

/// A local image as a data URI, for image to video. Only images inside the project, at most 10 MB.
pub(crate) fn image_uri(p: &Path) -> Result<(String, String), Box<Envelope>> {
    file_uri(
        p,
        &[
            ("png", "image/png"),
            ("jpg", "image/jpeg"),
            ("jpeg", "image/jpeg"),
            ("webp", "image/webp"),
        ],
        10_000_000,
    )
}

/// A local audio file as a data URI (speech to text, or a voice sample). Inside the project, at most 25 MB.
fn audio_uri(p: &Path) -> Result<(String, String), Box<Envelope>> {
    file_uri(
        p,
        &[
            ("wav", "audio/wav"),
            ("mp3", "audio/mpeg"),
            ("m4a", "audio/mp4"),
            ("flac", "audio/flac"),
        ],
        25_000_000,
    )
}

fn file_uri(
    p: &Path,
    types: &[(&str, &str)],
    max: usize,
) -> Result<(String, String), Box<Envelope>> {
    let (bytes, mime) = file_bytes(p, types, max, false)?;
    let hash = blake3::hash(&bytes).to_hex()[..16].to_string();
    Ok((data_uri(&bytes, mime), hash))
}

fn data_uri(bytes: &[u8], mime: &str) -> String {
    use base64::Engine;
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

fn file_bytes<'a>(
    p: &Path,
    types: &[(&str, &'a str)],
    max: usize,
    voice_reference: bool,
) -> Result<(Vec<u8>, &'a str), Box<Envelope>> {
    let bad = |exit: Exit, msg: String, fix: &str| Box::new(fail(exit, msg, fix));
    let cwd = std::env::current_dir()
        .map_err(|e| bad(Exit::Error, e.to_string(), "Check the folder."))?;
    let full = std::fs::canonicalize(p).map_err(|e| {
        bad(
            Exit::Usage,
            format!("{}: {e}", p.display()),
            "Give a file inside this project.",
        )
    })?;
    // A saved persona's picture: checked when it was added and when the brief loaded.
    if !full.starts_with(std::fs::canonicalize(&cwd).unwrap_or(cwd))
        && !crate::persona::is_stored(&full)
    {
        return Err(bad(
            Exit::Usage,
            format!("{} is outside this project", p.display()),
            "Copy the file into the project folder first.",
        ));
    }
    let ext = full
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let Some(&(_, mime)) = types.iter().find(|(e, _)| *e == ext) else {
        let names: Vec<_> = types.iter().map(|t| t.0).collect();
        return Err(bad(
            Exit::Usage,
            format!("{} is not one of {}", p.display(), names.join(", ")),
            "Use a supported file type.",
        ));
    };
    use std::io::Read;
    let read_error = |e: std::io::Error| bad(Exit::Error, e.to_string(), "Check the file.");
    let file = std::fs::File::open(&full).map_err(read_error)?;
    let too_large = || {
        bad(
            Exit::Usage,
            format!("{} is over {} MB", p.display(), max / 1_000_000),
            "Use a smaller file.",
        )
    };
    if file.metadata().map_err(read_error)?.len() > max as u64 {
        return Err(too_large());
    }
    // Bound the read even if the file grows after the size check.
    let mut bytes = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(read_error)?;
    if bytes.len() > max {
        return Err(too_large());
    }
    // The name is not proof: the first bytes must be a picture for a picture, and not a picture for a sound.
    let is = crate::media_gate::sniff(&bytes[..bytes.len().min(512)]);
    let picture = mime.starts_with("image/");
    // A picture goes out under the type of its name, so it must be one of the three the rows take (a BMP is not).
    let fits = |k: crate::media_gate::Plain| match picture {
        true => matches!(k.format, "png" | "mjpeg" | "webp"),
        false => k.kind != crate::media_gate::Kind::Picture,
    };
    if !is.is_ok_and(fits) {
        return Err(bad(
            Exit::Usage,
            format!(
                "{} is not {} by its first bytes",
                p.display(),
                if picture {
                    "a PNG, JPEG or WebP picture"
                } else {
                    "a sound or video file"
                }
            ),
            crate::media_gate::ACCEPTED,
        ));
    }
    let digest = blake3::hash(&bytes).to_hex();
    if voice_reference {
        if !is.is_ok_and(|k| k.kind == crate::media_gate::Kind::Sound && k.format == ext) {
            return Err(bad(
                Exit::Usage,
                "Invalid voice sample format".into(),
                "Use a sound file with the matching extension.",
            ));
        }
        if crate::voices::consent_for_hash(&digest).is_none() {
            let action = format!("Record permission with scriptvox voices add --sample '{}' --consent <proof>, or --own for your own voice.",p.display());
            let mut env = bad(
                Exit::NeedsInput,
                "Voice reference has no consent record".into(),
                &action,
            );
            env.needs_input =
                vec![json!({"kind":"consent","field":"consent","human_action":action})];
            return Err(env);
        }
    }
    Ok((bytes, mime))
}

/// Validate the exact bytes that will leave the project, including consent by content.
pub(crate) fn voice_reference(
    p: &Path,
    seconds: usize,
) -> Result<(Vec<u8>, &'static str), Box<Envelope>> {
    let sample = file_bytes(
        p,
        &[
            ("mp3", "audio/mpeg"),
            ("wav", "audio/wav"),
            ("flac", "audio/flac"),
            ("ogg", "audio/ogg"),
        ],
        25_000_000,
        true,
    )?;
    check_voice_duration(p, &sample.0, seconds)?;
    Ok(sample)
}

fn check_voice_duration(p: &Path, bytes: &[u8], seconds: usize) -> Result<(), Box<Envelope>> {
    let bad = |why: String| {
        Box::new(fail(
            Exit::Usage,
            why,
            format!("Give an MP3, WAV, FLAC or Ogg audio sample up to {seconds} seconds long."),
        ))
    };
    let ff = crate::engine_ffmpeg::Ffmpeg::locate(false, false)
        .map_err(|e| Box::new(crate::engine_ffmpeg::locate_failure("generate", e)))?;
    // ffprobe needs a seekable file. Never reopen the source after consent.
    let nonce = getrandom::u64().map_err(|e| bad(e.to_string()))?;
    let dir = std::env::temp_dir().join(format!("scriptvox-voice-{nonce:x}"));
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir).map_err(|e| bad(e.to_string()))?;
    let copy = dir.join("sample");
    let length = std::fs::write(&copy, bytes)
        .map_err(|e| e.to_string())
        .and_then(|_| ff.duration(&copy));
    let _ = std::fs::remove_file(&copy);
    let _ = std::fs::remove_dir(&dir);
    let length = length.map_err(bad)?;
    if !(length > 0. && length <= seconds as f64) {
        return Err(bad(format!(
            "{} is {length:.2} s, limit {seconds} s",
            p.display()
        )));
    }
    Ok(())
}

/// Add the ordered files before any generated cast pictures. Only submit sends them.
pub(crate) fn references(
    row: &crate::generators::Generator,
    input: &mut Value,
    images: &[PathBuf],
    voices: &[PathBuf],
    cast: usize,
) -> Result<(), Box<Envelope>> {
    let count = images.len() + cast;
    let bad = |msg: String| {
        Box::new(fail(
            Exit::Usage,
            msg,
            "Check the reference limits in scriptvox providers.",
        ))
    };
    if row.r2v.is_none()
        || count == 0
        || count > row.max_references
        || voices.len() > row.max_voice_references
    {
        return Err(bad(format!(
            "{} takes 1 to {} reference images and up to {} voice samples, got {count} and {}",
            row.name,
            row.max_references,
            row.max_voice_references,
            voices.len()
        )));
    }
    if !images.is_empty() {
        input[row.reference_key()] = json!(images
            .iter()
            .map(|p| image_uri(p).map(|v| v.0))
            .collect::<Result<Vec<_>, _>>()?);
    }
    if !voices.is_empty() {
        input["reference_audio_urls"] = json!(voices
            .iter()
            .map(|p| voice_reference(p, row.max_voice_seconds)
                .map(|(bytes, mime)| data_uri(&bytes, mime)))
            .collect::<Result<Vec<_>, _>>()?);
    }
    Ok(())
}

/// Keep file data out of plans and bind approval to content, role and order.
pub(crate) fn reference_id(row: &crate::generators::Generator, input: &Value) -> Value {
    let mut id = input.clone();
    for k in [row.reference_key(), "reference_audio_urls"] {
        if let Some(items) = id.get_mut(k).and_then(Value::as_array_mut) {
            for item in items {
                if let Some(data) = item.as_str() {
                    *item = json!(format!("blake3:{}", blake3::hash(data.as_bytes())));
                }
            }
        }
    }
    id
}

/// The smallest call a row can do. The prompt or test file by kind, the row's shortest length, and the same plan and
/// approval as `generate`. The result names the row's terms.
pub fn provider_test(
    row: &str,
    wait_s: u64,
    approve: Option<String>,
    max_spend: Option<f64>,
    plan_only: bool,
    use_system: bool,
) -> Envelope {
    let say = |m: Exit, e: String, fix: &str| Envelope::fail("providers", m, e, Some(fix.into()));
    // A stock row (Pexels, Pixabay, Commons, Archive): one search, no download, no cost.
    if let Some(r) = crate::http_rows::rows().into_iter().find(|r| r.name == row) {
        let Some(key) = crate::keys::resolve(&r.key)
            .map(|(k, _)| k)
            .or_else(|| r.keyless().then(String::new))
        else {
            return say(
                Exit::NeedsInput,
                format!("no {} key", r.key),
                &format!("Run `scriptvox keys set {}` in your terminal.", r.key),
            );
        };
        if plan_only {
            return Envelope::ok("providers").with(
                "test",
                json!({"row": row, "kind": r.kind, "call": "one search for 'ocean', no download", "cost_usd": 0}),
            );
        }
        return match crate::http_rows::search(&r, &key, "ocean", "landscape", 0) {
            Ok(c) => Envelope::ok("providers").with(
                "test",
                json!({"row": row, "kind": r.kind, "query": "ocean", "results": c.len(),
                       "first": c.first().map(|c| json!({"page": c.page, "terms": c.terms}))}),
            ),
            Err(e) => say(
                if e.fallback() {
                    Exit::ProviderRetryable
                } else {
                    Exit::Error
                },
                e.message,
                "Run it again later; a rate limit clears in minutes.",
            ),
        };
    }
    if let Some((why, fix)) = crate::generators::problem(row) {
        return say(Exit::Usage, why, &fix);
    }
    let Some(g) = crate::generators::all().into_iter().find(|g| g.name == row) else {
        return say(
            Exit::Usage,
            format!("no row {row}"),
            "`scriptvox providers` lists the rows.",
        );
    };
    let dir = std::path::PathBuf::from(".scriptvox/provider-test");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return say(Exit::Error, e.to_string(), "Check the folder is writable.");
    }
    let needs_audio = matches!(g.kind.as_str(), "stt" | "stems" | "master" | "lipsync");
    let needs_video = g.requires_video
        || matches!(
            g.kind.as_str(),
            "lipsync" | "upscale" | "interpolate" | "matte" | "swap" | "motion"
        )
        || (g.kind == "sfx.gen" && g.t2v.as_deref().is_some_and(|t| t.ends_with("/v2a")));
    let lavfi = |args: &[&str], to: &Path| -> Result<(), String> {
        let ff = crate::engine_ffmpeg::Ffmpeg::locate(use_system, true)?;
        let mut args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        args.push(to.display().to_string());
        ff.run(Path::new("."), &args, None)
    };
    let needs_image = g.requires_image || g.takes_character();
    let (wav, clip, pic) = (
        dir.join("test.wav"),
        dir.join("test.mp4"),
        dir.join("test.png"),
    );
    if needs_audio || needs_video {
        if let Err(e) = crate::engine_ffmpeg::Ffmpeg::locate(use_system, true) {
            return crate::engine_ffmpeg::locate_failure("providers", e);
        }
    }
    if needs_audio {
        if let Err(e) = lavfi(&["-f", "lavfi", "-i", "sine=f=440:d=2:r=16000"], &wav) {
            return say(Exit::Error, e, "Run `scriptvox setup`.");
        }
    }
    if needs_video {
        let args = [
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=256x256:d=1:r=16",
            "-pix_fmt",
            "yuv420p",
        ];
        if let Err(e) = lavfi(&args, &clip) {
            return say(Exit::Error, e, "Run `scriptvox setup`.");
        }
    }
    if needs_image {
        let args = ["-f", "lavfi", "-i", "testsrc2=s=256x256", "-frames:v", "1"];
        if let Err(e) = lavfi(&args, &pic) {
            return say(Exit::Error, e, "Run `scriptvox setup`.");
        }
    }
    let prompt = match g.kind.as_str() {
        "tts" => "This is a test.",
        "music.gen" => "A short calm piano phrase.",
        "sfx.gen" => "A door closes.",
        "image.gen" | "video.gen" => "A red ball on a white floor.",
        _ => "",
    };
    let seconds = g.durations.iter().copied().reduce(f64::min);
    let aspect = g.aspects.first().cloned().unwrap_or_else(|| "16:9".into());
    let terms = json!(g.terms);
    let mut env = run(Args {
        ref_image: vec![],
        ref_voice: vec![],
        last_image: None,
        song: None,
        generated: false,
        own: false,
        consent: None,
        test_pattern: needs_image,
        model: row.to_string(),
        kind: None,
        prompt: prompt.to_string(),
        audio: needs_audio.then(|| wav.clone()),
        video: needs_video.then(|| clip.clone()),
        voice: None,
        lang: (g.kind == "tts").then(|| "en".to_string()),
        image: needs_image.then(|| pic.clone()),
        seconds,
        aspect,
        out: None,
        wait_s,
        approve,
        max_spend,
        plan_only,
        idempotency_key: None,
        seed: None,
    });
    env.command = "providers".into();
    for step in &mut env.next {
        if let Some(id) = step.strip_prefix("scriptvox generate ... --approve ") {
            *step = format!("scriptvox providers test {row} --approve {id}");
        }
    }
    if env.ok && g.kind == "tts" {
        let f = listen(&env, prompt, use_system);
        env.findings.push(json!(f));
        if f.status == "fail" {
            let mut e = Envelope::fail("providers", Exit::GateFailed, f.detail, f.fix);
            e.findings = env.findings;
            e.artifacts = env.artifacts;
            env = e;
        }
    }
    env.with(
        "test",
        json!({"row": row, "kind": g.kind, "seconds": seconds, "terms": terms}),
    )
}

/// The listening check of a voice row (G049): a free speech row hears the test line, and each word must come back.
fn listen(env: &Envelope, said: &str, use_system: bool) -> crate::gates::Finding {
    let finding = |status, detail: String, fix: Option<String>| crate::gates::Finding {
        gate: "listen",
        status,
        detail,
        fix,
    };
    let audio = env
        .artifacts
        .get("audio")
        .and_then(|v| v.as_str())
        .map(PathBuf::from);
    let ff = crate::engine_ffmpeg::Ffmpeg::locate(use_system, false);
    let (Some(audio), Ok(ff), Some(_)) = (audio, ff, crate::opentts::rows("stt")) else {
        return finding(
            "warn",
            "not checked: no free speech to text row heard the voice".into(),
            Some("Run `scriptvox setup speech-local`, then test again.".into()),
        );
    };
    let total = ff.duration(&audio).unwrap_or(0.0);
    let heard = match crate::analyze::transcribe(&ff, &audio, Some("en"), total) {
        Ok((doc, _)) => doc["text"].as_str().unwrap_or("").to_lowercase(),
        Err(e) => {
            let why = e.error.map(|x| x.message).unwrap_or_default();
            return finding("warn", format!("not checked: {why}"), None);
        }
    };
    let norm = |s: &str| -> Vec<String> {
        s.split_whitespace()
            .map(|w| {
                w.trim_matches(|c: char| !c.is_alphanumeric())
                    .to_lowercase()
            })
            .filter(|w| !w.is_empty())
            .collect()
    };
    let got = norm(&heard);
    let missing: Vec<String> = norm(said)
        .into_iter()
        .filter(|w| !got.contains(w))
        .collect();
    if missing.is_empty() {
        finding("pass", format!("heard \"{}\"", heard.trim()), None)
    } else {
        finding(
            "fail",
            format!(
                "heard \"{}\", missing: {}",
                heard.trim(),
                missing.join(", ")
            ),
            Some("The row did not say the test line: check its model and voice.".into()),
        )
    }
}

pub fn run(mut a: Args) -> Envelope {
    let mut chosen = None;
    if let Some(picked) =
        crate::generators::choose_by_word(&a.model, a.kind.as_deref().unwrap_or("video"))
    {
        match picked {
            Ok((g, why)) => {
                eprintln!("scriptvox: --model {} picked {}: {why}", a.model, g.name);
                chosen = Some(json!({"word": a.model, "row": g.name, "why": why}));
                a.model = g.name;
            }
            Err(why) => {
                return fail(
                    Exit::NeedsInput,
                    why,
                    "Name a row with `--model`, or run `scriptvox providers`.",
                )
            }
        }
    }
    let mut env = run_row(a);
    if let Some(c) = chosen {
        env = env.with("row_choice", c);
    }
    env
}

/// Up to two other rows of this kind that can take this same request and fit `--max-spend`, cheapest first:
/// each one a command to plan it, with its price after `#`. Empty with no cap.
fn cheaper_commands(
    a: &Args,
    g: &crate::generators::Generator,
    rows: &[crate::generators::Generator],
    want: f64,
    input_s: f64,
) -> Vec<String> {
    let Some(cap) = a.max_spend else {
        return vec![];
    };
    if !a.ref_image.is_empty() || !a.ref_voice.is_empty() {
        return vec![];
    }
    let mut fits: Vec<(f64, f64, &crate::generators::Generator)> = rows
        .iter()
        .filter(|o| {
            o.name != g.name
                && o.kind == g.kind
                && !o.unknown_price()
                && o.why_not().is_none()
                // The same request must work on it: its modes, its frame, its length, a price we can work out.
                && (o.t2v.is_some() || a.image.is_some())
                && (a.video.is_some() || !o.requires_video)
                && (a.video.is_some() || !o.t2v.as_deref().is_some_and(|t| t.ends_with("/v2a")))
                && (a.image.is_none() || o.i2v.is_some() || o.takes_reference)
                && (a.last_image.is_none() || o.takes_last_frame.is_some())
                && (!o.visual() || o.aspects.contains(&a.aspect))
                && (o.durations.is_empty() || o.duration_for(want) + 1e-9 >= want)
                && (o.usd_per_input_s == 0.0 || input_s > 0.0)
        })
        .map(|o| {
            let s = o.duration_for(want);
            let refs = usize::from(a.image.is_some() && o.takes_reference);
            (o.cost_for(s, input_s, refs), s, o)
        })
        .filter(|(cost, ..)| *cost <= cap + 1e-9)
        .collect();
    fits.sort_by(|x, y| x.0.total_cmp(&y.0));
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let path = |flag: &str, p: &Option<PathBuf>| {
        p.as_ref().map_or(String::new(), |p| {
            format!(" {flag} {}", quote(&p.display().to_string()))
        })
    };
    fits.iter()
        .take(2)
        .map(|(cost, s, o)| {
            let mut c = format!("scriptvox generate --model {}", o.name);
            if !a.prompt.is_empty() {
                c += &format!(" --prompt {}", quote(&a.prompt));
            }
            for (flag, p) in [
                ("--audio", &a.audio),
                ("--video", &a.video),
                ("--image", &a.image),
                ("--last-image", &a.last_image),
            ] {
                c += &path(flag, p);
            }
            if let Some(v) = &a.voice {
                c += &format!(" --voice {}", quote(v));
            }
            if let Some(l) = &a.lang {
                c += &format!(" --lang {}", quote(l));
            }
            if o.timed() {
                c += &format!(" --seconds {s}");
            }
            if o.visual() {
                c += &format!(" --aspect {}", a.aspect);
            }
            format!("{c} --plan --max-spend {cap}  # ${cost:.2}")
        })
        .collect()
}

fn run_row(a: Args) -> Envelope {
    if let Some((why, fix)) = crate::generators::problem(&a.model) {
        return fail(Exit::Usage, why, fix);
    }
    let rows = crate::generators::all();
    let Some(g) = rows.iter().find(|g| g.name == a.model) else {
        if a.model == crate::generators::local_image().name {
            return fail(
                Exit::NeedsInput,
                format!("{} is not installed", a.model),
                "Run `scriptvox setup image-local`: about 5 GB, free, on this machine.",
            );
        }
        let near = crate::generators::nearest(&a.model, &rows, a.kind.as_deref());
        return fail(
            Exit::Usage,
            format!("unknown model {}", a.model),
            format!("Nearest: {}. `scriptvox providers` lists them all, or use `--model free`, `cheapest` or `best`. To add one: `scriptvox models add <hf id, local file or fal endpoint>`.", near.join(", ")),
        );
    };
    if plan::local_only() && !g.runs_locally() {
        return plan::offline_stop("generate");
    }
    if let Some(b) = g
        .admission(a.max_spend)
        .filter(|b| b.kind == "retired" || b.kind == "price")
    {
        return fail(Exit::Usage, b.why, b.fix);
    }
    if g.visual() && !g.aspects.contains(&a.aspect) {
        return fail(
            Exit::Usage,
            format!("{} does not offer {}", g.name, a.aspect),
            format!("Use one of: {}.", g.aspects.join(", ")),
        );
    }
    if !matches!(
        g.kind.as_str(),
        "stt"
            | "stems"
            | "master"
            | "upscale"
            | "interpolate"
            | "matte"
            | "lipsync"
            | "swap"
            | "motion"
    ) && a.prompt.trim().is_empty()
    {
        return fail(
            Exit::Usage,
            "the prompt is empty",
            "Give --prompt: the shot, the sound, or the text to speak.",
        );
    }
    if matches!(g.kind.as_str(), "stt" | "stems" | "master") && a.audio.is_none() {
        return fail(
            Exit::Usage,
            format!("a {} row needs --audio", g.kind),
            "Give --audio <file inside this project>.",
        );
    }
    if g.kind == "lipsync" && (a.video.is_none() || a.audio.is_none()) {
        return fail(
            Exit::Usage,
            "a lipsync row needs --video and --audio",
            "Give --video <mp4 inside this project> and --audio <the new voice>.",
        );
    }
    if g.takes_character() && (a.video.is_none() || a.image.is_none()) {
        return fail(
            Exit::Usage,
            format!("a {} row needs --video and --image", g.kind),
            "Give --video <mp4 with the person to replace or follow> and --image <one picture of the character>.",
        );
    }
    // A swap or motion row puts the face of --image into a clip: say whose face it is first, before any money (and in
    // --plan).
    let swap_consent = match (g.takes_character(), &a.image) {
        (true, Some(_)) if a.test_pattern => Some(json!({"kind": "test_pattern"})),
        (true, Some(img)) => {
            match crate::faces::consent_of(
                "generate",
                &format!("a {} row", g.kind),
                img,
                a.generated,
                a.own,
                a.consent.as_deref(),
            ) {
                Ok(c) => Some(c),
                Err(env) => return *env,
            }
        }
        _ => None,
    };
    if matches!(g.kind.as_str(), "upscale" | "interpolate" | "matte") && a.video.is_none() {
        return fail(
            Exit::Usage,
            format!("a {} row needs --video", g.kind),
            "Give --video <mp4 inside this project>.",
        );
    }
    // 28 MB: base64 makes it about 37 MB, under the 40 MB body limit of scriptvox-gen.
    let (video, video_hash) = match &a.video {
        Some(p) => match file_uri(p, &[("mp4", "video/mp4")], 28_000_000) {
            Ok((u, h)) => (Some(u), Some(h)),
            Err(env) => return *env,
        },
        None => (None, None),
    };
    // A voice sample to clone: a person's voice needs their consent on record (G036).
    if let (true, Some(sample)) = (g.kind == "tts", &a.audio) {
        if crate::voices::consent_id(sample).is_none() {
            let action = format!(
                "Your own voice: scriptvox voices add --sample {0} --own. Another person's voice: scriptvox voices add --sample {0} --consent <proof file>",
                sample.display()
            );
            let mut env = fail(
                Exit::NeedsInput,
                "this row clones a voice, and this sample has no consent record",
                action.clone(),
            );
            env.needs_input =
                vec![json!({"field": "consent", "kind": "consent", "human_action": action})];
            return env;
        }
    }
    let (audio, audio_hash) = match &a.audio {
        Some(p) => match audio_uri(p) {
            Ok((u, h)) => (Some(u), Some(h)),
            Err(env) => return *env,
        },
        None => (None, None),
    };
    let direct = !a.ref_image.is_empty() || !a.ref_voice.is_empty();
    if direct && a.last_image.is_some() {
        return fail(
            Exit::Usage,
            "Reference video cannot use --last-image",
            "Drop --last-image.",
        );
    }
    let (image, image_hash) = match a.image.as_ref().filter(|_| !direct) {
        Some(p) => match image_uri(p) {
            Ok((u, h)) => (Some(u), Some(h)),
            Err(env) => return *env,
        },
        None => (None, None),
    };
    if g.requires_image && image.is_none() {
        return fail(
            Exit::Usage,
            "this edit needs --image",
            "Give a local picture with --image.",
        );
    }
    if g.requires_video && video.is_none() {
        return fail(
            Exit::Usage,
            "this row needs --video",
            "Give a local clip with --video.",
        );
    }
    if g.gateway == "fal"
        && matches!(g.kind.as_str(), "sfx.gen" | "music.gen")
        && ((!g.requires_video && video.is_some()) || a.song.is_some())
    {
        return fail(
            Exit::Usage,
            "unsupported sound inputs",
            "Use --prompt and only add --video for a video row.",
        );
    }
    if image.is_some() && g.i2v.is_none() && !g.takes_reference && !g.takes_character() {
        return fail(
            Exit::Usage,
            format!("{} has no image to video endpoint", g.name),
            "Drop --image, or pick a row with i2v.",
        );
    }
    let (last, last_hash) = match &a.last_image {
        Some(p) => match image_uri(p) {
            Ok((u, h)) => (Some(u), Some(h)),
            Err(env) => return *env,
        },
        None => (None, None),
    };
    if last.is_some() && image.is_none() {
        return fail(
            Exit::Usage,
            "--last-image needs --image: the clip goes from the first picture to the last",
            "Add --image with the first frame.",
        );
    }
    // Sound for a clip (sfx row with --video) defaults to the clip's own length.
    let clip_len = || {
        let v = a
            .video
            .as_ref()
            .filter(|_| g.kind == "sfx.gen" || g.requires_video)?;
        let ff = crate::engine_ffmpeg::Ffmpeg::locate(false, false).ok()?;
        ff.duration(v).ok().map(|s| {
            if g.requires_video {
                s.floor()
            } else {
                s.round()
            }
        })
    };
    // A paid transcript costs by the length of its audio, so that length must be known before a plan.
    let audio_len = if g.kind == "stt" && g.paid() {
        let measured = crate::engine_ffmpeg::Ffmpeg::locate(false, false)
            .ok()
            .zip(a.audio.as_ref())
            .and_then(|(ff, p)| ff.duration(p).ok());
        match measured {
            Some(s) => Some(s.ceil()),
            None => {
                return fail(
                    Exit::Usage,
                    "cannot measure the audio, so this paid row has no price",
                    "Give an audio file FFmpeg can read, and run `scriptvox setup` first.",
                )
            }
        }
    } else {
        None
    };
    let want = audio_len
        .or(a.seconds)
        .or_else(clip_len)
        .unwrap_or_else(|| g.durations.first().copied().unwrap_or(0.0));
    let seconds = g.duration_for(want);
    // Longer than the row's longest clip: a chain of clips, each from the last frame of the one before (chain.md).
    let chain = match a
        .seconds
        .map(|s| crate::genjob::chain_for(g, s, last.is_some()))
    {
        Some(Err((why, fix))) => return fail(Exit::Usage, why, fix),
        Some(Ok(c)) => c,
        None => None,
    };
    // A row gives its own lengths: a shorter clip than `--seconds` asked is said, not silent (`--seconds 10` on a row
    // of 5 s planned 5 s with no word, 11 Nov 2026).
    let short = a.seconds.filter(|s| chain.is_none() && seconds + 0.01 < *s).map(|s| {
        json!({"gate": "length", "status": "warn",
            "detail": format!("--seconds {s} was asked; {} gives {seconds} s at most", g.name),
            "fix": "Pick a row with that length: `scriptvox providers --json` lists `durations` for each row."})
    });
    if direct && chain.is_some() {
        return fail(
            Exit::Usage,
            "References need one clip",
            "Choose a duration within the row limit.",
        );
    }
    let audio_for_guide = audio.clone();
    let input = g.with_seed(
        g.request(&crate::generators::GenInput {
            prompt: a.prompt.clone(),
            seconds,
            aspect: a.aspect.clone(),
            image: image.clone(),
            audio: audio.clone(),
            video,
            voice: a.voice.clone(),
            lang: a.lang.clone(),
        }),
        a.seed,
    );
    let Some(mut input) = g.with_last_frame(input, last.as_deref()) else {
        return fail(
            Exit::Usage,
            format!("{} takes no last frame", g.name),
            "Drop --last-image, or pick a row with `takes_last_frame` in `scriptvox providers`.",
        );
    };
    // A song: the words, the guide tune (`--audio`) and how closely to follow it, and the row's caption rule.
    if g.kind == "music.gen" {
        if let Err(env) = song_input(&mut input, g, a.song.as_ref(), audio_for_guide.as_deref()) {
            return *env;
        }
    } else if a.song.is_some() {
        return fail(
            Exit::Usage,
            format!(
                "{} is a {} row: --lyrics, --strength and --bpm are for music rows",
                g.name, g.kind
            ),
            "Pick a music row: `scriptvox providers --kind music`.",
        );
    }
    let input_s =
        if g.usd_per_input_s > 0.0 {
            let measured = crate::engine_ffmpeg::Ffmpeg::locate(false, false)
                .ok()
                .zip(a.video.as_ref())
                .and_then(|(ff, p)| ff.duration(p).ok());
            match measured {
                Some(s) => s,
                None => return fail(
                    Exit::Usage,
                    "cannot measure the source video, so this paid row has no price",
                    "Give --video with a file FFmpeg can read, and run `scriptvox setup` first.",
                ),
            }
        } else {
            0.0
        };
    let references = if direct {
        let pics: Vec<_> = a.image.iter().chain(&a.ref_image).cloned().collect();
        if let Err(e) = references(g, &mut input, &pics, &a.ref_voice, 0) {
            return *e;
        }
        pics.len()
    } else {
        usize::from(a.image.is_some() && (g.takes_reference || g.usd_per_reference > 0.0))
    };
    // A user's row with no known price costs at most what the user allows: no cap, no call.
    let one = if g.unknown_price() {
        a.max_spend.unwrap_or_default()
    } else {
        g.cost_for(seconds, input_s, references)
    };
    let segments = chain.as_ref().map_or(1, |c| c.segments);
    let later = if g.usd_per_reference > 0.0 {
        g.cost_for(seconds, 0.0, 1)
    } else {
        one
    };
    let cost = one + later * (segments - 1) as f64;
    // The plan id covers everything that decides the cost and the clip; the image by its hash, not its bytes.
    let mut id_input = if direct {
        reference_id(g, &input)
    } else {
        input.clone()
    };
    // Files count by their hash in the plan id, never by their bytes.
    let last_field = g.takes_last_frame.clone().unwrap_or_default();
    for (k, h) in [
        (g.image_key(), &image_hash),
        ("image_urls", &image_hash),
        (last_field.as_str(), &last_hash),
        ("audio_url", &audio_hash),
        ("reference_audio_url", &audio_hash),
        ("guide_url", &audio_hash),
        ("video_url", &video_hash),
    ] {
        if let (Some(h), Some(_)) = (h, id_input.get(k)) {
            id_input[k] = json!(format!("blake3:{h}"));
        }
    }
    let mut id_json = json!({"command": "generate", "model": g.name, "input": id_input, "usd_per_s": g.usd_per_s, "usd_each": g.usd_each, "audio_s": audio_len, "cost": cost, "base": g.base, "key": g.key});
    // Only a chain: a single clip keeps its old id.
    if let Some(c) = &chain {
        id_json["chain"] = json!({"segments": c.segments, "seconds": c.total});
    }
    let mut stages = vec![Stage {
        stage: "generate",
        tool: format!("video.gen.{}", g.name),
        cost_usd: one,
        network: g.gateway != "local",
        explain: format!(
            "{}{} through {}, {} {}{}",
            if segments > 1 {
                format!("segment 1 of {segments}: ")
            } else {
                String::new()
            },
            g.name,
            g.gateway,
            g.cost_words(seconds),
            if g.unknown_price() {
                format!("(at most your --max-spend of ${cost:.2})")
            } else {
                format!(
                    "({} price, read {} from {})",
                    g.price, g.price_checked, g.price_source
                )
            },
            g.stale_note()
                + &g.takes_s.map_or(String::new(), |t| {
                    format!("; takes about {t:.0} s, measured")
                })
                + &g.external_note()
                + &g.seed_note(a.seed)
        ),
    }];
    // Each later segment waits for the one before: its first picture is that segment's last frame.
    for k in 2..=segments {
        stages.push(Stage {
            stage: "chain",
            tool: format!("video.gen.{}", g.name),
            cost_usd: later,
            network: g.gateway != "local",
            explain: format!(
                "segment {k} of {segments}: {seconds} s by image to video from the last frame of segment {}, after it, not at once; {}",
                k - 1,
                g.cost_words(seconds)
            ),
        });
    }
    let plan = Plan {
        plan_id: plan::plan_id(&id_json),
        cost_usd: cost,
        stages,
        downloads: vec![],
    };
    // Before any approval: a row that cannot run says so first. Nothing is called and nothing is spent.
    let say_why_not = |env: &mut Envelope| {
        if let Some(b) = g.why_not() {
            let field = match b.kind {
                "secret" => format!("generate.{}.api_key", g.key),
                _ => "generate.row".to_string(),
            };
            env.needs_input
                .push(crate::voices::needs_input(&field, b.kind, &b.fix, vec![]));
            env.next.insert(0, b.fix);
        }
    };
    // A stale approval is no approval: only the plan's own id goes on to the reserve.
    if a.approve.as_deref() != Some(plan.plan_id.as_str()) {
        let cheaper = cheaper_commands(&a, g, &rows, want, input_s);
        if let Some(env) = plan::over_cap("generate", &plan.plan_id, cost, a.max_spend, cheaper) {
            return env.with("stages", json!(plan.stages));
        }
    }
    if a.plan_only {
        let mut env = Envelope::ok("plan");
        env.plan_id = Some(plan.plan_id.clone());
        // A free plan needs no approval: the same command without --plan runs it.
        env.next = vec![if cost > 0.0 {
            format!("scriptvox generate ... --approve {}", plan.plan_id)
        } else {
            "Run the same command without --plan.".to_string()
        }];
        say_why_not(&mut env);
        env.metrics.insert("cost_usd".into(), json!(cost));
        env.findings.extend(crate::generators::plan_finding());
        env.findings.extend(short);
        if let Some(c) = &swap_consent {
            env = env.with("consent", c.clone());
        }
        if let Some(c) = &chain {
            env.findings.push(c.finding("the clip"));
            env = env.with("chain", c.json("clip"));
        }
        return env.with("stages", json!(plan.stages));
    }
    if let Some(why) = plan::needs_approval(&plan.plan_id, plan.cost_usd, a.approve.as_deref()) {
        let mut env = fail(
            Exit::ApprovalNeeded,
            format!(
                "approval needed: {} (${cost:.2})",
                why["reason"].as_str().unwrap_or("")
            ),
            format!("Run the same command with --approve {}", plan.plan_id),
        );
        env.status = "approval_needed";
        env.plan_id = Some(plan.plan_id.clone());
        env.next = vec![format!("scriptvox generate ... --approve {}", plan.plan_id)];
        say_why_not(&mut env);
        env.metrics.insert("cost_usd".into(), json!(cost));
        return env.with("stages", json!(plan.stages));
    }
    // The same plan (and key) is the same run, so a rerun finds the job record and resumes it.
    let run_id = plan::run_id_for(
        &plan.plan_id,
        a.idempotency_key.as_deref().unwrap_or("generate"),
    );
    let project = Path::new(".");
    let dir = project.join(".scriptvox/runs").join(&run_id);
    let cap = a.max_spend.unwrap_or(cost);
    // A reference picture on an image row stays on the row's text endpoint.
    let with_image = image.is_some() && g.i2v.is_some();
    let mut sound_checks = Vec::new();
    let made = match &chain {
        Some(c) => match crate::engine_ffmpeg::Ffmpeg::locate(false, false) {
            // Before any call: the segments are joined by FFmpeg.
            Err(e) => return crate::engine_ffmpeg::locate_failure("generate", e),
            Ok(ff) => crate::genjob::run_chain(
                g,
                &input,
                with_image,
                c,
                &a.prompt,
                &a.aspect,
                a.seed,
                &ff,
                project,
                &dir,
                "clip",
                &run_id,
                cap,
                a.wait_s,
                &mut sound_checks,
                None,
            ),
        },
        None => crate::genjob::run_priced(
            g,
            &input,
            with_image,
            project,
            &dir,
            "clip",
            &run_id,
            cap,
            a.wait_s,
            // The plan's own price: the reserve must hold what was approved, whatever the request shows of it.
            g.paid().then_some(cost),
        ),
    };
    let seconds = chain.as_ref().map_or(seconds, |c| c.total);
    match made {
        Ok((video, spent)) => {
            let out = a.out.unwrap_or_else(|| {
                PathBuf::from("scriptvox-out").join(format!("{run_id}-{}.{}", g.name, g.ext()))
            });
            if let Some(parent) = out.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = std::fs::copy(&video, &out) {
                return fail(
                    Exit::Error,
                    format!(
                        "the clip is at {} but copying it failed: {e}",
                        video.display()
                    ),
                    "Copy it by hand.",
                );
            }
            // P2-006: check the clip. No FFmpeg here means no check, said in a finding, never a silent pass.
            let mut findings = match crate::engine_ffmpeg::Ffmpeg::locate(false, false) {
                Ok(ff) if g.kind == "image.gen" => {
                    crate::gates::picture_bars(&ff, &out).into_iter().collect()
                }
                _ if g.kind != "video.gen" => vec![],
                Ok(ff) => {
                    let f =
                        crate::gates::clip_check(&ff, &out, seconds, &a.aspect, a.image.is_some());
                    crate::row_score::record(&g.name, !f.iter().any(|f| f.status == "fail"));
                    f
                }
                Err(e) => vec![crate::gates::Finding {
                    gate: "clip_check",
                    status: "warn",
                    detail: format!("not checked: {e}"),
                    fix: Some("Run `scriptvox setup` to install FFmpeg.".into()),
                }],
            };
            findings.extend(sound_checks);
            let failed = findings.iter().find(|f| f.status == "fail").cloned();
            let mut env = match &failed {
                Some(f) => fail(
                    Exit::GateFailed,
                    format!("the clip failed a check: {}", f.detail),
                    f.fix.clone().unwrap_or_default(),
                ),
                None => {
                    crate::row_score::record_proven(g);
                    Envelope::ok("generate")
                }
            };
            env.findings = findings.iter().map(|f| json!(f)).collect();
            env.findings.extend(short);
            if let Some(c) = &chain {
                env.findings.push(c.finding("the clip"));
                env = env.with("chain", c.json("clip"));
            }
            env.run_id = Some(run_id);
            env.plan_id = Some(plan.plan_id);
            env.artifacts.insert(
                match g.kind.as_str() {
                    "video.gen" | "upscale" | "interpolate" | "matte" | "lipsync" | "swap"
                    | "motion" => "video",
                    "image.gen" => "image",
                    "stt" => "transcript",
                    _ => "audio",
                }
                .into(),
                json!(std::path::absolute(&out).unwrap_or(out)),
            );
            env.metrics.insert("cost_usd".into(), json!(spent));
            env.metrics.insert("seconds".into(), json!(seconds));
            if let Some(c) = swap_consent {
                env = env.with("consent", c);
            }
            env.with("terms", json!(g.terms))
        }
        Err(e) => {
            let needs = (e.exit == Exit::NeedsInput).then(|| e.fix.clone());
            let mut env = fail(e.exit, e.message, e.fix);
            if let Some(nodes) = e.detail {
                env = env.with("node_errors", nodes);
            }
            if let Some(action) = needs {
                env.needs_input = vec![
                    json!({"field": "generate.row", "kind": "dependency", "human_action": action}),
                ];
            }
            env.run_id = Some(run_id);
            env.plan_id = Some(plan.plan_id);
            env
        }
    }
}

#[cfg(test)]
mod song_tests {
    use super::*;

    #[test]
    fn duration_checks_the_read_bytes_after_source_replacement() {
        let Ok(ff) = crate::engine_ffmpeg::Ffmpeg::locate(false, false) else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("voice.wav");
        let write = |seconds| {
            assert!(std::process::Command::new(&ff.ffmpeg)
                .args([
                    "-v",
                    "error",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("sine=duration={seconds}:sample_rate=8000")
                ])
                .arg(&path)
                .status()
                .unwrap()
                .success());
        };
        write(31);
        let bytes = std::fs::read(&path).unwrap();
        write(1);
        assert!(check_voice_duration(&path, &std::fs::read(&path).unwrap(), 30).is_ok());
        assert!(check_voice_duration(&path, &bytes, 30).is_err());
    }

    fn row(prefix: Option<&str>) -> crate::generators::Generator {
        let text = include_str!("../../../registry/generators.toml");
        let mut g = crate::generators::parse(text)
            .unwrap()
            .into_iter()
            .find(|g| g.name == "acestep-xl-sft-self")
            .unwrap();
        g.caption_prefix = prefix.map(String::from);
        g
    }

    #[test]
    fn a_song_request_gets_words_guide_strength_and_the_caption_prefix() {
        // Inside the project (the test runs in the crate folder); a file outside it is refused.
        let d = tempfile::tempdir_in(".").unwrap();
        let lyr = d.path().join("song.txt");
        std::fs::write(&lyr, "[chorus]\nوايد اشتقت لك").unwrap();
        let out = tempfile::tempdir().unwrap();
        let far = out.path().join("song.txt");
        std::fs::write(&far, "x").unwrap();
        let bad = SongIn {
            lyrics: Some(far),
            ..Default::default()
        };
        assert!(song_input(&mut json!({}), &row(None), Some(&bad), None).is_err());
        let song = SongIn {
            lyrics: Some(lyr),
            strength: Some(0.5),
            bpm: Some(96),
        };
        let mut input = json!({"prompt": "Emirati Khaleeji song music, romantic, oud"});
        song_input(
            &mut input,
            &row(Some("house-style")),
            Some(&song),
            Some("data:audio/wav;base64,AA=="),
        )
        .unwrap();
        assert_eq!(
            input["prompt"],
            "house-style, Emirati Khaleeji song music, romantic, oud"
        );
        assert_eq!(input["lyrics"], "[chorus]\nوايد اشتقت لك");
        assert_eq!(input["guide_url"], "data:audio/wav;base64,AA==");
        assert_eq!(input["strength"], 0.5);
        assert_eq!(input["bpm"], 96);
        // A prompt that already starts with the prefix keeps one; a row with no prefix leaves the prompt.
        let mut again = json!({"prompt": "House-style, oud"});
        song_input(&mut again, &row(Some("house-style")), None, None).unwrap();
        assert_eq!(again["prompt"], "House-style, oud");
        let mut turbo = row(None);
        turbo.takes_guide = false;
        assert!(song_input(
            &mut json!({}),
            &turbo,
            None,
            Some("data:audio/wav;base64,AA==")
        )
        .is_err());
        let mut plain = json!({"prompt": "oud"});
        song_input(&mut plain, &row(None), None, None).unwrap();
        assert_eq!(plain, json!({"prompt": "oud"}));
        // Strength needs a guide and stays in 0.1 to 1.
        for (s, guide) in [(0.5, None), (1.5, Some("data:audio/wav;base64,AA=="))] {
            let bad = SongIn {
                strength: Some(s),
                ..Default::default()
            };
            assert!(song_input(&mut json!({}), &row(None), Some(&bad), guide).is_err());
        }
    }
}
