//! `scriptvox translate <file> --to <lang>`: the lines of a dub sheet or an SRT file in another language, each line on
//! its own times (`docs/specs/translate.md`). A text row translates; the code keeps the count, the order and the times,
//! and asks one more time for a part that came back with another count. Opt-in: needs a text row.

use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::text_rows;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Args {
    pub file: PathBuf,
    pub to: String,
    pub from: Option<String>,
    pub terms: Option<crate::say::Terms>,
    pub out: Option<PathBuf>,
    pub text_row: Option<String>,
    pub plan_only: bool,
    pub max_spend: Option<f64>,
    pub local_only: bool,
    /// A second pass per part: the model checks its own lines against the source and rewrites them.
    pub reflect: bool,
}

/// Lines in one call: a short answer that a small local model still gets right.
const PART: usize = 40;
/// The longest file: 25 parts.
const MAX_LINES: usize = 1000;
const MAX_TOKENS: u32 = 4096;
const SYSTEM: &str =
    "You translate the lines of subtitles and dubbing. Answer with one JSON object only, with no other words.";

fn usage(msg: impl Into<String>, fix: &str) -> Envelope {
    Envelope::fail("translate", Exit::Usage, msg.into(), Some(fix.into()))
}

/// One SRT cue: its number line and time line as they are, and its text.
#[derive(Debug, PartialEq)]
struct Cue {
    head: String,
    text: String,
}

/// SRT cues. A block is a number line, a time line with `-->`, then text lines. Other blocks are refused.
fn parse_srt(text: &str) -> Result<Vec<Cue>, String> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut out = Vec::new();
    for (i, block) in text
        .split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .enumerate()
    {
        let mut lines = block.trim_matches('\n').lines();
        let (Some(n), Some(t)) = (lines.next(), lines.next()) else {
            return Err(format!("cue {} has no time line", i + 1));
        };
        if !t.contains("-->") {
            return Err(format!("cue {} has no time line: {t}", i + 1));
        }
        out.push(Cue {
            head: format!("{n}\n{t}"),
            text: lines.collect::<Vec<_>>().join(" "),
        });
    }
    Ok(out)
}

