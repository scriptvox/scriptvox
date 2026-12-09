# Search inside your own videos: `media find "words"`

Licence backlog row 10, gap G063. An agent could not ask "where did I say X" or "which clip shows a beach" across a project's videos.

- `scriptvox media find "drone beach" --json`: the parts of your own videos that match, best first (`rank` 1 is the best match by BM25, any word may match), each with `file`, `start`, `end`, `kind` (`speech` or `sight`) and `text`. `--limit` 1 to 50 (default 10).
- The index (`.scriptvox/search.sqlite`, SQLite FTS5, accents folded) fills as a side effect of work already done: every `analyze --transcript` (and so `dub`, `clips` by talk) puts the sentences it heard; `clips --by vision` puts what the vision service saw in each shot. Done again on the same file, the parts of that kind are replaced, not doubled. No new transcription, no embedding model.
- A hit whose file changed or is gone since it was indexed has `stale: true` and the answer a `note`: run `analyze` on it again.
- Words are compared as the words gate compares them: Arabic letter forms and vowel marks folded, so `احمد` finds `أَحْمَد`; case and punctuation do not count.
- Under `scriptvox mcp --read-root/--write-root`, hits from files outside those folders are left out.
- An empty index: exit 10 with what fills it.
- The query's words are quoted one by one, so no FTS operator or column name can be written in.

Real run (9 Dec 2026): `analyze --transcript` on a 6.6 s made video, then `media find "dry city water"`: 2 hits, rank 1 "Every drop counts in a dry city." 2.28 to 3.90 s, rank 2 "Water planning starts with good data." 0.00 to 1.82 s.

Tests: `find_index::tests` (found by words, replaced not doubled, a changed file is stale, operators are words, an empty query is refused) and `media_find_with_no_index_says_what_fills_it` (`tests/edit.rs`).

Provenance: `docs/provenance/media-find.md`.
