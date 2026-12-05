# Rank: rows in order from your own results (3 Dec 2026)

Scorecard row OpenArt "Arena: model rankings". An arena ranks models from the votes of many people. ScriptVox ranks the rows of one kind from what this machine already knows: picks between 2 rows, clip checks, failures, price and time. No number comes from outside, and the licence of a row is never part of the order (it stays data in `providers` and `voices`).

Agent calls:

- CLI `scriptvox rank --kind voice --json`. MCP: tool `scriptvox_rank` with `{"kind": "voice"}`.
- CLI `scriptvox --local-only rank duel kokoro-rust:af_heart kokoro-rust:am_michael --text "Rain fell on the city at night." --json`. MCP: `{"subcommand": "duel", "local_only": true, "args": ["kokoro-rust:af_heart", "kokoro-rust:am_michael", "--text", "Rain fell on the city at night."]}`.
- CLI `scriptvox rank pick m_232368f8e5 --winner b --by agent --why "..." --json`. MCP: `{"subcommand": "pick", "args": ["m_232368f8e5", "--winner", "b", "--by", "agent", "--why", "..."]}`.

## Rows and kinds

A voice row is `engine:id` (`af_heart` is in both `kokoro` and `kokoro-rust`). Every other row is a name from `providers`, and its kind is the first part of the generator kind (`video`, `image`, `music`, `sfx`, `tts`, `stt` ...). A name that is not a row is exit 2.

## `rank duel`

Two voice rows read the same line (at most 200 characters) through `voices --preview`, so its plan, approval, spend cap and `--local-only` hold: a paid voice stops for the approval, and nothing is stored. For each side it stores the file, the length of the sound (`audio_s`), the wall seconds (`wall_s`) and the loudness (`lufs`). A file from the voice cache took no time, so it has no `wall_s`. A side that fails to make its file is stored as a failure of that row. The match has no pick yet. `--plan` is refused (exit 2): `voices --preview ... --plan` shows the plan of each side.

A duel takes voice rows only. A clip or a picture costs more and is made with `make` or `generate`; the pick of 2 such rows is stored with `rank pick --a <row> --b <row> --winner a --why "..." [--prompt "..."]`.

## `rank pick`

`--winner a|b|tie`, `--why` (not empty: what decided it), `--by person|agent|judge` (required, so an agent's pick is never stored as a person's). A second pick of the same match replaces the first, with a `rank` finding that says so. The answer has the match and the new ranking of its kind.

## The order

All matches are in `<data>/rank.json` (`SCRIPTVOX_DATA` or the platform folder). Per row:

- **Win rate**: (wins + ties / 2 + 1) / (picks + 2). One win and one loss are added, as in the clip check pass rate of `row-score.md`: a row with no picks has 0.5, and one lucky pick does not put a row on top. Not Elo: Elo on a few picks depends on their order, and a win rate does not.
- **Quality**: the win rate; on a video row, the mean of the win rate and the clip check pass rate.
- Then fewer failures (share of duel sides not made), then the lower price per second (`row_score` for a 5 s clip; a free voice is 0; a paid voice is priced per 1,000 characters and has none, so it is last on this part), then the faster row (`takes_s`, else the mean `wall_s` of its duels).

Each row has `place`, `quality`, `win_rate`, `picks`, `wins`, `ties`, `losses`, `made`, `failed`, `clip_checks`, `usd_per_s`, `takes_s`, `mean_wall_s`, `realtime_x` (seconds of sound per wall second), `results` and `confidence`. `results` is the picks or the duel sides (the larger), plus the clip checks. `confidence`: none at 0, low under 5, fair under 20, else good. Only rows with a result are listed; `not_ranked` counts the rest of the kind. With no `--kind`, every kind with a match, and `video` when there are clip checks.

## Not done

- No score from `judge`: its verdict is for one whole video and is not stored per row.
- No words gate in a duel: under `--local-only` there is no speech to text row. The agent can listen with a speech row itself and say so in `--why`.
- No duel for clips and pictures: they are made with `make` or `generate`, then picked with `--a` and `--b`.
- The spend in the ledger is not shown per row.
- No test without network of a duel that makes its files: the duel ran only for real (above).
- `rank.json` has no lock, as `clip-checks.json`: two picks at the same moment can lose one.

## Tests

- `rank::tests`: win rate, ties, the order, a failure ranks lower, the confidence words, kinds.
- `tests/generate.rs` `rank_orders_rows_from_picks_and_clip_checks`: picks and a clip checks file order 2 video rows, the low confidence note, an image row with no clip checks, a voice pick replaced, exit 2 for a bad row, winner, `by`, match or kind, a pick with no `--by`, a duel of video rows and a duel with `--plan`. No network.

## Real run, 3 Dec 2026

Home workstation, CPU, `--local-only`, a debug build (`wall_s` and `realtime_x` below are of that build). The matches are in the owner's data folder, `~/.local/share/scriptvox/rank.json`. Two local voices were ready: `kokoro-rust:af_heart` and `kokoro-rust:am_michael` (one engine, two voices; Python kokoro, piper and espeak are not installed). Three duels:

| Line | af_heart | am_michael | Pick (agent) |
|---|---|---|---|
| Rain fell on the city at night. (7 words) | 2.23 s, -25.6 LUFS, from the cache | 2.48 s, -26.3 LUFS, from the cache | am_michael: 2.8 words/s is nearer 2.5 words/s than 3.1 |
| The new bridge opens to traffic on Monday morning. (9 words) | 3.38 s, 13.87 s wall, -26.1 LUFS | 3.9 s, 14.74 s wall, -27.5 LUFS | tie: 2.67 and 2.31 words/s, both about 0.2 from 2.5 |
| Turn left at the third light, then park near the gate. (11 words) | 3.45 s, 13.99 s wall, -26.4 LUFS | 4.0 s, 14.48 s wall, -27.7 LUFS | am_michael: 2.75 words/s is nearer 2.5 than 3.19 |

The picks are by reading pace only (2.5 words a second, 150 a minute, is a usual narration pace). Loudness did not decide: the master sets it. No person listened. `rank --kind voice` by CLI after the 3 picks: am_michael first (quality 0.7, 2 wins 1 tie, 14.61 s mean wall, 0.27 times real time), af_heart second (0.3), both "low: 3 results", `not_ranked` 208.

Then through MCP (`scriptvox_rank`, `subcommand` duel with `local_only`, then pick, then `{"kind": "voice"}`): a 4th duel of the first line (`m_f9cdd83259`), the same cached files as `m_232368f8e5`, picked am_michael for the same reason. It counts as one more pick: the same line twice is not checked. Final: am_michael quality 0.75 (3 wins 1 tie), af_heart 0.25 (0 wins 1 tie 3 losses), both "low: 4 results".
