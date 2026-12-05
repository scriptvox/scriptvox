# `scriptvox lyrics`: song words in the song plan (Trend Suite stage 1, 21 Nov 2026)

Why: a song people remember has a short hook, the same chorus 3 or more times, and words in the dialect of its
listeners. A music row sings whatever words it gets. This command writes and checks those words first.

- `scriptvox lyrics --about "<what the song is about>" [--mood romantic] [--lang ar] [--style rules.txt] [--out song.txt] [--gulf-g] [--text-row X]`:
  a text row writes lyrics as JSON. `--style` is a text file (at most 2000 bytes) of more rules: a dialect, a form,
  words to use. Its lines go before the plan rules, and its hash is in the plan id. The code checks them. One answer that misses a plan rule is asked again
  with the rules it missed (at most 3 calls). The best answer is kept, and each missed rule is a `warn` finding.
- `scriptvox lyrics --check <file>`: checks words that exist. The file is JSON from this command, or `[verse]` text
  (the format of a music row). Exit 3 when a rule fails.
- `--out` writes the `[tag]` text that a music row takes, and the full JSON (with `scan`) next to it. It never writes
  over a file (exit 2).
- `--gulf-g` writes ق as گ in the sung text (Emirati singers say "galb"). Off by default. Takes decide it,
  by ear: speech to text does not tell ق from گ (21 Nov 2026).
- Same money rules as `write`: a paid or unpriced text row needs `--approve <plan_id>`; `--plan` prints the plan.
- Off by default: no other command calls it.

## The lyrics JSON

`{"title": "...", "sections": [{"tag": "verse", "lines": [{"text": "...", "scan": "..."}]}]}`. `text` is sung, in
Gulf spelling, with no short vowels. `scan` is the same words with full short vowels and sukun, as an Emirati
singer says them. Only the check reads `scan`.

## Rules

| Rule | Target |
|---|---|
| `chorus_repeats` | 3 or more `[chorus]` sections |
| `chorus_same` | every chorus has the same words |
| `hook_short` | the first chorus line has 1 to 6 words |
| `hook_early` | at most 32 words before the first chorus (the hook in the first 30 s at about 1.5 sung words a second after an 8 s intro) |
| `pre_chorus` | a `[pre-chorus]` right before the first chorus (the build) |
| `lift_before_last` | a `[bridge]` right before the last chorus (the lift) |
| `scan_matches` | each `scan` has the letters of its `text` (marks and spaces left out) |
| `rhyme` | in each section of 2 or more lines, 75 % of the rhyme letters are the same |
| `meter` | in each scanned section, 75 % of the verses (pairs of lines) scan in one meter with a PyArud score of 0.7 or more |

Rhyme letters: PyArud's rawi of each verse when the section has `scan`, else the last letter of each plain line.
Meter needs `scan` on every line of a section. With no `scan` the meter is not checked, and `rules.note` says so.

## Meter: PyArud

PyArud 1.0.0 (MIT, PyPI, read 21 Nov 2026) runs unmodified in the Python worker as the tool `lyrics.meter`. It knows
the 16 classical meters. Nabati poetry has its own meter names but scans on the same feet, so the rule is "one meter
per section", not a Nabati meter name. It needs the short vowels: on 21 Nov 2026 a vocalised dialect verse scored
0.83 and the same kind of verse in plain text 0.34. Ashaar (no licence) is not used.

## Proof before it is on by default

A poet-labelled verse set (with meter names) and a listener check of written songs. No poet labels yet.

Tests: 4 unit tests in `src/lyrics.rs` (the plan rules pass on a song in the plan; each missing part fails its own
rule; mixed rhyme and mixed meter fail; Gulf spelling), `check_finds_the_missing_parts_of_the_song_plan_and_writes_gulf_spelling`
in `tests/lyrics.rs`, and 3 tests of `lyrics.meter` in `python/tests/test_lyrics_meter.py`. Not run: a text row
writing real songs (no paid call was made).
