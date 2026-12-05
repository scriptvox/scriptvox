# `scriptvox translate`: the lines of a dub or a subtitle file in another language (1 Dec 2026)

Why: the famous dubbing tools (pyVideoTrans, VideoLingo, KrillinAI, ShortGPT) translate as one step of the tool. In
ScriptVox the agent wrote the new lines of `dub` itself; a person with no agent had no step. Ideas only from their
READMEs; pyVideoTrans is GPL-3.0, no code read.

- `scriptvox translate <file> --to <lang> [--from <lang>] [--terms terms.json] [--out FILE] [--text-row NAME]`.
- The file is a dub line sheet (`scriptvox dub <video> --plan`, or a list of `{start, end, text}`) or an `.srt` file.
  Each line keeps its times and its other fields; only `text` changes (and `lang` when the line has one). An SRT
  keeps each cue's number and time line.
- The new file is `<name>.<lang>.<ext>` next to the old one, or `--out`. It never writes over a file (exit 2).
- A text row translates, 40 lines a call. The prompt asks for the same number of lines in the same order, about as
  short as the source (the dub fits each line to its time anyway), natural spoken words, numbers as numbers. An
  answer with another count, or an empty line, is asked one more time; a second miss is exit 5 (provider, retry) and nothing is written.
- `--terms`: the same file as `dub --terms`. Its words are kept as they are; a warning names each one that is not
  in the new file.
- Same money rules as `write`: `--plan` prints the plan (at most 2 calls a part), a paid or unpriced row needs
  `--approve <plan_id>`, `--local-only` refuses a row on a network.
- `--reflect` (1 Dec 2026, the reflect pass VideoLingo claims; idea only): after each part, one more call gives the
  model each source line with its draft, and asks for the line it would keep (meaning kept, spoken words, about as
  short, terms kept, a good draft kept). Same count rule; if the second pass misses the count twice, that part keeps
  its first lines and a `reflect` warning says how many parts. `metrics.reflect_changed_lines` counts the lines the
  pass changed. Twice the calls in the plan, and the plan id changes with the flag.
- `next` names `dub --lines` for a sheet, `edit --captions-file` for an SRT.
- Not an MCP tool: an agent that uses MCP is a text model and translates the sheet itself. The tool list stays small.

## Tests

Unit (`src/translate.rs`): SRT cues keep their heads; a sheet keeps its times and fields; an answer with another
count or an empty line is refused. Integration (`tests/research.rs`,
`translate_keeps_the_times_and_asks_again_for_a_wrong_count`): a fake text row answers one line short, then right;
2 calls, times kept, the term kept, a second run refuses to write over; then an SRT keeps each cue's number and time line.

Checked by hand, 1 Dec 2026: files in the shape `translate` writes (an Arabic SRT and an Arabic sheet) go through the two `next` steps, `edit <video> --captions-file x.ar.srt --plan` and `dub <video> --lines x.ar.json --lang ar --plan`, both ok.

Test `translate_reflect_rewrites_the_draft_in_a_second_pass`: one draft call, one reflect call that sees the pairs,
the rewritten line kept, 1 line counted as changed.

## Real run, 2 Dec 2026

A k8s Job on a GPU cluster (one HAMi share of an H100, 24 GB), Qwen3-4B-Instruct-2507 (Apache-2.0, open weights) behind a
small OpenAI-compatible server on 127.0.0.1 in the Job, and the release binary of `scriptvox`. A 10-cue English SRT
to Arabic, with `--terms` (ScriptVox, Corniche):

- Plain: 1 call, 5 s, 10 cues, every time line kept, ScriptVox kept; gate `terms` warned for Corniche (the model wrote
  it in Arabic letters, which a person may want).
- `--reflect`: 2 calls, 10 s, 3 lines changed. One fix was right (a verb's gender); two made the line worse: one
  dropped the subject ("the fishermen"), one put the English quote "Come early," back. Fixed after the run: a reflected line that leaves more
  source words than its draft is not taken (the draft stays), and gate `untranslated` warns for a line in a target
  with its own script that still has 2 or more source words. Unit test `source_words_left_in_a_line_are_counted`,
  and the fake-row reflect test now has a rewrite with source words that must keep its draft. The same Job again with
  the fixed binary: line 7 kept its Arabic draft, 2 lines changed (not 3), no `untranslated` finding.
- The Arabic of a 4B model is understandable but has wrong words (for example "catch of the day" and "spices"). The
  tool cannot judge word choice; a person reads the lines, or a larger text row is used.

## Not done

The guard catches only source words left in a line: a rewrite that drops a word or changes the meaning is not
caught (line 2 of the real run). No check that the new line fits its time: `dub` checks that, per line.
