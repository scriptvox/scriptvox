//! `scriptvox captions <run>` (agent-first, 2 Dec 2026; docs/specs/captions-edit.md): a run's caption cues as JSON, and
//! edits by cue number (text, time, split, merge, remove). The edited cues go to a cue file that brief `captions_file`
//! hands to `make`, so the run is made again with these cues burned in: the run's video has its captions burned already,
//! so `edit --captions-file` on it would draw them twice. The `serve` page sends its edits through this command.

use crate::captions::{Page, Word};
use serde_json::{json, Value};
use std::path::Path;

/// One caption cue: its times, its text (a `\n` breaks a line) and its words with their times. The words are the
/// text's words, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<Word>,
}

/// Words spread over a cue by their letters (as `edit --captions-file` does for an SRT).
fn spread(text: &str, start: f64, end: f64) -> Vec<Word> {
    let ws: Vec<&str> = text.split_whitespace().collect();
    let letters = |w: &str| w.chars().count().max(1) as f64;
    let all: f64 = ws.iter().map(|w| letters(w)).sum();
    let mut at = start;
    ws.into_iter()
        .map(|w| {
            let until = at + (end - start).max(0.0) * letters(w) / all;
            let out = Word {
                text: w.to_string(),
                start: at,
                end: until,
            };
            at = until;
            out
        })
        .collect()
}

fn cue(start: f64, end: f64, text: &str, words: Option<Vec<Word>>) -> Cue {
    let n = text.split_whitespace().count();
    let words = words
        .filter(|w| w.len() == n)
        .unwrap_or_else(|| spread(text, start, end));
    Cue {
        start,
        end,
        text: text.trim().to_string(),
        words,
    }
}

/// Cues from an SRT text, with the words of `words` (a run's `words.json`) inside each cue's time when they are as
/// many as the cue's words: then the spoken times stay, and the karaoke light follows the voice.
pub fn from_srt(srt: &str, words: &[Word]) -> Vec<Cue> {
    crate::review::cues(srt.trim_start_matches('\u{feff}'))
        .iter()
        .filter_map(|c| {
            let (a, b, t) = (
                c["start"].as_f64()?,
                c["end"].as_f64()?,
                c["text"].as_str()?,
            );
            let inside: Vec<Word> = words
                .iter()
                .filter(|w| (w.start + w.end) / 2.0 >= a && (w.start + w.end) / 2.0 < b)
                .cloned()
                .collect();
            Some(cue(a, b, t, Some(inside)))
        })
        .collect()
}

/// The cues of a run: its `captions.srt`, with the times of its `words.json`.
pub fn of_run(project: &Path, run: &str) -> Result<Vec<Cue>, String> {
    crate::timeline_edit::request(project, run).map_err(|e| e.0)?;
    let dir = project.join(".scriptvox/runs").join(run);
    let srt = std::fs::read_to_string(dir.join("captions.srt"))
        .map_err(|_| format!("{run} has no captions.srt (a run with no words has no captions)"))?;
    let words: Vec<Word> = std::fs::read_to_string(dir.join("words.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let cues = from_srt(&srt, &words);
    if cues.is_empty() {
        return Err(format!("{run} has no caption cues"));
    }
    Ok(cues)
}

fn r3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// The cues as an agent reads them.
pub fn show(cues: &[Cue]) -> Value {
    json!(cues
        .iter()
        .enumerate()
        .map(|(i, c)| json!({"cue": i + 1, "start": r3(c.start), "end": r3(c.end), "text": c.text,
            "words": c.words.iter().map(|w| json!({"text": w.text, "start": r3(w.start), "end": r3(w.end)})).collect::<Vec<_>>()}))
        .collect::<Vec<_>>())
}

/// The edits, each by the cue numbers of the run (1-based), so a number never shifts.
#[derive(Debug, Default, Clone)]
pub struct Edits {
    /// `3=New words` the text of cue 3 (`\n` breaks a line).
    pub text: Vec<String>,
    /// `3=1.2:2.8` the start and end of cue 3, in seconds of the video.
    pub time: Vec<String>,
    /// `3@1.9` cut cue 3 in two at 1.9 s: the words said before go to the first.
    pub split: Vec<String>,
    /// `4` join cue 4 and the cue after it.
    pub merge: Vec<usize>,
    /// `5` remove cue 5.
    pub remove: Vec<usize>,
}

impl Edits {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
            && self.time.is_empty()
            && self.split.is_empty()
            && self.merge.is_empty()
            && self.remove.is_empty()
    }
}

fn secs(v: &str, what: &str) -> Result<f64, String> {
    v.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x >= 0.0)
        .ok_or_else(|| format!("{what} {v:?} is not a number of seconds"))
}

