//! `scriptvox lyrics` (`docs/specs/lyrics.md`): song words for a music row, Trend Suite stage 1. A text row writes
//! the words (a `--style` file adds the rules of a dialect) in the song plan of stage 2 (verse, pre-chorus, chorus 3 or more times, a bridge before the last
//! chorus); the code checks the plan, a short hook line, one chorus text, one rhyme letter and one meter per
//! section. Meter and rhyme come from PyArud (MIT) in the worker, on the vocalised copy of each line.
//! `--check <file>` checks words that exist. Off by default: nothing else calls it.
use crate::envelope::Envelope;
use crate::exit::Exit;
use crate::text_rows;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;

/// The first chorus line, the hook: at most this many words.
pub const MAX_HOOK_WORDS: usize = 6;
/// Words sung before the first chorus. At about 1.5 sung words a second after an 8 s intro, this puts the hook
/// inside the first 30 s. ponytail: one rate for every tempo; measure it on takes with `analyze --song`.
pub const MAX_WORDS_BEFORE_CHORUS: usize = 32;
pub const MIN_CHORUSES: usize = 3;
/// Share of the lines of a section that must end on the section's rhyme letter, or scan in its meter.
pub const MIN_SHARE: f64 = 0.75;
/// PyArud score under this is not a scan.
pub const MIN_METER_SCORE: f64 = 0.7;
const MAX_CALLS: u32 = 3;
const MAX_TOKENS: u32 = 3000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Line {
    /// The words as they are sung, in Gulf spelling.
    pub text: String,
    /// The same words with their short vowels, as sung. Used only for the meter and rhyme check.
    #[serde(default)]
    pub scan: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    pub tag: String,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Song {
    #[serde(default)]
    pub title: String,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Rule {
    pub rule: &'static str,
    pub pass: bool,
    pub detail: String,
}

fn words(s: &str) -> usize {
    s.split_whitespace().count()
}

/// The last Arabic letter of a line, short vowels and marks left out: a plain-text rhyme letter.
fn last_letter(s: &str) -> Option<char> {
    s.chars()
        .rev()
        .find(|c| ('\u{0621}'..='\u{064A}').contains(c) || matches!(c, 'گ' | 'چ' | 'ڤ' | 'ی' | 'ک'))
}

/// The letters of a line with its short vowels, sukun, shadda, dagger alif and tatweel left out, and no spaces.
fn bare(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !('\u{064B}'..='\u{065F}').contains(c)
                && !matches!(c, '\u{0670}' | '\u{0640}')
                && !c.is_whitespace()
        })
        .collect()
}

