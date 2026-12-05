# Row score: pick a video row by price, speed or quality (2 Dec 2026)

Scorecard row OpenMontage "Scored provider choice". Before this, `make` took the cheapest video row that fits a scene and can run, and the plan said why (`picked:`). Now each row has a score from what this machine already knows, and the brief says which part decides.

Agent call: CLI `scriptvox providers --kind video --ready --rank --prefer speed --json`, then `scriptvox make --brief b.json --plan --json` with `"prefer": "speed"` in the brief. MCP: tool `scriptvox_providers` with `{"kind": "video", "ready": true, "rank": true, "prefer": "speed"}`, then `scriptvox_plan` or `scriptvox_make` with `{"brief": "b.json"}`.

## The score parts

- **Price**: the cost of the clip the scene asks for (`cost(duration_for(want))`), and that cost per output second.
- **Time**: `takes_s`, the measured seconds for one clip on the row. A row with no `takes_s` is "time not measured".
- **Checks**: how many clips of the row passed `gates::clip_check` on this machine, of how many were checked. `make` and `generate` count each new clip they check in `<data>/clip-checks.json` (`{"row": [passed, failed]}`; the data folder is `SCRIPTVOX_DATA` or the platform folder). A clip from the store is not counted again. A clip with no FFmpeg is not checked, so it is not counted.

The pass rate adds one pass and one fail: (passed + 1) / (checked + 2). A row with no checks has 0.5, and one lucky clip does not put a row on top.

## Brief `prefer`

- `price` (default): the cheapest row. The same pick as before, in the same order (a stable sort on the same cost).
- `speed`: the shortest `takes_s`. A row with no measured time is last.
- `quality`: the highest pass rate.

A tie goes to the cheaper row. Another word stops the plan with exit 2 (usage). `prefer` acts only on a `generate` scene with no `model`, and only on video rows; a still and a first frame keep the cheapest image row.

The plan's `picked:` text names the best word (cheapest, fastest, best checked; when no row that fits has a measured time or a checked clip, it is cheapest and the text ends with "prefer speed: no row that fits has a measured time, so price decided"), the next row and its price, and the parts of the picked row, for example `picked: the fastest of 8 rows that fit this scene and can run now; next: grok-imagine at $0.25; score: $0.50 for 5 s ($0.100/s), takes about 20 s, clip checks 3 of 4 passed`.

## `providers --rank`

`--rank` sorts the `generators` list best first by `--prefer` (default `price`), rows that cannot run last, and adds `score` to each row: `seconds`, `usd`, `usd_per_s`, `takes_s`, `checks_passed`, `checks`, `pass_rate`. The price is for a 5 s clip. `--prefer` needs `--rank`. It is the order `make` picks by, so an agent can read the list and set `prefer` or `model`.

## Not done

- No score from a judge or from a person: the quality part is the clip check only (length, shape, motion).
- The counts file has no lock: two clips checked at the same moment can lose one count.
- `--rank` prices a 5 s clip; `make` prices the length of the scene.
- `prefer` is a field of the brief: `resume --brief` and `timeline` keep the parent's when the new brief leaves it out, as `seed`.

## Tests

- `row_score::tests`: the pick under each `prefer`, ties, unknown time and checks, the words.
- `tests/generate.rs` `prefer_picks_the_row_by_price_speed_or_quality`: fake rows, a counts file and one `takes_s`; the default pick is unchanged, `speed` and `quality` pick other rows, `providers --rank` lists the same first row, a bad word is exit 2. No network.

Real run, 2 Dec 2026 (k8s Job on a GPU cluster, gen server in the Job): 3 real FastWan clips recorded 3 passed clip checks for
`fastwan22-self` in `clip-checks.json`. `providers --kind video --ready --rank`: with `--prefer speed` and `quality`,
fastwan22-self (35 s measured, 3 of 3 checks) ranks before wan22-ti2v-5b-self (226 s, no checks); with `price` both are
$0. A brief with `prefer: quality` plans its clip on fastwan22-self, "the best checked of 2 rows".
