//! `media find "words"`: search inside your own videos by what is said and what is seen. Licence backlog row 10 (G063).
//! Idea from reading Orcah Studio (AGPL-3.0, `packages/search/src/services/hybridSearch.ts`): the unit is a part of a
//! video with its words and a picture description, and a part that matches both ways counts more. Our own code: SQLite
//! full text (FTS5, BM25) in `.scriptvox/search.sqlite`, filled as a side effect of work already done (`analyze
//! --transcript`, `clips --by vision`), no embedding model. Spec: `docs/specs/media-find.md`.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection};
use serde_json::{json, Value};

const DB: &str = ".scriptvox/search.sqlite";

/// Set by `scriptvox mcp` under `--read-root`/`--write-root`: the allowed folders, one per line. A hit from a file
/// outside them is left out, so the index cannot show what was said in a file the client may not read.
pub const ROOTS_VAR: &str = "SCRIPTVOX_FIND_ROOTS";

pub(crate) fn read_roots() -> Option<Vec<std::path::PathBuf>> {
    std::env::var(ROOTS_VAR).ok().map(|v| {
        v.lines()
            .filter(|l| !l.is_empty())
            .map(Into::into)
            .collect()
    })
}

pub(crate) fn allowed(file: &Path, roots: &Option<Vec<std::path::PathBuf>>) -> bool {
    let Some(roots) = roots else { return true };
    // Fails closed: a file that is gone (or a path that does not resolve) is left out under roots, so a stored path
    // with `..` cannot pass the prefix test (security review of 0c8abe01).
    let Ok(real) = std::fs::canonicalize(file) else {
        return false;
    };
    roots
        .iter()
        .any(|r| real.starts_with(std::fs::canonicalize(r).unwrap_or_else(|_| r.clone())))
}

/// The words as the words gate compares them (Arabic letter forms and vowel marks folded, case and punctuation gone),
/// so `احمد` finds `أَحْمَد`. The index holds these; the answer shows the text as it was said.
fn norm(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(crate::gates::norm_word)
        .filter(|w| !w.is_empty())
        .collect()
}

fn open(dir: &Path) -> rusqlite::Result<Connection> {
    let _ = std::fs::create_dir_all(dir.join(".scriptvox"));
    let c = Connection::open(dir.join(DB))?;
    c.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS parts USING fts5(norm, text UNINDEXED, file UNINDEXED, key UNINDEXED, kind UNINDEXED,
         start UNINDEXED, end UNINDEXED, tokenize = 'unicode61 remove_diacritics 2');",
    )?;
    Ok(c)
}

/// The content key of a file, as `analyze` keys its cache: the first 12 characters of its hash.
pub fn key(file: &Path) -> Option<String> {
    crate::store::hash_file(file)
        .ok()
        .map(|h| h[..12].to_string())
}

/// Puts the parts of `file` of this `kind` (`speech`, `sight`) in the index in place of the old ones. Each part is a
/// value with `start`, `end` and `text`. Best effort: a failure here never stops the command that called it.
pub fn add(dir: &Path, file: &Path, key: &str, kind: &str, parts: &[Value]) {
    // The real path, `..` and links resolved, so the roots check compares like with like.
    let Ok(file) = std::fs::canonicalize(file).or_else(|_| std::path::absolute(file)) else {
        return;
    };
    let file = file.to_string_lossy();
    let Ok(mut c) = open(dir) else { return };
    let Ok(t) = c.transaction() else { return };
    let _ = t.execute(
        "DELETE FROM parts WHERE file = ?1 AND kind = ?2",
        params![file, kind],
    );
    for p in parts {
        let text = p["text"].as_str().unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        let _ = t.execute(
            "INSERT INTO parts (norm, text, file, key, kind, start, end) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                norm(text).join(" "),
                text,
                file,
                key,
                kind,
                p["start"].as_f64().unwrap_or(0.0),
                p["end"].as_f64().unwrap_or(0.0)
            ],
        );
    }
    let _ = t.commit();
}

/// The query as FTS5 terms: each word quoted (no operator or column can be written in), any of them may match.
pub fn terms(q: &str) -> Option<String> {
    // Each word folded as the index is (letters and digits only), then quoted.
    let w: Vec<String> = norm(q).iter().map(|w| format!("\"{w}\"")).collect();
    (!w.is_empty()).then(|| w.join(" OR "))
}

