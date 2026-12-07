//! `scriptvox dub <video> --to <lang>`: the sheet (speech to text), the translation (a text row) and the dub
//! (`--lines`) as one command with one plan and one approval (`docs/specs/dub.md`, "One step").
//!
//! The plan prices each part before anything paid runs: the speech to text exactly (the row and the audio are known),
//! the text calls and the voice as upper limits. At run time each step makes its own plan again; a step that comes
//! out above its part of the approved plan stops with exit 4, and nothing of that step is sent.

use crate::envelope::Envelope;
use crate::exit::Exit;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Args<'a> {
    pub input: &'a Path,
    pub to: &'a str,
    /// The source's language: a hint to speech to text and to the text row.
    pub from: Option<&'a str>,
    pub terms: Option<&'a crate::say::Terms>,
    pub text_row: Option<&'a str>,
    pub speakers: bool,
    pub lipsync: bool,
    pub plan_only: bool,
    pub max_spend: Option<f64>,
    pub local_only: bool,
    pub use_system: bool,
}

/// The voice part of the plan is the dub of the source lines times this: a translation can run longer than its
/// source. ponytail: one fixed margin; a step above it stops and says so.
const VOICE_MARGIN: f64 = 1.5;
/// The shorten ask in the translate part of the plan, counted as this many of the largest translate calls.
const SHORTEN_CALLS: f64 = 2.0;

