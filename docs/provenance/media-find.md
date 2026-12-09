# Media find (`find_index.rs`): learned from Orcah Studio, our own index in Rust, no code copied

Licence backlog row 10 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 9 Dec 2026: Orcah Studio (was edit-mind), https://github.com/IliasHad/edit-mind, commit `11a7195cb513e0be0fb0ba3a31b6e3e10868ccc1`, AGPL-3.0: `packages/search/src/services/hybridSearch.ts`, `packages/search/src/utils/query.ts`.

What we learned: the unit of a hit is a part of a video with its spoken words and a picture description; text and picture results are ranked and joined, and a part that matches both ways counts more.

What is ours: SQLite FTS5 with BM25 in the project, no vector database and no embedding model; the index fills as a side effect of `analyze --transcript` and `clips --by vision`, so nothing is heard or looked at twice; each hit is checked against the file's content key and marked stale when the file changed. No line, name, constant, comment or test of Orcah Studio was copied; the code was written from `docs/specs/media-find.md`.