/// The cues with the edits. Order: text and time, then splits, then merges, then removes; every number is the run's.
/// Refused: a number out of range, an end before its start, an overlap, a split outside its cue or with no word on a
/// side, empty text (use `--remove`), a cue edited twice the same way, no cue left.
pub fn apply(cues: &[Cue], e: &Edits) -> Result<Vec<Cue>, String> {
    let n = cues.len();
    let at = |k: usize| -> Result<usize, String> {
        (1..=n)
            .contains(&k)
            .then_some(k - 1)
            .ok_or_else(|| format!("cue {k}: the run has cues 1 to {n}"))
    };
    let num = |s: &str, sep: char, form: &str| -> Result<(usize, String), String> {
        let (k, v) = s
            .split_once(sep)
            .ok_or_else(|| format!("{s:?}: give {form}"))?;
        let k: usize = k
            .trim()
            .parse()
            .map_err(|_| format!("{s:?}: the cue is a number"))?;
        Ok((at(k)?, v.to_string()))
    };
    let mut slots: Vec<Vec<Cue>> = cues.iter().map(|c| vec![c.clone()]).collect();
    let mut seen = std::collections::HashSet::new();
    let mut once = |kind: &str, i: usize| -> Result<(), String> {
        seen.insert((kind.to_string(), i))
            .then_some(())
            .ok_or_else(|| format!("cue {} has two {kind} edits", i + 1))
    };
    for t in &e.text {
        let (i, v) = num(t, '=', "<cue>=<text>")?;
        once("text", i)?;
        let v = v.replace("\\n", "\n");
        if v.trim().is_empty() {
            return Err(format!(
                "cue {}: empty text. Use `--remove {}` to take a cue away",
                i + 1,
                i + 1
            ));
        }
        let c = &slots[i][0];
        slots[i][0] = cue(c.start, c.end, &v, None);
    }
    for t in &e.time {
        let (i, v) = num(t, '=', "<cue>=<start>:<end>, like 3=1.2:2.8")?;
        once("time", i)?;
        let (a, b) = v
            .split_once(':')
            .ok_or_else(|| format!("{t:?}: a time is <cue>=<start>:<end>, like 3=1.2:2.8"))?;
        let (a, b) = (secs(a, "start")?, secs(b, "end")?);
        if b <= a + 0.05 {
            return Err(format!("{t:?}: the end must be after the start"));
        }
        let c = &slots[i][0];
        // The words keep their places inside the cue, moved and stretched with it.
        let k = (b - a) / (c.end - c.start).max(1e-6);
        let words = c
            .words
            .iter()
            .map(|w| Word {
                text: w.text.clone(),
                start: a + (w.start - c.start).max(0.0) * k,
                end: (a + (w.end - c.start).max(0.0) * k).min(b),
            })
            .collect();
        slots[i][0] = Cue {
            start: a,
            end: b,
            text: c.text.clone(),
            words,
        };
    }
    for t in &e.split {
        let (i, v) = num(t, '@', "<cue>@<seconds>, like 3@1.9")?;
        once("split", i)?;
        let s = secs(&v, "split")?;
        let c = slots[i][0].clone();
        if !(s > c.start + 0.05 && s < c.end - 0.05) {
            return Err(format!(
                "{t:?}: the split must be inside cue {} ({:.2} to {:.2} s)",
                i + 1,
                c.start,
                c.end
            ));
        }
        let (a, b): (Vec<Word>, Vec<Word>) = c
            .words
            .iter()
            .cloned()
            .partition(|w| (w.start + w.end) / 2.0 < s);
        if a.is_empty() || b.is_empty() {
            return Err(format!(
                "{t:?}: no word of cue {} is said on one side of {s} s",
                i + 1
            ));
        }
        let text = |w: &[Word]| {
            w.iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        slots[i] = vec![
            cue(c.start, s, &text(&a), Some(a)),
            cue(s, c.end, &text(&b), Some(b)),
        ];
    }
    for &k in &e.remove {
        once("remove", at(k)?)?;
    }
    let mut merges = e.merge.clone();
    merges.sort_unstable();
    merges.dedup();
    // From the last, so a chain (`--merge 3 --merge 4`) joins 3, 4 and 5.
    for &k in merges.iter().rev() {
        let i = at(k)?;
        if i + 1 >= n {
            return Err(format!(
                "cue {k} is the last: there is no cue after it to join"
            ));
        }
        if e.remove.contains(&k) || e.remove.contains(&(k + 1)) {
            return Err(format!("cue {k} or {} is removed and also joined", k + 1));
        }
        let next = std::mem::take(&mut slots[i + 1]);
        let last = slots[i].last_mut().expect("a slot holds a cue");
        for c in next {
            last.end = c.end;
            last.text = format!("{} {}", last.text, c.text);
            last.words.extend(c.words);
        }
    }
    let out: Vec<Cue> = slots
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !e.remove.contains(&(i + 1)))
        .flat_map(|(_, s)| s)
        .collect();
    if out.is_empty() {
        return Err("no cue is left".into());
    }
    for w in out.windows(2) {
        if w[1].start < w[0].end - 0.001 {
            return Err(format!(
                "two cues overlap: {:?} ends at {:.2} s, {:?} starts at {:.2} s",
                w[0].text, w[0].end, w[1].text, w[1].start
            ));
        }
    }
    Ok(out)
}