/// The words in the text a music row takes: `[verse]` lines, a blank line between sections.
pub fn to_text(s: &Song) -> String {
    s.sections
        .iter()
        .map(|sec| {
            let body: Vec<&str> = sec.lines.iter().map(|l| l.text.as_str()).collect();
            format!("[{}]\n{}", sec.tag, body.join("\n"))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Reads `[tag]` text (a music row's format). It has no vocalised copy: meter is not checked.
pub fn from_text(t: &str) -> Song {
    let mut sections: Vec<Section> = vec![];
    for line in t.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(tag) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push(Section {
                tag: tag.trim().to_lowercase(),
                lines: vec![],
            });
        } else {
            if sections.is_empty() {
                sections.push(Section {
                    tag: "verse".into(),
                    lines: vec![],
                });
            }
            sections.last_mut().unwrap().lines.push(Line {
                text: line.into(),
                scan: String::new(),
            });
        }
    }
    Song {
        title: String::new(),
        sections,
    }
}

/// The Gulf sound of ق: Emirati singers say "g" (galb, not qalb). Off by default; takes decide it, by ear.
/// ponytail: every ق; a word list of the ones sung as q (Qur'an, Quds) when a test shows the need.
pub fn gulf_g(t: &str) -> String {
    t.replace('ق', "گ")
}

/// The plan and the words, with no meter: the rules that need no worker.
pub fn plan_rules(s: &Song) -> Vec<Rule> {
    let tags: Vec<&str> = s.sections.iter().map(|x| x.tag.as_str()).collect();
    let choruses: Vec<&Section> = s.sections.iter().filter(|x| x.tag == "chorus").collect();
    let first = tags.iter().position(|t| *t == "chorus");
    let last = tags.iter().rposition(|t| *t == "chorus");
    let text_of = |x: &Section| {
        x.lines
            .iter()
            .map(|l| l.text.trim())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let hook = choruses
        .first()
        .and_then(|c| c.lines.first())
        .map(|l| l.text.clone())
        .unwrap_or_default();
    let before: usize = first.map_or(0, |f| {
        s.sections[..f]
            .iter()
            .flat_map(|x| &x.lines)
            .map(|l| words(&l.text))
            .sum()
    });
    // A vocalised copy must be the sung line: a meter check on other words proves nothing.
    let off: Vec<String> = s
        .sections
        .iter()
        .flat_map(|x| &x.lines)
        .filter(|l| !l.scan.trim().is_empty() && bare(&l.scan) != bare(&l.text))
        .map(|l| l.text.clone())
        .collect();
    vec![
        Rule {
            rule: "chorus_repeats",
            pass: choruses.len() >= MIN_CHORUSES,
            detail: format!("{} choruses, 3 or more", choruses.len()),
        },
        Rule {
            rule: "chorus_same",
            pass: !choruses.is_empty()
                && choruses.iter().all(|c| text_of(c) == text_of(choruses[0])),
            detail: "every chorus has the same words, so people learn it".into(),
        },
        Rule {
            rule: "hook_short",
            pass: (1..=MAX_HOOK_WORDS).contains(&words(&hook)),
            detail: format!(
                "first chorus line has {} words, at most {MAX_HOOK_WORDS}: \"{hook}\"",
                words(&hook)
            ),
        },
        Rule {
            rule: "hook_early",
            pass: first.is_some() && before <= MAX_WORDS_BEFORE_CHORUS,
            detail: format!(
                "{before} words before the first chorus, at most {MAX_WORDS_BEFORE_CHORUS}"
            ),
        },
        Rule {
            rule: "pre_chorus",
            pass: first.is_some_and(|f| f > 0 && tags[f - 1] == "pre-chorus"),
            detail: "a [pre-chorus] comes before the first chorus (the build)".into(),
        },
        Rule {
            rule: "lift_before_last",
            pass: last.is_some_and(|l| l > 0 && tags[l - 1] == "bridge"),
            detail: "a [bridge] comes before the last chorus (the lift)".into(),
        },
        Rule {
            rule: "scan_matches",
            pass: off.is_empty(),
            detail: if off.is_empty() {
                "each vocalised copy has the letters of its line".into()
            } else {
                format!(
                    "the vocalised copy has other letters than: {}",
                    off.join(" / ")
                )
            },
        },
    ]
}

/// One rhyme letter per section: PyArud's rawi of each verse when the section was scanned, else the last letter of
/// each plain line.
/// `rawi` has one entry per line (None: not known).
pub fn rhyme_rule(s: &Song, rawi: &[Vec<Option<char>>]) -> Rule {
    let mut bad = vec![];
    for (i, sec) in s
        .sections
        .iter()
        .enumerate()
        .filter(|(_, x)| x.lines.len() >= 2)
    {
        // With PyArud's rhyme letter (one per verse, a pair of lines) only those count: the plain last letter of
        // a first half is not a rhyme (زِينِي rhymes on ن, its last letter is ي).
        let known: Vec<char> = rawi
            .get(i)
            .map(|r| r.iter().flatten().copied().collect())
            .unwrap_or_default();
        let letters: Vec<char> = if known.is_empty() {
            sec.lines
                .iter()
                .filter_map(|l| last_letter(&l.text))
                .collect()
        } else {
            known
        };
        let top = letters
            .iter()
            .map(|c| letters.iter().filter(|x| *x == c).count())
            .max()
            .unwrap_or(0);
        if (top as f64) < MIN_SHARE * letters.len() as f64 {
            bad.push(format!("{} {}", sec.tag, i + 1));
        }
    }
    Rule {
        rule: "rhyme",
        pass: bad.is_empty(),
        detail: if bad.is_empty() {
            "one rhyme letter in each section".into()
        } else {
            format!("mixed rhyme letters in: {}", bad.join(", "))
        },
    }
}

/// One meter per section. `verses[i]` is PyArud's (meter, score) for each pair of lines of section `i`.
pub fn meter_rule(s: &Song, verses: &[Vec<(String, f64)>]) -> Rule {
    let mut bad = vec![];
    for (i, v) in verses.iter().enumerate().filter(|(_, v)| !v.is_empty()) {
        let good: Vec<&str> = v
            .iter()
            .filter(|x| x.1 >= MIN_METER_SCORE)
            .map(|x| x.0.as_str())
            .collect();
        let top = good
            .iter()
            .map(|m| good.iter().filter(|x| *x == m).count())
            .max()
            .unwrap_or(0);
        if (top as f64) < MIN_SHARE * v.len() as f64 {
            bad.push(format!("{} {}", s.sections[i].tag, i + 1));
        }
    }
    Rule {
        rule: "meter",
        pass: bad.is_empty(),
        detail: if bad.is_empty() {
            "one meter in each section".into()
        } else {
            format!("no one meter in: {}", bad.join(", "))
        },
    }
}

/// Meter and rhyme letters from the worker, for the sections whose lines all have a vocalised copy.
/// Returns (meter per verse per section, rawi per line per section). None: no line has a vocalised copy.
/// Per section: PyArud's (meter, score) per verse, and the rhyme letter per line (None: not known).
type Scan = (Vec<Vec<(String, f64)>>, Vec<Vec<Option<char>>>);

fn scan(s: &Song) -> Result<Option<Scan>, String> {
    let pairs: Vec<Vec<[String; 2]>> = s
        .sections
        .iter()
        .map(|sec| {
            if sec.lines.iter().any(|l| l.scan.trim().is_empty()) {
                return vec![];
            }
            sec.lines
                .chunks(2)
                .filter(|c| c.len() == 2)
                .map(|c| [c[0].scan.clone(), c[1].scan.clone()])
                .collect()
        })
        .collect();
    let flat: Vec<&[String; 2]> = pairs.iter().flatten().collect();
    if flat.is_empty() {
        return Ok(None);
    }
    let dir = crate::provision::worker_dir()?;
    crate::provision::prepare_worker(&dir, &|m| eprintln!("scriptvox: {m}"))?;
    let mut w = crate::rpc::Worker::spawn(crate::provision::worker_command(&dir)?)
        .map_err(|e| e.message)?;
    w.hello(true).map_err(|e| e.message)?;
    let r = w
        .request(
            "tool.call",
            json!({"tool": "lyrics.meter", "input": {"verses": flat}}),
            |_| {},
        )
        .map_err(|e| e.message);
    w.shutdown();
    let r = r?;
    let got = r["verses"].as_array().cloned().unwrap_or_default();
    let mut it = got.iter();
    let mut meters = vec![];
    let mut rawi = vec![];
    for (sec, p) in s.sections.iter().zip(&pairs) {
        let mut m = vec![];
        let mut ra = vec![None; sec.lines.len()];
        for k in 0..p.len() {
            let v = it.next().cloned().unwrap_or_default();
            m.push((
                v["meter"].as_str().unwrap_or("").to_string(),
                v["score"].as_f64().unwrap_or(0.0),
            ));
            // The rawi is the rhyme letter of the verse, so of its second line.
            ra[2 * k + 1] = v["rawi"].as_str().and_then(|x| x.chars().next());
        }
        meters.push(m);
        rawi.push(ra);
    }
    Ok(Some((meters, rawi)))
}

/// All rules over a song. The note says when the meter was not checked.
pub fn check(s: &Song) -> Result<(Vec<Rule>, Option<&'static str>), String> {
    let mut rules = plan_rules(s);
    match scan(s)? {
        Some((meters, rawi)) => {
            rules.push(rhyme_rule(s, &rawi));
            rules.push(meter_rule(s, &meters));
            Ok((rules, None))
        }
        None => {
            rules.push(rhyme_rule(s, &[]));
            Ok((
                rules,
                Some("meter not checked: no line has a vocalised copy (`scan`)"),
            ))
        }
    }
}

pub struct Args {
    pub about: Option<String>,
    pub check: Option<PathBuf>,
    pub mood: String,
    /// Language of the words; the meter check reads Arabic.
    pub lang: String,
    /// A text file of more rules for the writer: a dialect, a form, words to use.
    pub style: Option<PathBuf>,
    pub out: Option<PathBuf>,
    pub gulf_g: bool,
    pub text_row: Option<String>,
    pub plan_only: bool,
    pub max_spend: Option<f64>,
}

fn usage(msg: impl Into<String>, fix: &str) -> Envelope {
    Envelope::fail("lyrics", Exit::Usage, msg.into(), Some(fix.into()))
}

const SYSTEM: &str =
    "You write the words of a song. Answer with one JSON object only, with no other words.";

/// The rules every song gets. A `--style` file adds the rules of a dialect or a form (its lines go first).
fn prompt(about: &str, mood: &str, lang: &str, style: &str) -> String {
    let style = if style.trim().is_empty() {
        String::new()
    } else {
        format!("{}\n", style.trim())
    };
    format!(
        "Write a song about: {about}. Mood: {mood}. Language: {lang}.\n\
Rules:\n\
{style}\
- Sections in this order: verse, pre-chorus, chorus, verse, pre-chorus, chorus, bridge, chorus. Tags are lower case.\n\
- The chorus has 4 to 6 lines and is the same words every time. Its first line is the hook: at most {MAX_HOOK_WORDS} words, easy to sing back.\n\
- Verse and pre-chorus together have at most {MAX_WORDS_BEFORE_CHORUS} words before the first chorus.\n\
- Each section has an even number of lines. Each pair of lines has the same meter as the other pairs of its section, and the lines of a section end on one rhyme letter.\n\
- For each line give `text` (the words as sung, no short vowels) and `scan` (the same words with full short vowels and sukun, as they are sung).\n\
JSON: {{\"title\": \"...\", \"sections\": [{{\"tag\": \"verse\", \"lines\": [{{\"text\": \"...\", \"scan\": \"...\"}}]}}]}}"
    )
}

pub fn run(a: Args) -> Envelope {
    let (song, report_only) = match (&a.check, &a.about) {
        (Some(p), None) => {
            let Ok(t) = std::fs::read_to_string(p) else {
                return usage(
                    format!("cannot read {}", p.display()),
                    "Give a lyrics file: JSON from `scriptvox lyrics` or [verse] text.",
                );
            };
            let s = match serde_json::from_str::<Song>(&t) {
                Ok(s) => s,
                Err(_) => from_text(&t),
            };
            (s, true)
        }
        (None, Some(about)) if !about.trim().is_empty() => match write(&a, about) {
            Ok(s) => (s, false),
            Err(env) => return *env,
        },
        _ => {
            return usage(
                "give --about \"<what the song is about>\" or --check <file>",
                "Run `scriptvox lyrics --about \"...\"`.",
            )
        }
    };
    if song.sections.is_empty() {
        return usage(
            "the lyrics have no lines",
            "Give [verse] and [chorus] sections.",
        );
    }
    let (rules, note) = match check(&song) {
        Ok(r) => r,
        Err(e) => {
            return Envelope::fail(
                "lyrics",
                Exit::Error,
                e,
                Some("Check uv and the worker: `scriptvox doctor`.".into()),
            )
        }
    };
    let pass = rules.iter().all(|r| r.pass);
    let mut text = to_text(&song);
    if a.gulf_g {
        text = gulf_g(&text);
    }
    let mut env = if report_only && !pass {
        Envelope::fail(
            "lyrics",
            Exit::GateFailed,
            "the lyrics miss a rule of the song plan",
            Some("Change the lines named in `rules`.".into()),
        )
    } else {
        Envelope::ok("lyrics")
    };
    for r in rules.iter().filter(|r| !r.pass) {
        env.findings.push(
            json!({"gate": format!("lyrics_{}", r.rule), "status": "warn", "detail": r.detail}),
        );
    }
    if let Some(out) = &a.out {
        if out.exists() {
            return usage(
                format!("{} exists", out.display()),
                "Give a new file name: --out does not write over a file.",
            );
        }
        let json_out = out.with_extension("json");
        if std::fs::write(out, &text).is_err()
            || std::fs::write(&json_out, serde_json::to_string_pretty(&song).unwrap()).is_err()
        {
            return Envelope::fail(
                "lyrics",
                Exit::Error,
                format!("cannot write {}", out.display()),
                Some("Check the folder.".into()),
            );
        }
        env.artifacts.insert(
            "lyrics".into(),
            json!(std::path::absolute(out).unwrap_or(out.clone())),
        );
        env.artifacts.insert(
            "lyrics_json".into(),
            json!(std::path::absolute(&json_out).unwrap_or(json_out)),
        );
    }
    env.with("lyrics", json!(text))
        .with("song", serde_json::to_value(&song).unwrap())
        .with("rules", json!({"pass": pass, "rules": rules, "note": note}))
}

/// The text row writes; one answer that is not valid or misses a plan rule is asked again with what it missed.
fn write(a: &Args, about: &str) -> Result<Song, Box<Envelope>> {
    let row = text_rows::pick("lyrics", a.text_row.as_deref())?;
    let style = match &a.style {
        Some(p) => std::fs::read_to_string(p)
            .ok()
            .filter(|t| t.len() <= 2000)
            .ok_or_else(|| {
                Box::new(usage(
                    format!("{} is not a text file of at most 2000 bytes", p.display()),
                    "Give a short text file of rules.",
                ))
            })?,
        None => String::new(),
    };
    let user = prompt(about, &a.mood, &a.lang, &style);
    let mut budget = text_rows::plan(
        "lyrics",
        row,
        json!({"about": about, "mood": a.mood, "lang": a.lang, "style": blake3::hash(style.as_bytes()).to_hex().to_string()}),
        MAX_CALLS,
        user.len() + 1500,
        MAX_TOKENS,
        a.max_spend,
        a.plan_only,
    )?;
    let mut best: Option<(usize, Song)> = None;
    let mut note = String::new();
    for _ in 0..MAX_CALLS {
        let ask = if note.is_empty() {
            user.clone()
        } else {
            format!("{user}\n\n{note} Answer again with the JSON object only.")
        };
        let answer = match budget.chat(SYSTEM, &ask, MAX_TOKENS) {
            Ok(t) => t,
            Err(_) if best.is_some() => break,
            Err((exit, m, fix)) => {
                return Err(Box::new(Envelope::fail("lyrics", exit, m, Some(fix))))
            }
        };
        let Some(song) =
            text_rows::first_json(&answer).and_then(|v| serde_json::from_value::<Song>(v).ok())
        else {
            note = "Your last answer was not the JSON object asked for.".into();
            continue;
        };
        let missed: Vec<String> = plan_rules(&song)
            .into_iter()
            .filter(|r| !r.pass)
            .map(|r| r.detail)
            .collect();
        if best.as_ref().is_none_or(|b| missed.len() < b.0) {
            best = Some((missed.len(), song));
        }
        if missed.is_empty() {
            break;
        }
        note = format!(
            "Your last answer missed these rules: {}.",
            missed.join("; ")
        )
        .chars()
        .take(1400)
        .collect();
    }
    best.map(|b| b.1).ok_or_else(|| {
        Box::new(Envelope::fail(
            "lyrics",
            Exit::ProviderRetryable,
            "the text row gave no valid lyrics",
            Some("Run it again, or use another --text-row.".into()),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Song {
        from_text(
            "[verse]\nشحالك يا بعد حيي\nعساك بخير يا غالي\n\n[pre-chorus]\nترى غيابك طال ليالي\nوالقلب محتار وحالي\n\n\
[chorus]\nوايد اشتقت لك\nوايد وايد يا غالي\nيا اللي هواك بقلبي\nيزيد ليلي وتوالي\n\n\
[verse]\nلو تدري بحالي\nكان جيتني يا غالي\n\n[pre-chorus]\nترى غيابك طال ليالي\nوالقلب محتار وحالي\n\n\
[chorus]\nوايد اشتقت لك\nوايد وايد يا غالي\nيا اللي هواك بقلبي\nيزيد ليلي وتوالي\n\n\
[bridge]\nيومي عيد يا غالي\nلو شفتك قبالي\n\n\
[chorus]\nوايد اشتقت لك\nوايد وايد يا غالي\nيا اللي هواك بقلبي\nيزيد ليلي وتوالي",
        )
    }

    #[test]
    fn a_song_in_the_plan_passes_the_plan_and_rhyme_rules() {
        let s = good();
        let rules = plan_rules(&s);
        assert!(rules.iter().all(|r| r.pass), "{rules:#?}");
        assert!(rhyme_rule(&s, &[]).pass);
        // Text round trip keeps the sections.
        assert_eq!(from_text(&to_text(&s)).sections.len(), 8);
    }

    #[test]
    fn each_missing_part_fails_its_rule() {
        let failed = |s: &Song| {
            plan_rules(s)
                .into_iter()
                .filter(|r| !r.pass)
                .map(|r| r.rule)
                .collect::<Vec<_>>()
        };
        let mut s = good();
        s.sections.truncate(6); // drops the bridge and the last chorus
        assert_eq!(failed(&s), vec!["chorus_repeats", "lift_before_last"]);
        let mut s = good();
        s.sections[2].lines[0].text = "وايد اشتقت لك يا اللي هواك بقلبي يزيد".into();
        assert_eq!(failed(&s), vec!["chorus_same", "hook_short"]);
        let mut s = good();
        s.sections.remove(1); // no pre-chorus before the first chorus
        assert_eq!(failed(&s), vec!["pre_chorus"]);
        let mut s = good();
        s.sections[0].lines = (0..12)
            .map(|_| Line {
                text: "كلام وايد قبل اللازمة".into(),
                scan: String::new(),
            })
            .collect();
        assert_eq!(failed(&s), vec!["hook_early"]);
    }

    #[test]
    fn mixed_rhyme_and_mixed_meter_fail() {
        let mut s = good();
        s.sections[3].lines[1].text = "كان جيتني يا حبيبي".into();
        s.sections[3].lines.push(Line {
            text: "وين انت".into(),
            scan: String::new(),
        });
        assert!(!rhyme_rule(&s, &[]).pass);
        let n = s.sections.len();
        let mut m = vec![vec![]; n];
        m[2] = vec![
            ("mutadarak".to_string(), 0.9),
            ("mutadarak".to_string(), 0.8),
        ];
        assert!(meter_rule(&s, &m).pass);
        m[2] = vec![("mutadarak".to_string(), 0.9), ("hazaj".to_string(), 0.9)];
        assert!(!meter_rule(&s, &m).pass);
        m[2] = vec![
            ("mutadarak".to_string(), 0.9),
            ("mutadarak".to_string(), 0.3),
        ];
        assert!(!meter_rule(&s, &m).pass, "a low score is not a scan");
    }

    #[test]
    fn a_vocalised_copy_of_other_words_fails() {
        let mut s = good();
        s.sections[0].lines[0].scan = "شْحَالِكْ يَا بَعَدْ حَيِّي".into();
        assert!(plan_rules(&s).iter().all(|r| r.pass));
        s.sections[0].lines[0].scan = "كَيْفَ حَالُكَ".into();
        let r = plan_rules(&s)
            .into_iter()
            .find(|r| r.rule == "scan_matches")
            .unwrap();
        assert!(!r.pass, "{r:?}");
    }

    #[test]
    fn gulf_g_changes_only_qaf() {
        assert_eq!(gulf_g("والقلب محتار"), "والگلب محتار");
        assert_eq!(last_letter("يا غالي"), Some('ي'));
    }
}