/// The best `limit` parts for `q`, best first (`rank` 1 is the best match by BM25): file, start, end, kind, text, and `stale` when the file changed or is
/// gone since it was indexed. A part said and seen at the same time is not merged; each is its own hit.
pub fn find(dir: &Path, q: &str, limit: usize) -> Result<Vec<Value>, String> {
    let m = terms(q).ok_or("the search has no words")?;
    let c = open(dir).map_err(|e| e.to_string())?;
    let mut st = c
        .prepare(
            "SELECT file, key, kind, start, end, text, bm25(parts) FROM parts WHERE parts MATCH ?1
             ORDER BY bm25(parts) LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map(params![m, (limit * 5) as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, f64>(6)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    // Each file is hashed once per search.
    let mut now: HashMap<String, Option<String>> = HashMap::new();
    let mut out = Vec::new();
    let roots = read_roots();
    for r in rows.flatten() {
        let (file, k, kind, start, end, text, _bm25) = r;
        if out.len() == limit {
            break;
        }
        if !allowed(Path::new(&file), &roots) {
            continue;
        }
        let cur = now
            .entry(file.clone())
            .or_insert_with(|| key(Path::new(&file)))
            .clone();
        out.push(
            json!({"file": file, "start": start, "end": end, "kind": kind, "text": text,
            "rank": out.len() + 1, "stale": cur.as_deref() != Some(k.as_str())}),
        );
    }
    Ok(out)
}

/// How many parts and files the index holds.
pub fn size(dir: &Path) -> (usize, usize) {
    let Ok(c) = open(dir) else { return (0, 0) };
    let n = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize;
    (
        n("SELECT count(*) FROM parts"),
        n("SELECT count(DISTINCT file) FROM parts"),
    )
}

/// `media find`: the envelope.
pub fn run(query: &str, limit: u32) -> crate::envelope::Envelope {
    use crate::envelope::Envelope;
    use crate::exit::Exit;
    let dir = Path::new(".");
    let (parts, files) = size(dir);
    if parts == 0 {
        return Envelope::fail(
            "media",
            Exit::NeedsInput,
            "the search index is empty: nothing here was transcribed or looked at yet".to_string(),
            Some("Run `scriptvox analyze <video> --transcript` (speech) or `scriptvox clips <video> --by vision` (sight) on your videos; each adds its parts.".into()),
        );
    }
    match find(dir, query, limit.clamp(1, 50) as usize) {
        Ok(hits) => {
            let stale = hits.iter().filter(|h| h["stale"] == true).count();
            let mut env = Envelope::ok("media")
                .with("hits", json!(hits))
                .with("index", json!({"parts": parts, "files": files}));
            if stale > 0 {
                env = env.with("note", json!(format!("{stale} hits are from a file changed or gone since it was indexed: run analyze on it again")));
            }
            env
        }
        Err(e) => Envelope::fail(
            "media",
            Exit::Usage,
            e,
            Some("Give one or more words: media find \"drone beach\".".into()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_found_by_their_words_and_a_changed_file_is_stale() {
        let d = tempfile::tempdir().unwrap();
        let v = d.path().join("talk.mp4");
        std::fs::write(&v, b"one").unwrap();
        let k = key(&v).unwrap();
        add(
            d.path(),
            &v,
            &k,
            "speech",
            &[
                json!({"start": 1.0, "end": 3.0, "text": "The drone flies over the beach."}),
                json!({"start": 3.0, "end": 5.0, "text": "Then we visit the old market."}),
            ],
        );
        add(
            d.path(),
            &v,
            &k,
            "sight",
            &[json!({"start": 0.0, "end": 2.0, "text": "a sandy beach at sunset"})],
        );
        let hits = find(d.path(), "beach drone", 10).unwrap();
        assert_eq!(hits[0]["start"], 1.0, "{hits:?}");
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|h| h["stale"] == false));
        // Adding again replaces, it does not double.
        add(
            d.path(),
            &v,
            &k,
            "speech",
            &[json!({"start": 1.0, "end": 3.0, "text": "The drone flies over the beach."})],
        );
        assert_eq!(size(d.path()), (2, 1));
        std::fs::write(&v, b"two").unwrap();
        assert_eq!(
            find(d.path(), "market drone", 10).unwrap()[0]["stale"],
            true
        );
        // Operators and quotes are words, not syntax.
        assert!(find(d.path(), "beach\" OR file:*", 10).is_ok());
        assert!(find(d.path(), " ;; ", 10).is_err());
        // Arabic: the plain spelling finds the hamza and vowelled one, and the other way round.
        add(
            d.path(),
            &v,
            &k,
            "speech",
            &[json!({"start": 7.0, "end": 9.0, "text": "قال أَحْمَد كلمته"})],
        );
        assert_eq!(find(d.path(), "احمد", 10).unwrap()[0]["start"], 7.0);
        assert_eq!(
            find(d.path(), "أحمد", 10).unwrap()[0]["text"],
            "قال أَحْمَد كلمته"
        );
        // Under MCP roots, a file outside them gives no hit.
        let other = tempfile::tempdir().unwrap();
        std::env::set_var(ROOTS_VAR, other.path());
        let none = find(d.path(), "احمد", 10).unwrap();
        std::env::set_var(ROOTS_VAR, d.path());
        let some = find(d.path(), "احمد", 10).unwrap();
        std::env::remove_var(ROOTS_VAR);
        assert!(none.is_empty() && some.len() == 1, "{none:?} {some:?}");
        // A file that is gone gives no hit under roots, whatever its stored path says.
        std::fs::remove_file(&v).unwrap();
        std::env::set_var(ROOTS_VAR, d.path());
        let gone = find(d.path(), "احمد", 10).unwrap();
        std::env::remove_var(ROOTS_VAR);
        assert!(gone.is_empty(), "{gone:?}");
    }
}