/// The words and one page a cue, its lines as the text breaks them, each line wrapped by `wrap` (the width of a line
/// on the frame). `wrap` gives back the line's pieces; their words are counted.
pub fn pages(cues: &[Cue], wrap: impl Fn(&str) -> Vec<String>) -> (Vec<Word>, Vec<Page>) {
    let (mut words, mut pages) = (Vec::new(), Vec::new());
    for c in cues {
        let base = words.len();
        words.extend(c.words.iter().cloned());
        let mut lines = Vec::new();
        let mut i = base;
        for line in c.text.lines().filter(|l| !l.trim().is_empty()) {
            for piece in wrap(line.trim()) {
                let k = piece.split_whitespace().count();
                lines.push((i..(i + k).min(words.len())).collect::<Vec<_>>());
                i += k;
            }
        }
        lines.retain(|l| !l.is_empty());
        pages.push(Page {
            lines,
            start: c.start,
            end: c.end,
            said_end: c.words.last().map_or(c.end, |w| w.end.min(c.end)),
        });
    }
    (words, pages)
}

/// The cues as SRT.
pub fn to_srt(cues: &[Cue]) -> String {
    let (w, p) = pages(cues, |l| vec![l.to_string()]);
    crate::captions::to_srt(&p, &w)
}

/// The cue file brief `captions_file` reads: the cues with their word times, and the spoken words they were made
/// for, so new words in a later run are never burned under old captions.
pub fn to_file(cues: &[Cue], spoken: &[Word]) -> Value {
    json!({"spoken": spoken.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
        "cues": cues.iter().map(|c| json!({"start": c.start, "end": c.end, "text": c.text, "words": c.words})).collect::<Vec<_>>()})
}