fn cost(e: &Envelope) -> f64 {
    e.metrics
        .get("cost_usd")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

fn as_dub(mut e: Envelope) -> Box<Envelope> {
    e.command = "dub".into();
    Box::new(e)
}

/// `brief` writes the dub brief for a line file (the flags of `dub --lines`); `make` runs `make` on a brief: plan only
/// or not, with an approval.
pub fn run(
    a: &Args,
    brief: &dyn Fn(&Path) -> Result<PathBuf, Box<Envelope>>,
    make: &dyn Fn(PathBuf, bool, Option<String>) -> Envelope,
) -> Envelope {
    // The steps set their own ids; the answer is read against the person's own `--approve` again.
    let asked = crate::plan::approved().map(String::from);
    let env = match go(a, brief, make) {
        Ok(e) | Err(e) => *e,
    };
    crate::plan::set_approve(asked);
    env
}

fn go(
    a: &Args,
    brief: &dyn Fn(&Path) -> Result<PathBuf, Box<Envelope>>,
    make: &dyn Fn(PathBuf, bool, Option<String>) -> Envelope,
) -> Result<Box<Envelope>, Box<Envelope>> {
    let ff = crate::engine_ffmpeg::Ffmpeg::locate(a.use_system, true)
        .map_err(|e| Box::new(crate::engine_ffmpeg::locate_failure("dub", e)))?;
    if !a.input.is_file() || !ff.has_stream(a.input, "audio") {
        return Err(Box::new(Envelope::fail(
            "dub",
            Exit::Usage,
            format!("{} is not a video with sound", a.input.display()),
            Some("Give a video file with speech in it.".into()),
        )));
    }
    let total = ff.duration(a.input).unwrap_or(0.0);
    let (speech_row, speech_id, speech_cost) =
        crate::analyze::speech_plan(&ff, a.input, a.speakers).map_err(|e| as_dub(*e))?;
    let sheet_file =
        Path::new(".scriptvox/dub").join(format!("{}-lines.json", crate::dub::stem(a.input)));
    let translated = crate::translate::out_path(&sheet_file, a.to);
    let sheet = || {
        let e = crate::dub::sheet(a.input, a.from, a.terms, a.speakers, a.use_system, false);
        if e.ok {
            Ok(())
        } else {
            Err(Box::new(e))
        }
    };
    // A free speech row: the sheet now, as `dub --plan` does, so the text and the voice are priced on the real lines.
    // A paid one runs only after the approval: the plan prices a stand-in of fast speech over the whole video.
    let known = speech_cost <= 0.0;
    let priced_on = if known {
        sheet()?;
        sheet_file.clone()
    } else {
        stand_in(a.input, total)?
    };
    let reuse = known && same_lines(&sheet_file, &translated)?;
    let translate = |file: &Path, plan_only: bool| {
        crate::translate::run(crate::translate::Args {
            file: file.to_path_buf(),
            to: a.to.to_string(),
            from: a.from.map(String::from),
            terms: a.terms.cloned(),
            out: Some(translated.clone()),
            text_row: a.text_row.map(String::from),
            plan_only,
            max_spend: a.max_spend,
            local_only: a.local_only,
            reflect: false,
        })
    };
    let (text_cost, text_unknown, text_id) = if reuse {
        (0.0, false, Value::Null)
    } else {
        let p = translate(&priced_on, true);
        if !p.ok {
            return Err(as_dub(p));
        }
        // A possible extra call: the lines the voice reads too long, asked once to be shorter (`shorten`), priced at
        // two of the largest translate calls. ponytail: a fixed margin; a shorten above it stops with exit 4.
        let calls = p.extra["plan"]["calls_at_most"]
            .as_f64()
            .unwrap_or(1.0)
            .max(1.0);
        (
            cost(&p) * (1.0 + SHORTEN_CALLS / calls),
            p.extra.get("price").is_some_and(Value::is_string),
            json!(p.plan_id),
        )
    };
    let voice = make(brief(&priced_on)?, true, None);
    if !voice.ok {
        return Err(as_dub(voice));
    }
    let voice_cost = cost(&voice) * VOICE_MARGIN;
    let all = speech_cost + text_cost + voice_cost;
    let id = crate::plan::plan_id(&json!({
        "command": "dub-to", "video": crate::store::hash_file(a.input).unwrap_or_default(), "to": a.to,
        "speech": speech_id, "text": text_id, "text_cost": text_cost, "voice": voice.plan_id, "voice_cost": voice_cost,
    }));
    let stages = json!([
        {"stage": "speech", "row": speech_row, "cost_usd": speech_cost, "cost_is": "exact"},
        {"stage": "translate", "cost_usd": text_cost, "reused": reuse,
         "cost_is": if text_unknown { "not known: the text row is on a network service and has no price" } else { "an upper limit, with one more ask to shorten lines the voice reads too long" }},
        {"stage": "voice", "cost_usd": voice_cost, "cost_is": format!("an upper limit: the dub of the {} lines times {VOICE_MARGIN}",
            if known { "source" } else { "stand-in" })},
    ]);
    let needs = all > 0.0 || text_unknown;
    let again = format!(
        "scriptvox dub {} --to {} --approve {id}",
        a.input.display(),
        a.to
    );
    if a.plan_only {
        let mut env = Envelope::ok("dub").with("stages", stages);
        env.plan_id = Some(id.clone());
        env.metrics.insert("cost_usd".into(), json!(all));
        if known {
            env.artifacts
                .insert("lines".into(), json!(sheet_file.display().to_string()));
        }
        env.next = vec![if needs {
            again
        } else {
            "Run the same command without --plan.".into()
        }];
        return Ok(Box::new(env));
    }
    if let Some(env) = crate::plan::over_cap("dub", &id, all, a.max_spend, vec![]) {
        return Err(Box::new(env.with("stages", stages)));
    }
    if needs && crate::plan::approved() != Some(id.as_str()) {
        let mut env = crate::plan::approval_fail(
            "dub",
            format!("approval needed: speech to text, translation and voice together cost at most ${all:.2}. Nothing was sent. plan_id {id}"),
        );
        env.metrics.insert("cost_usd".into(), json!(all));
        return Err(Box::new(env.with("stages", stages)));
    }
    // Approved as a whole: each step runs on its own plan id, held to its part.
    let over = |what: &str, got: f64, part: f64, fix: String| {
        (got > part + 1e-9).then(|| {
            let mut e = Envelope::fail(
                "dub",
                Exit::ApprovalNeeded,
                format!("the {what} costs ${got:.4}, more than its ${part:.4} in the approved plan. Nothing of it was sent"),
                Some(fix),
            );
            e.status = "approval_needed";
            e.artifacts
                .insert("lines".into(), json!(sheet_file.display().to_string()));
            Box::new(e)
        })
    };
    crate::plan::set_approve(Some(speech_id));
    if !known {
        sheet()?;
    }
    let mut kept: Vec<Value> = vec![];
    let mut text_spent = 0.0;
    let reused = reuse || (!known && same_lines(&sheet_file, &translated)?);
    if !reused {
        let p = translate(&sheet_file, true);
        if !p.ok {
            return Err(as_dub(p));
        }
        if let Some(e) = over(
            "translation",
            cost(&p),
            text_cost,
            format!(
                "Run `scriptvox translate {} --to {}` with its own approval, then `scriptvox dub {} --lines {}`.",
                sheet_file.display(),
                a.to,
                a.input.display(),
                translated.display()
            ),
        ) {
            return Err(e);
        }
        crate::plan::set_approve(p.plan_id.clone());
        let t = translate(&sheet_file, false);
        if !t.ok {
            let mut t = t;
            t.artifacts
                .insert("lines".into(), json!(sheet_file.display().to_string()));
            return Err(as_dub(t));
        }
        // `dub` checks the terms again on the lines it voices.
        text_spent = cost(&t);
        kept = t
            .findings
            .into_iter()
            .filter(|f| f["gate"] != "terms")
            .collect();
    }
    let files = |e: &mut Envelope| {
        for (k, f) in [("lines", &sheet_file), ("translated", &translated)] {
            e.artifacts.insert(k.into(), json!(f.display().to_string()));
        }
    };
    let b = brief(&translated)?;
    let p = make(b.clone(), true, None);
    if !p.ok {
        let mut p = p;
        files(&mut p);
        return Err(as_dub(p));
    }
    if let Some(mut e) = over(
        "voice",
        cost(&p),
        voice_cost,
        format!(
            "Run `scriptvox dub {} --lines {} --lang {} --plan` and approve that plan.",
            a.input.display(),
            translated.display(),
            a.to
        ),
    ) {
        files(&mut e);
        return Err(e);
    }
    crate::plan::set_approve(p.plan_id.clone());
    let mut env = make(b, false, p.plan_id.clone());
    let mut voice_spent = 0.0;
    // Lines the voice read too long: the text row cuts exactly those to their budgets, once, and the dub runs again.
    // The first translation stays as `<name>.long.json`; the translated file is the cut one, so a rerun takes it.
    let too_long = |e: &Envelope| {
        e.error
            .as_ref()
            .is_some_and(|x| x.code == "SVX_LINES_TOO_LONG")
    };
    if too_long(&env) {
        let budgets: Vec<Value> = env
            .extra
            .get("line_budgets")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let long = translated.with_extension("long.json");
        let shorten = |plan_only: bool| {
            crate::translate::shorten(
                crate::translate::Args {
                    file: long.clone(),
                    to: a.to.to_string(),
                    from: a.from.map(String::from),
                    terms: a.terms.cloned(),
                    out: Some(translated.clone()),
                    text_row: a.text_row.map(String::from),
                    plan_only,
                    max_spend: a.max_spend,
                    local_only: a.local_only,
                    reflect: false,
                },
                &budgets,
            )
        };
        if let Err(e) = std::fs::rename(&translated, &long) {
            return Err(Box::new(Envelope::fail(
                "dub",
                Exit::Error,
                format!("{}: {e}", translated.display()),
                None,
            )));
        }
        let back = |e: Envelope| {
            // Nothing was cut: the translated file is the first one again.
            let _ = std::fs::rename(&long, &translated);
            let mut e = as_dub(e);
            files(&mut e);
            e
        };
        let s = shorten(true);
        if !s.ok {
            return Err(back(s));
        }
        if let Some(e) = over("shortening", cost(&s), text_cost - text_spent, format!("Cut the lines in `line_budgets` of {} by hand, then run `scriptvox dub {} --lines {} --lang {}`.", translated.display(), a.input.display(), translated.display(), a.to)) {
            return Err(back(*e));
        }
        crate::plan::set_approve(s.plan_id.clone());
        let s = shorten(false);
        if !s.ok {
            return Err(back(s));
        }
        text_spent += cost(&s);
        voice_spent += cost(&env);
        let b = brief(&translated)?;
        let p = make(b.clone(), true, None);
        if !p.ok {
            let mut p = p;
            files(&mut p);
            return Err(as_dub(p));
        }
        if let Some(mut e) = over(
            "voice",
            voice_spent + cost(&p),
            voice_cost,
            format!(
                "Run `scriptvox dub {} --lines {} --lang {} --plan` and approve that plan.",
                a.input.display(),
                translated.display(),
                a.to
            ),
        ) {
            files(&mut e);
            return Err(e);
        }
        crate::plan::set_approve(p.plan_id.clone());
        env = make(b, false, p.plan_id.clone());
        env.metrics.insert(
            "shortened_lines".into(),
            s.extra.get("shortened").cloned().unwrap_or_default(),
        );
        if too_long(&env) {
            env.command = "dub".into();
            files(&mut env);
            env.artifacts
                .insert("translated_long".into(), json!(long.display().to_string()));
            return Err(Box::new(env));
        }
    }
    crate::dub::check_terms(&mut env, &translated, a.terms);
    let mut env = crate::dub::finish(env, a.input, a.lipsync, a.use_system);
    env.findings.splice(0..0, kept);
    files(&mut env);
    env.plan_id = Some(id);
    env.metrics
        .insert("translated_reused".into(), json!(reused));
    // The three parts: the speech at its plan price (a rerun reads the same job, and counts it again), the text calls
    // as spent, and the dub.
    let voice_spent = voice_spent + cost(&env);
    for (k, v) in [
        ("speech_cost_usd", speech_cost),
        ("text_cost_usd", text_spent),
        ("voice_cost_usd", voice_spent),
        ("cost_usd", speech_cost + text_spent + voice_spent),
    ] {
        env.metrics.insert(k.into(), json!(v));
    }
    if env.ok {
        env.next = vec![format!(
            "To fix a line: change its `text` in {}, then scriptvox dub {} --lines {} --lang {}",
            translated.display(),
            a.input.display(),
            translated.display(),
            a.to
        )];
    }
    Ok(Box::new(env))
}

/// The lines of fast speech (20 characters a second, a line each 2 s) over the whole video: what the plan prices when
/// the real lines come only after a paid speech to text.
fn stand_in(input: &Path, total: f64) -> Result<PathBuf, Box<Envelope>> {
    let n = (total / 2.0).floor().max(1.0) as usize;
    let lines: Vec<Value> = (0..n)
        .map(|i| {
            let s = i as f64 * 2.0;
            json!({"start": s, "end": (s + 2.0).min(total), "text": "word ".repeat(8).trim_end()})
        })
        .collect();
    let file =
        Path::new(".scriptvox/dub").join(format!("{}-stand-in.json", crate::dub::stem(input)));
    std::fs::create_dir_all(".scriptvox/dub")
        .and_then(|()| std::fs::write(&file, json!({"lines": lines}).to_string()))
        .map_err(|e| {
            Box::new(Envelope::fail(
                "dub",
                Exit::Error,
                e.to_string(),
                Some("Check the folder is writable.".into()),
            ))
        })?;
    Ok(file)
}

/// An earlier translation of this sheet is used again: same count, same starts. One that does not match is never
/// written over (`translate` never does).
fn same_lines(sheet: &Path, translated: &Path) -> Result<bool, Box<Envelope>> {
    if !translated.is_file() {
        return Ok(false);
    }
    let starts = |p: &Path| -> Option<Vec<f64>> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
        v.get("lines")
            .unwrap_or(&v)
            .as_array()?
            .iter()
            .map(|l| l["start"].as_f64())
            .collect()
    };
    match (starts(sheet), starts(translated)) {
        (Some(a), Some(b)) if a == b => Ok(true),
        _ => Err(Box::new(Envelope::fail(
            "dub",
            Exit::Usage,
            format!(
                "{} is there and its lines are not those of the new sheet {}",
                translated.display(),
                sheet.display()
            ),
            Some("Move that file, or dub it with --lines.".into()),
        ))),
    }
}
