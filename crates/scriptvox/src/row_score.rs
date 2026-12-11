//! The score of a video row (`docs/specs/row-score.md`): its price, its measured time, and the share of its clips that
//! passed `gates::clip_check` on this machine. `make` picks by it (brief `prefer`), and `providers --rank` lists it.

use crate::generators::Generator;
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The values of brief `prefer`. `price` is the default: the cheapest row, as before.
pub const PREFER: [&str; 3] = ["price", "speed", "quality"];

/// `<data>/clip-checks.json`: `{"row": [passed, failed]}`, one count per clip check on this machine.
fn file() -> PathBuf {
    crate::provision::data_dir().join("clip-checks.json")
}

pub fn checks() -> BTreeMap<String, [u32; 2]> {
    std::fs::read(file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Counts one clip check of `row`. A file that cannot be written loses the count, never the clip.
pub fn record(row: &str, passed: bool) {
    // ponytail: read, add, write with no lock; two clips checked at the same moment can lose one count. Add a lock
    // when counts must be exact.
    let mut all = checks();
    all.entry(row.to_string()).or_default()[usize::from(!passed)] += 1;
    let path = file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, serde_json::to_vec(&all).unwrap_or_default());
}

/// Licence backlog row 25, after reading Nomi's add-a-model skill: a row counts as working only after a real call gave
/// a file. `generate` records the time and the hash of the row's definition; `proven` gives the time only while the
/// definition is the same, so an edited row (another endpoint, field or price) is unproven again.
fn proven_file() -> PathBuf {
    crate::provision::data_dir().join("rows-proven.json")
}

fn definition(g: &Generator) -> String {
    blake3::hash(&serde_json::to_vec(g).unwrap_or_default()).to_hex()[..16].to_string()
}

pub fn record_proven(g: &Generator) {
    // ponytail: read, add, write with no lock, as `record`.
    let path = proven_file();
    let mut all: BTreeMap<String, (String, String)> = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    all.insert(g.name.clone(), (crate::run::now_utc(), definition(g)));
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, serde_json::to_vec(&all).unwrap_or_default());
}

/// When this row, as it is defined now, last gave a file; None if never.
pub fn proven(g: &Generator) -> Option<String> {
    let all: BTreeMap<String, (String, String)> = std::fs::read(proven_file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())?;
    all.get(&g.name)
        .filter(|(_, d)| *d == definition(g))
        .map(|(t, _)| t.clone())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// The clip length the row is asked for, and its price.
    pub seconds: f64,
    pub usd: f64,
    pub takes_s: Option<f64>,
    pub passed: u32,
    pub checked: u32,
}

impl Score {
    pub fn of(g: &Generator, want: f64, checks: &BTreeMap<String, [u32; 2]>) -> Score {
        let seconds = g.duration_for(want);
        let [passed, failed] = checks.get(&g.name).copied().unwrap_or_default();
        Score {
            seconds,
            usd: g.cost(seconds),
            takes_s: g.takes_s,
            passed,
            checked: passed + failed,
        }
    }

    pub fn usd_per_s(&self) -> f64 {
        if self.seconds > 0.0 {
            self.usd / self.seconds
        } else {
            self.usd
        }
    }

    /// The share of checks passed, with one pass and one fail added: a row with no checks has 0.5, and one lucky clip
    /// does not put a row on top.
    pub fn pass_rate(&self) -> f64 {
        (f64::from(self.passed) + 1.0) / (f64::from(self.checked) + 2.0)
    }

    /// The parts, for the plan's `picked:` text.
    pub fn words(&self) -> String {
        format!(
            "score: ${:.2} for {} s (${:.3}/s), {}, clip checks {} of {} passed",
            self.usd,
            self.seconds,
            self.usd_per_s(),
            self.takes_s
                .map_or("time not measured".to_string(), |t| format!(
                    "takes about {t:.0} s"
                )),
            self.passed,
            self.checked
        )
    }

    pub fn json(&self) -> Value {
        json!({
            "seconds": self.seconds,
            "usd": self.usd,
            "usd_per_s": (self.usd_per_s() * 1000.0).round() / 1000.0,
            "takes_s": self.takes_s,
            "checks_passed": self.passed,
            "checks": self.checked,
            "pass_rate": (self.pass_rate() * 1000.0).round() / 1000.0,
        })
    }
}

