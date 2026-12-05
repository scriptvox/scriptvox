# `scriptvox captions <run>`: the caption editor for an agent (agent-first, 2 Dec 2026)

Calls: CLI `scriptvox captions r_ab12cd --text 2="New words" --time 4=7.9:9.6 --wait --json`; MCP
`scriptvox_captions {"run": "r_ab12cd", "text": ["2=New words"], "time": ["4=7.9:9.6"], "wait": true}`.

The caption edits of the `serve` page are a command first, as `timeline` is for scenes; the page calls the command.

- With no edit: the run's cues as JSON, each with its number, start, end, text (`\n` breaks a line) and its words with
  their times. The cues come from the run's `captions.srt`, the word times from its `words.json` (the voice's times
  when a cue's words are as many as its text's words, else spread over the cue by letters).
- Edits, by the cue numbers of the run (they never shift): `--text 3="..."` (`\n` breaks a line), `--time 3=1.2:2.8`
  (the words move and stretch with the cue), `--split 3@1.9` (the words said before 1.9 s go to the first part),
  `--merge 4` (cue 4 and the cue after it; `--merge 3 --merge 4` joins 3, 4 and 5), `--remove 5`. Order: text and
  time, then splits, merges, removes.
- Refused (exit 2, nothing written): a cue number out of range, an end before its start, two cues that overlap, a
  split outside its cue or with no word on one side, empty text (use `--remove`), the last cue merged, a cue removed
  and merged, two edits of one kind on one cue, no cue left.
- How the edits are applied: the run's video has its captions burned in, so `edit --captions-file` on it would show
  old and new captions together. So the command writes `scriptvox-out/<run>-captions.srt`, a cue file
  `scriptvox-out/<run>-captions.json` (cues with word times) and the brief `scriptvox-captions.json` (the run's brief
  with `captions_file`), then runs `resume <run> --brief scriptvox-captions.json`: a child run, in the background
  (`--wait` to wait), with the plan and the approval of a paid change as `resume` has them. The answer is `resume`'s
  with command `captions`, plus `captions_srt` and the edited `cues`.
- Brief `captions_file` (any brief): a cue file of `captions` or an SRT of your own, inside the project. Each cue is
  one caption page, its lines wrapped to the frame. The voice's words still drive scenes, cards, chapters and the
  listen; only the captions (`captions.ass`, `.srt`, `.vtt`) change. A cue file records the spoken words it was made
  for: a later run with other words (a `timeline --text`) does not burn it, and gives a `captions_file` warning.
- `serve`: `GET /v1/runs/<id>/captions` runs `captions <id>`; `POST /v1/runs/<id>/captions` with `{"text": {"3":
  "..."}, "time": {"3": [1.2, 2.8]}, "split": {"3": 1.9}, "merge": [4], "remove": [5]}` runs the command with typed
  arguments (no shell), plan first like `timeline`. The page shows the run's sound as a picture (`files/wave`, the
  same picture as `review --edit`) with a box per cue at its time, and a row per cue: start, end, text, remove.

Not done: CJK cues (the words of a cue are split at spaces), pages longer than the style's line count are not
broken into more pages, the page has no drag on the waveform and no split or merge (the CLI has them).

## Tests and real run

Unit `cues_keep_the_voice_times_and_edits_use_the_run_numbers`, `the_cue_file_refuses_other_spoken_words`.
`tests/captions_edit.rs`: a `tts: none` run, two cues edited, the child's `captions.srt` equals the saved SRT and an
untouched cue keeps its `\k` times. `tests/serve.rs` `serve_reads_and_edits_captions_through_the_command`.

Real run, 2 Dec 2026, local `tts: kokoro-rust`: run `r_d89d12` (3 scenes, 4 cues). `captions r_d89d12 --text
"2=EDITED: the first line, fixed." --time 4=7.9:9.6 --split 3@6.0 --wait` made `r_d89d12.1`: its `captions.srt` is the
saved SRT byte for byte, the split halves keep the voice's `\k` times. `snapshot --at 3.5,6.5,8.5`: the new words,
once (no old caption under them), the second half of the split, the retimed last cue. The MCP call
`scriptvox_captions {"run": "r_d89d12.1"}` listed the 5 cues. The `serve` page, in headless Chrome: the waveform with 5
cue boxes and the 5 rows, no page error.