fn to_srt(cues: &[Cue], texts: &[String]) -> String {
    cues.iter()
        .zip(texts)
        .map(|(c, t)| format!("{}\n{t}\n", c.head))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The file: its texts, and how to write it back with new texts.
enum Doc {
    Srt(Vec<Cue>),
    /// The whole JSON (a sheet `{"lines": [...]}` or a list), each line keeps its other fields.
    Sheet(Value),
}

pub(crate) fn read_lines(p: &Path) -> std::io::Result<String> {
    match p.to_str().filter(|s| s.starts_with('{')) {
        Some(s) => Ok(s.into()),
        None => std::fs::read_to_string(p),
    }
}

impl Doc {
    fn read(p: &Path) -> Result<Doc, String> {
        let text = read_lines(p).map_err(|e| format!("{}: {e}", p.display()))?;
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("srt")) {
            return parse_srt(&text).map(Doc::Srt);
        }
        let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?;
        let ok = Doc::lines(&v).is_some_and(|l| l.iter().all(|x| x["text"].is_string()));
        if !ok {
            return Err(format!(
                "{} is not a line sheet: a list of lines, each with a `text`",
                p.display()
            ));
        }
        Ok(Doc::Sheet(v))
    }

    fn lines(v: &Value) -> Option<&Vec<Value>> {
        v.get("lines").unwrap_or(v).as_array()
    }

    fn texts(&self) -> Vec<String> {
        match self {
            Doc::Srt(c) => c.iter().map(|c| c.text.clone()).collect(),
            Doc::Sheet(v) => Doc::lines(v)
                .map(|l| {
                    l.iter()
                        .map(|x| x["text"].as_str().unwrap_or("").to_string())
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    fn write(&self, texts: &[String], lang: &str) -> String {
        match self {
            Doc::Srt(c) => to_srt(c, texts),
            Doc::Sheet(v) => {
                let mut v = v.clone();
                let list = match v.get_mut("lines") {
                    Some(l) => l,
                    None => &mut v,
                };
                if let Some(l) = list.as_array_mut() {
                    for (x, t) in l.iter_mut().zip(texts) {
                        x["text"] = json!(t);
                        if x.get("lang").is_some() {
                            x["lang"] = json!(lang);
                        }
                    }
                }
                serde_json::to_string_pretty(&v).unwrap_or_default()
            }
        }
    }
}

/// `song.srt` to `song.ar.srt`, `lines.json` to `lines.ar.json`.
pub(crate) fn out_path(file: &Path, lang: &str) -> PathBuf {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let ext = file
        .extension()
        .map_or("json".into(), |e| e.to_string_lossy().into_owned());
    file.with_file_name(format!("{stem}.{lang}.{ext}"))
}

fn prompt(part: &[String], from: Option<&str>, to: &str, keep: &[String]) -> String {
    let from = from.map_or("their language".to_string(), |f| format!("language {f}"));
    let keep = if keep.is_empty() {
        String::new()
    } else {
        format!(
            "- Keep these words exactly as they are: {}.\n",
            keep.join(", ")
        )
    };
    format!(
        "Translate each line from {from} to language {to}.\n\
         - Line N of your answer is line N here: the same number of lines, in the same order. Never join or split lines.\n\
         - Each line is spoken in the same time as the original, so keep it about as short.\n\
         - Write natural spoken {to}, not word for word. Numbers stay numbers.\n\
         {keep}\
         Answer: {{\"lines\": [\"...\"]}} with exactly {} strings.\n\nLINES:\n{}",
        part.len(),
        serde_json::to_string_pretty(part).unwrap_or_default()
    )
}

/// The second pass (`--reflect`): each source line with its draft; the model answers the lines it would keep.
fn reflect_prompt(part: &[String], draft: &[String], to: &str, keep: &[String]) -> String {
    let pairs: Vec<Value> = part
        .iter()
        .zip(draft)
        .map(|(s, d)| json!({"source": s, "draft": d}))
        .collect();
    let keep = if keep.is_empty() {
        String::new()
    } else {
        format!(
            "- These words must stay exactly as they are: {}.\n",
            keep.join(", ")
        )
    };
    format!(
        "Check each draft translation into language {to} against its source line, then give the line you would keep.\n\
         - Fix any meaning that changed, any word left untranslated, and any line that sounds written, not spoken.\n\
         - Keep each line about as short as its source: it is spoken in the same time.\n\
         - Keep a good draft as it is.\n\
         {keep}\
         Answer: {{\"lines\": [\"...\"]}} with exactly {} strings, in the same order.\n\nPAIRS:\n{}",
        part.len(),
        serde_json::to_string_pretty(&pairs).unwrap_or_default()
    )
}

fn answer_lines(answer: &str, n: usize) -> Option<Vec<String>> {
    let v = text_rows::first_json(answer)?;
    let l: Vec<String> = v["lines"]
        .as_array()?
        .iter()
        .map(|x| x.as_str().map(|s| s.trim().to_string()))
        .collect::<Option<_>>()?;
    (l.len() == n && l.iter().all(|s| !s.is_empty())).then_some(l)
}

pub fn run(a: Args) -> Envelope {
    match go(a) {
        Ok(e) => e,
        Err(e) => *e,
    }
}

fn go(a: Args) -> Result<Envelope, Box<Envelope>> {
    let doc = Doc::read(&a.file).map_err(|e| {
        usage(
            e,
            "Give a dub line sheet (`scriptvox dub <video> --plan`) or an .srt file.",
        )
    })?;
    let texts = doc.texts();
    if texts.is_empty() || texts.len() > MAX_LINES {
        return Err(Box::new(usage(
            format!(
                "{} has {} lines; 1 to {MAX_LINES} are taken",
                a.file.display(),
                texts.len()
            ),
            "Split the file.",
        )));
    }
    let out = a.out.clone().unwrap_or_else(|| out_path(&a.file, &a.to));
    if out.exists() && !a.plan_only {
        return Err(Box::new(usage(
            format!(
                "{} exists; translate never writes over a file",
                out.display()
            ),
            "Give another --out, or move the file.",
        )));
    }
    let row = text_rows::pick("translate", a.text_row.as_deref())?;
    if a.local_only && !row.local() {
        return Err(Box::new(usage(
            format!(
                "{}: the text row {} is at {}.",
                crate::plan::LOCAL_ONLY_STOP,
                row.name,
                row.host()
            ),
            "Use a text row on this machine with --text-row, or run without --local-only.",
        )));
    }
    let keep: Vec<String> = a.terms.as_ref().map_or(vec![], |t| {
        let mut k: Vec<String> = t.terms.iter().chain(t.fix.values()).cloned().collect();
        k.sort();
        k.dedup();
        k
    });
    let parts: Vec<&[String]> = texts.chunks(PART).collect();
    let biggest = parts
        .iter()
        .map(|p| prompt(p, a.from.as_deref(), &a.to, &keep).len())
        .max()
        .unwrap_or(0);
    // Each part may be asked twice, and with --reflect twice more.
    let calls = parts.len() as u32 * if a.reflect { 4 } else { 2 };
    let in_chars = if a.reflect { biggest * 3 } else { biggest };
    let mut budget = text_rows::plan(
        "translate",
        row,
        json!({"file": a.file.to_str().filter(|s|s.starts_with('{')).map_or_else(||crate::store::hash_file(&a.file).unwrap_or_default(),|s|blake3::hash(s.as_bytes()).to_hex().to_string()), "to": a.to, "from": a.from, "keep": keep, "reflect": a.reflect}),
        calls,
        in_chars + SYSTEM.len(),
        MAX_TOKENS,
        a.max_spend,
        a.plan_only,
    )?;
    let mut done: Vec<String> = Vec::with_capacity(texts.len());
    // Lines the reflect pass changed, and parts where it gave a wrong count twice (the draft stays).
    let (mut changed, mut kept_draft) = (0usize, 0usize);
    // One question, asked a second time when the count is wrong.
    let ask_lines = |budget: &mut text_rows::Budget, ask: &str, n: usize| {
        for again in [false, true] {
            let q = if again {
                format!("{ask}\n\nYour last answer did not have exactly {n} lines. Answer again with the JSON object only.")
            } else {
                ask.to_string()
            };
            let answer = budget
                .chat(SYSTEM, &q, MAX_TOKENS)
                .map_err(|(exit, m, fix)| {
                    Box::new(Envelope::fail("translate", exit, m, Some(fix)))
                })?;
            if let Some(l) = answer_lines(&answer, n) {
                return Ok::<_, Box<Envelope>>(Some(l));
            }
        }
        Ok(None)
    };
    for (i, part) in parts.iter().enumerate() {
        let ask = prompt(part, a.from.as_deref(), &a.to, &keep);
        let got = ask_lines(&mut budget, &ask, part.len())?;
        let Some(lines) = got else {
            return Err(Box::new(Envelope::fail(
                "translate",
                Exit::ProviderRetryable,
                format!(
                    "the text row gave lines {} to {} back with another count, two times",
                    i * PART + 1,
                    i * PART + part.len()
                ),
                Some("Run it again, or use another --text-row.".into()),
            )));
        };
        let lines = if a.reflect {
            match ask_lines(
                &mut budget,
                &reflect_prompt(part, &lines, &a.to, &keep),
                part.len(),
            )? {
                // A rewrite that leaves more source words untranslated than its draft is worse: the draft
                // line stays (seen in a real run: the second pass put "Come early," back into an Arabic line).
                Some(better) => {
                    let picked: Vec<String> = better
                        .into_iter()
                        .zip(&lines)
                        .zip(part.iter())
                        .map(|((b, l), src)| {
                            if leftover(src, &b, &keep) > leftover(src, l, &keep) {
                                l.clone()
                            } else {
                                b
                            }
                        })
                        .collect();
                    changed += picked.iter().zip(&lines).filter(|(b, l)| b != l).count();
                    picked
                }
                None => {
                    kept_draft += 1;
                    lines
                }
            }
        } else {
            lines
        };
        done.extend(lines);
    }
    std::fs::write(&out, doc.write(&done, &a.to)).map_err(|e| {
        Envelope::fail(
            "translate",
            Exit::Error,
            format!("{}: {e}", out.display()),
            None,
        )
    })?;
    let mut env = Envelope::ok("translate")
        .with("file", json!(out.display().to_string()))
        .with("lines", json!(done.len()))
        .with("lang", json!(a.to));
    env.plan_id = Some(budget.plan_id.clone());
    env.metrics.insert("cost_usd".into(), json!(budget.spent));
    env.metrics.insert("calls".into(), json!(budget.calls));
    if a.reflect {
        env.metrics
            .insert("reflect_changed_lines".into(), json!(changed));
        if kept_draft > 0 {
            env.findings.push(json!({"gate": "reflect", "status": "warn",
                "detail": format!("the second pass gave another count in {kept_draft} parts, so their first lines stay"),
                "fix": "Read those lines, or run it again."}));
        }
    }
    // Gate `untranslated`: in a target with its own script (Arabic, Chinese...), a line that still carries 2 or
    // more words of its source line.
    let left: Vec<String> = texts
        .iter()
        .zip(&done)
        .enumerate()
        .filter(|(_, (src, line))| other_script(line) && leftover(src, line, &keep) >= 2)
        .map(|(i, _)| (i + 1).to_string())
        .collect();
    if !left.is_empty() {
        env.findings
            .push(json!({"gate": "untranslated", "status": "warn",
            "detail": format!("source words left in lines {}", left.join(", ")),
            "fix": "Read those lines and fix them by hand, or run it again."}));
    }
    crate::dub::check_terms(&mut env, &out, a.terms.as_ref());
    env.next = vec![if matches!(doc, Doc::Srt(_)) {
        format!(
            "scriptvox edit <video> --captions-file {} --plan",
            out.display()
        )
    } else {
        format!(
            "scriptvox dub <video> --lines {} --lang {} --plan",
            out.display(),
            a.to
        )
    }];
    Ok(env)
}

/// The prompt of `shorten`: each line too long for its time, with its most characters.
fn shorten_prompt(lines: &[(usize, String, usize)], to: &str, keep: &[String]) -> String {
    let list: Vec<Value> = lines
        .iter()
        .map(|(n, t, max)| json!({"line": n, "text": t, "max_chars": max}))
        .collect();
    let keep = if keep.is_empty() {
        String::new()
    } else {
        format!(
            "- Keep these words exactly as they are: {}.\n",
            keep.join(", ")
        )
    };
    format!(
        "Each line below, in language {to}, takes too long to say in its time. Write each line again, shorter.\n\
         - At most `max_chars` characters each. Keep the meaning; drop filler words first.\n\
         - Write natural spoken {to}. Numbers stay numbers.\n\
         {keep}\
         Answer: {{\"lines\": [\"...\"]}} with exactly {} strings, in the same order.\n\nLINES:\n{}",
        lines.len(),
        serde_json::to_string_pretty(&list).unwrap_or_default()
    )
}

/// `dub --to` (docs/specs/dub.md, "One step"): one more ask of the text row, for the lines of the translated sheet
/// `a.file` that the voice read too long. `budgets` are `line_budgets` of SVX_LINES_TOO_LONG (`line`, `budget_chars`).
/// It writes `a.out` with those lines cut and the others as they are, and never writes over a file. With `plan_only`
/// it answers its plan: one call, priced on this prompt.
pub fn shorten(a: Args, budgets: &[Value]) -> Envelope {
    let doc = match Doc::read(&a.file) {
        Ok(d) => d,
        Err(e) => return usage(e, "Give the translated sheet of `dub --to`."),
    };
    let mut texts = doc.texts();
    let over: Vec<(usize, String, usize)> = budgets
        .iter()
        .filter_map(|b| {
            let n = b["line"].as_u64()? as usize;
            Some((
                n,
                texts.get(n.checked_sub(1)?)?.clone(),
                b["budget_chars"].as_u64()? as usize,
            ))
        })
        .collect();
    if over.is_empty() || over.len() != budgets.len() || over.len() > PART {
        return usage(
            format!(
                "{} lines to cut; 1 to {PART} lines of the sheet are taken",
                budgets.len()
            ),
            "Cut the lines by hand, then run `dub --lines`.",
        );
    }
    let out = a.out.clone().unwrap_or_else(|| out_path(&a.file, "short"));
    if out.exists() && !a.plan_only {
        return usage(
            format!(
                "{} exists; translate never writes over a file",
                out.display()
            ),
            "Move the file.",
        );
    }
    let row = match text_rows::pick("translate", a.text_row.as_deref()) {
        Ok(r) => r,
        Err(e) => return *e,
    };
    if a.local_only && !row.local() {
        return usage(
            format!(
                "{}: the text row {} is at {}.",
                crate::plan::LOCAL_ONLY_STOP,
                row.name,
                row.host()
            ),
            "Use a text row on this machine with --text-row, or run without --local-only.",
        );
    }
    let keep: Vec<String> = a.terms.as_ref().map_or(vec![], |t| {
        let mut k: Vec<String> = t.terms.iter().chain(t.fix.values()).cloned().collect();
        k.sort();
        k.dedup();
        k
    });
    let ask = shorten_prompt(&over, &a.to, &keep);
    let mut budget = match text_rows::plan(
        "translate",
        row,
        json!({"shorten": crate::store::hash_file(&a.file).unwrap_or_default(), "to": a.to, "lines": budgets, "keep": keep}),
        1,
        ask.len() + SYSTEM.len(),
        MAX_TOKENS,
        a.max_spend,
        a.plan_only,
    ) {
        Ok(b) => b,
        Err(e) => return *e,
    };
    let answer = match budget.chat(SYSTEM, &ask, MAX_TOKENS) {
        Ok(t) => t,
        Err((exit, m, fix)) => return Envelope::fail("translate", exit, m, Some(fix)),
    };
    let Some(lines) = answer_lines(&answer, over.len()) else {
        let mut env = Envelope::fail(
            "translate",
            Exit::ProviderRetryable,
            format!(
                "the text row gave the {} lines to cut back with another count",
                over.len()
            ),
            Some("Cut the lines by hand, then run `dub --lines`.".into()),
        );
        env.metrics.insert("cost_usd".into(), json!(budget.spent));
        return env;
    };
    for ((n, _, _), l) in over.iter().zip(lines) {
        texts[n - 1] = l;
    }
    if let Err(e) = std::fs::write(&out, doc.write(&texts, &a.to)) {
        return Envelope::fail(
            "translate",
            Exit::Error,
            format!("{}: {e}", out.display()),
            None,
        );
    }
    let mut env = Envelope::ok("translate")
        .with("file", json!(out.display().to_string()))
        .with(
            "shortened",
            json!(over.iter().map(|o| o.0).collect::<Vec<_>>()),
        );
    env.plan_id = Some(budget.plan_id.clone());
    env.metrics.insert("cost_usd".into(), json!(budget.spent));
    env.metrics.insert("calls".into(), json!(budget.calls));
    env
}

/// Words of 3 or more letters of the source line that the new line still has as they are (terms to keep do not count).
fn leftover(src: &str, line: &str, keep: &[String]) -> usize {
    let words = |t: &str| -> Vec<String> {
        t.split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= 3 && w.chars().all(char::is_alphabetic))
            .map(str::to_lowercase)
            .collect()
    };
    let kept: Vec<String> = keep.iter().flat_map(|k| words(k)).collect();
    let have = words(line);
    words(src)
        .into_iter()
        .filter(|w| !kept.contains(w) && have.contains(w))
        .count()
}

/// The line is mostly in a script other than Latin.
fn other_script(line: &str) -> bool {
    let (latin, other) = line
        .chars()
        .filter(|c| c.is_alphabetic())
        .fold(
            (0, 0),
            |(l, o), c| if c.is_ascii() { (l + 1, o) } else { (l, o + 1) },
        );
    other > latin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_cues_keep_their_heads_and_take_new_text() {
        let s = "\u{feff}1\r\n00:00:01,000 --> 00:00:02,500\r\nHello\r\nthere\r\n\r\n2\r\n00:00:03,000 --> 00:00:04,000\r\nBye\r\n";
        let c = parse_srt(s).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].text, "Hello there");
        let back = to_srt(&c, &["مرحبا".into(), "وداعا".into()]);
        assert_eq!(
            back,
            "1\n00:00:01,000 --> 00:00:02,500\nمرحبا\n\n2\n00:00:03,000 --> 00:00:04,000\nوداعا\n"
        );
        assert!(parse_srt("1\nno time\nx").is_err());
    }

    #[test]
    fn a_sheet_keeps_times_and_fields() {
        let v = json!({"lines": [{"start": 1.0, "end": 2.0, "text": "hi", "speaker": "S1"}], "note": "x"});
        let d = Doc::Sheet(v);
        assert_eq!(d.texts(), vec!["hi"]);
        let w: Value = serde_json::from_str(&d.write(&["مرحبا".into()], "ar")).unwrap();
        assert_eq!(
            w["lines"][0],
            json!({"start": 1.0, "end": 2.0, "text": "مرحبا", "speaker": "S1"})
        );
        assert_eq!(w["note"], "x");
    }

    #[test]
    fn source_words_left_in_a_line_are_counted() {
        let src = "\"Come early,\" says the old trader, \"the best fish goes first.\"";
        let bad = "\"Come early,\" يقول التاجر، \"الأسماك الأفضل تُباع أولاً.\"";
        let good = "\"تعال مبكرًا\"، يقول التاجر العجوز.";
        assert_eq!((leftover(src, bad, &[]), leftover(src, good, &[])), (2, 0));
        assert!(other_script(bad) && !other_script(src));
        let keep = vec!["Come early".to_string()];
        assert_eq!(leftover(src, bad, &keep), 0);
    }

    #[test]
    fn an_answer_with_another_count_is_refused() {
        assert_eq!(
            answer_lines(r#"{"lines": ["a", "b"]}"#, 2),
            Some(vec!["a".into(), "b".into()])
        );
        assert_eq!(answer_lines(r#"{"lines": ["a"]}"#, 2), None);
        assert_eq!(answer_lines(r#"{"lines": ["a", ""]}"#, 2), None);
        assert_eq!(
            out_path(Path::new("x/talk.srt"), "ar"),
            Path::new("x/talk.ar.srt")
        );
    }
}