/// Better first under `prefer`. Ties go to the cheaper row. A row with no measured time is slowest.
pub fn order(prefer: &str, x: &Score, y: &Score) -> Ordering {
    let price = x.usd.total_cmp(&y.usd);
    match prefer {
        "speed" => x
            .takes_s
            .unwrap_or(f64::INFINITY)
            .total_cmp(&y.takes_s.unwrap_or(f64::INFINITY))
            .then(price),
        "quality" => y.pass_rate().total_cmp(&x.pass_rate()).then(price),
        _ => price,
    }
}

/// The rows, best first. The sort is stable: rows that tie keep their order, so `price` picks as before.
pub fn rank<'a>(rows: Vec<&'a Generator>, want: f64, prefer: &str) -> Vec<(&'a Generator, Score)> {
    let checks = checks();
    let mut out: Vec<_> = rows
        .into_iter()
        .map(|g| (g, Score::of(g, want, &checks)))
        .collect();
    out.sort_by(|x, y| order(prefer, &x.1, &y.1));
    out
}

/// The word of the plan for the best of `ranked` under `prefer`, and a note when no row has the part that `prefer`
/// asks for (no measured time, no clip checked): then price decided, and the plan says so.
pub fn best_word(prefer: &str, ranked: &[(&Generator, Score)]) -> (&'static str, &'static str) {
    let none = |f: fn(&Score) -> bool| ranked.iter().all(|(_, s)| !f(s));
    match prefer {
        "speed" if none(|s| s.takes_s.is_some()) => (
            "cheapest",
            "; prefer speed: no row that fits has a measured time, so price decided",
        ),
        "speed" => ("fastest", ""),
        "quality" if none(|s| s.checked > 0) => (
            "cheapest",
            "; prefer quality: no row that fits has a clip checked yet, so price decided",
        ),
        "quality" => ("best checked", ""),
        _ => ("cheapest", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(usd: f64, takes_s: Option<f64>, passed: u32, checked: u32) -> Score {
        Score {
            seconds: 5.0,
            usd,
            takes_s,
            passed,
            checked,
        }
    }

    fn best(prefer: &str, rows: &[Score]) -> usize {
        let mut i: Vec<usize> = (0..rows.len()).collect();
        i.sort_by(|&a, &b| order(prefer, &rows[a], &rows[b]));
        i[0]
    }

    #[test]
    fn each_prefer_picks_its_row() {
        // 0: cheap, slow, often fails. 1: dear, fast. 2: middle price, never fails.
        let rows = [
            s(0.10, Some(90.0), 1, 5),
            s(0.80, Some(20.0), 0, 0),
            s(0.40, None, 6, 6),
        ];
        assert_eq!(best("price", &rows), 0);
        assert_eq!(best("speed", &rows), 1);
        assert_eq!(best("quality", &rows), 2);
    }

    #[test]
    fn unknowns_and_ties() {
        // No checks is 0.5: above a row that failed most, under one that passed most.
        assert_eq!(s(0.0, None, 0, 0).pass_rate(), 0.5);
        assert!(s(0.0, None, 1, 5).pass_rate() < 0.5);
        assert!(s(0.0, None, 4, 5).pass_rate() > 0.5);
        // A tie on time or checks goes to the cheaper row; no time measured is last.
        assert_eq!(
            best(
                "speed",
                &[
                    s(0.9, None, 0, 0),
                    s(0.5, Some(60.0), 0, 0),
                    s(0.2, Some(60.0), 0, 0)
                ]
            ),
            2
        );
        assert_eq!(
            best("quality", &[s(0.9, None, 0, 0), s(0.2, None, 0, 0)]),
            1
        );
    }

    #[test]
    fn the_words_say_when_price_decided() {
        let g = crate::generators::local_image();
        let none = [(&g, s(0.1, None, 0, 0))];
        assert_eq!(best_word("speed", &none).0, "cheapest");
        assert!(best_word("speed", &none).1.contains("price decided"));
        assert_eq!(best_word("quality", &none).0, "cheapest");
        assert!(best_word("quality", &none).1.contains("price decided"));
        let some = [(&g, s(0.1, Some(9.0), 1, 1))];
        assert_eq!(best_word("speed", &some), ("fastest", ""));
        assert_eq!(best_word("quality", &some), ("best checked", ""));
        assert_eq!(best_word("price", &some), ("cheapest", ""));
    }

    #[test]
    fn words_show_the_parts() {
        let w = s(0.5, Some(44.0), 3, 4).words();
        assert_eq!(
            w,
            "score: $0.50 for 5 s ($0.100/s), takes about 44 s, clip checks 3 of 4 passed"
        );
    }
}