/// A cue file for `make`: the JSON of `to_file`, or an SRT of the user's. With JSON, `Err` when it was made for other
/// spoken words than `spoken`.
pub fn read_file(path: &Path, spoken: &[Word]) -> Result<Vec<Cue>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let is_json = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let cues = if is_json {
        let v: Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let said = spoken
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if v["spoken"].as_str().is_some_and(|s| s != said) {
            return Err(format!(
                "{} was made for other words than this run's voice says, so the captions follow the voice",
                path.display()
            ));
        }
        v["cues"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                let words: Option<Vec<Word>> = serde_json::from_value(c["words"].clone()).ok();
                Some(cue(
                    c["start"].as_f64()?,
                    c["end"].as_f64()?,
                    c["text"].as_str()?,
                    words,
                ))
            })
            .collect()
    } else {
        from_srt(&crate::edit::decode_srt(&bytes)?, &[])
    };
    let cues: Vec<Cue> = cues
        .into_iter()
        .filter(|c| !c.words.is_empty() && c.end > c.start)
        .collect();
    if cues.is_empty() {
        return Err(format!("{} has no caption cues", path.display()));
    }
    Ok(cues)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Vec<Cue> {
        let srt = "1\n00:00:00,000 --> 00:00:02,000\nOne two three.\n\n2\n00:00:02,000 --> 00:00:04,000\nFour five.\n\n3\n00:00:04,000 --> 00:00:06,000\nSix seven\neight.\n";
        let w = |t: &str, a: f64, b: f64| Word {
            text: t.into(),
            start: a,
            end: b,
        };
        let words = vec![
            w("One", 0.1, 0.5),
            w("two", 0.5, 1.0),
            w("three.", 1.0, 1.8),
            w("Four", 2.1, 2.9),
            w("five.", 2.9, 3.7),
            w("Six", 4.0, 4.5),
            w("seven", 4.5, 5.0),
            w("eight.", 5.0, 5.8),
        ];
        from_srt(srt, &words)
    }

    #[test]
    fn cues_keep_the_voice_times_and_edits_use_the_run_numbers() {
        let c = run();
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].words[1].start, 0.5, "the spoken time stays");
        assert_eq!(c[2].text, "Six seven\neight.");
        // Text and time by the run's numbers, a split of 1 that does not shift 2 and 3, a merge, a remove.
        let e = Edits {
            text: vec!["2=Four and five.".into()],
            time: vec!["3=4.2:5.9".into()],
            split: vec!["1@0.9".into()],
            merge: vec![2],
            remove: vec![],
        };
        let out = apply(&c, &e).unwrap();
        let texts: Vec<&str> = out.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(
            texts,
            ["One two", "three.", "Four and five. Six seven\neight."]
        );
        assert_eq!((out[1].start, out[1].end), (0.9, 2.0));
        assert_eq!(out[2].end, 5.9);
        assert_eq!(out[2].words.len(), 6);
        let e = Edits {
            remove: vec![2],
            ..Default::default()
        };
        assert_eq!(apply(&c, &e).unwrap().len(), 2);
        // The SRT and its pages: one page a cue, the cue's own line break kept.
        let srt = to_srt(&out);
        assert!(
            srt.starts_with("1\n00:00:00,000 --> 00:00:00,900\nOne two\n"),
            "{srt}"
        );
        assert!(srt.contains("Six seven\neight."), "{srt}");
        // Refused: out of range, end before start, an overlap, a split outside or with no word on a side, empty
        // text, the last cue joined, a cue removed and joined, nothing left.
        for bad in [
            Edits {
                text: vec!["9=x".into()],
                ..Default::default()
            },
            Edits {
                time: vec!["2=3:2.5".into()],
                ..Default::default()
            },
            Edits {
                time: vec!["2=1.5:3".into()],
                ..Default::default()
            },
            Edits {
                split: vec!["1@3".into()],
                ..Default::default()
            },
            Edits {
                split: vec!["1@0.2".into()],
                ..Default::default()
            },
            Edits {
                text: vec!["1= ".into()],
                ..Default::default()
            },
            Edits {
                merge: vec![3],
                ..Default::default()
            },
            Edits {
                merge: vec![1],
                remove: vec![2],
                ..Default::default()
            },
            Edits {
                remove: vec![1, 2, 3],
                ..Default::default()
            },
            Edits {
                text: vec!["1=a".into(), "1=b".into()],
                ..Default::default()
            },
        ] {
            assert!(apply(&c, &bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_cue_file_refuses_other_spoken_words() {
        let d = tempfile::tempdir().unwrap();
        let c = run();
        let spoken: Vec<Word> = c.iter().flat_map(|c| c.words.clone()).collect();
        let f = d.path().join("c.json");
        std::fs::write(&f, to_file(&c, &spoken).to_string()).unwrap();
        assert_eq!(read_file(&f, &spoken).unwrap(), c);
        assert!(read_file(&f, &spoken[1..]).is_err());
        let (w, p) = pages(&c, |l| vec![l.to_string()]);
        assert_eq!((w.len(), p.len()), (8, 3));
        assert_eq!(p[2].lines, vec![vec![5, 6], vec![7]]);
    }
}
