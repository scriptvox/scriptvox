# `scriptvox dub` (G019, 6 Nov 2026)

Dubbing tools (studied by behaviour and public docs: pyVideoTrans, ComeCut, HeyGen, Adobe) give one step from a video to its dub. No code was read for this. The agent writes the words: there is no text model inside.

- `scriptvox dub <video> --plan`: the source's sentences from `analyze::transcribe`, as `lines` in the envelope and in `.scriptvox/dub/<stem>-lines.json`. Each has `start`, `end`, `text` and `room_s`. It costs nothing with a free speech row. With only a paid one it asks for `--approve` first (`paid-speech-rows.md`).
- A ScriptVox video (its recipe is in the file) gets no sheet: `--plan` stops before speech to text with the `base_text` warn and `next` `scriptvox explain <video>`. The better route is to make it again in the new language with `resume --patch` (`lang`, `scenes`), because the recipe holds the exact words and the burned captions would sit under the new ones. `dub --to` still goes on to the dub (7 Dec 2026).
- `scriptvox dub <video> --lines ar.json --lang ar [--plan] [--tts] [--voice] [--base-sound] [--lipsync] [--out]`: writes one brief with the `lines` field of `dub-lines.md` and runs `make` on it, so there is one plan, one cost and one `--approve`. Fit, budgets and gates are those of `dub-lines.md`.
- `--base-sound` defaults to `background` when a free stem row has a key, else `none`.
- Frame: the nearest shape within 5 percent, because video models give shapes such as 1280x704. Further off: exit 2, with `edit --reframe` as the fix. `make` renders that frame, then `finish` scales and crops back to the source size. Up to 5 percent of the edges can go. Gate `source_size` fails with exit 3 when the sizes differ.
- One line again: the voice cache holds each line by text, so a changed line is the only one read again. The picture is rendered again.
- `--lipsync`: only a free row. A paid one would need a second plan, so `dub` says no row instead. The row returns the voice alone, so the full mix goes back on its picture. It runs after the captions are burned in, so it works on the captioned picture.

## Measured, 6 Nov 2026

The eval's 30 s promo, 1280x704, Arabic lines, Edge `ar-AE-FatimaNeural`:

| Check | Result |
|---|---|
| `--plan` sheet | 2.8 s, 6 lines, cached transcript from an earlier run of this source |
| `--lines --plan` | exit 0, $0 |
| Full run with `background` | 45 s, all 9 gates pass, output 1280x704 |
| A changed line 44 characters long | 2.4 s, exit 3, `budget_chars` 42: the budget works, and the 5 other lines came from the cache |
| A changed line that fits | 44.5 s, all gates pass, line 5 runs 3.2 s |
| Full run with `--lipsync` on `latentsync-16-self`, default `background` | 9 min 50 s, $0, all 9 gates pass, 1280x704, 30.00 s, sheet read by eye: captions and face are right |
| `--lines` file with an empty list, or with no list | exit 2, "has no lines" |

Measured faults, not fixed: `plan` warned that line 3 runs at 1.36x, and the real rate was +18 percent with 0.189 s borrowed. The warning is too high on this line.

## Not done

- A person did not listen. A person did not watch the mouths: a still sheet cannot show that they match the words.
- The picture slowdown of G018.
- `--detach`: `dub` runs in the foreground.

## Change the voice, keep the pace (2 Dec 2026)

OpenFilm calls it "Change voice" (idea only). `dub` already does it, with no translation: `dub <video> --plan` writes
the video's own lines on their times, and `dub <video> --lines <that sheet> --voice <another>` says the same words in
the new voice, each line on its own start, the pauses kept. Real run, 2 Dec 2026, local only: a 10 s video in
`am_michael`, sheet by the local speech to text, then `af_heart`; heard again by speech to text, the lines start at
0.00 and 6.18 s (source 0.02 and 6.20 s) and end inside their room (4.94 against 5.52 s, 9.98 against 10.14 s). The
feeling of the source voice is not carried over: the new voice reads in its own way.

## End to end, 2 Dec 2026 (k8s Job on a GPU cluster, open weights only)

One Job on one GPU node (HAMi share, 47 GB) with the audio gen server (Chatterbox, faster-whisper large-v3) and a small
text server (Qwen3-4B-Instruct-2507) on 127.0.0.1. A source made by the tool (English, a tool-made voice), then:

1. `dub src.mp4 --plan`: 2 timed lines from speech to text.
2. `translate <sheet> --to ar --from en`: 1 call, 1 s, times kept.
3. `dub src.mp4 --lines lines.ar.json --lang ar --voice chatterbox-ar --voice-sample sample.wav --base-sound none`
   (the sample is the source's own tool-made voice, with its consent record): 16 s, ok, the Arabic in the cloned
   voice; findings `cloned_voice` and `base_text` (the source had burned captions), both right.

The 4B model's Arabic dropped "the fishermen" and used a wrong word for "catch"; a person reads the lines between
steps 2 and 3, or a larger text row is used. Run twice, the same result. Review folder item 31 has the source clip; the dubbed clip was cut in transfer both times (the log stream dropped), so it is not there.


## One step: `dub <video> --to <lang>` (2 Dec 2026)

pyVideoTrans and VideoLingo go from a video to its dub in one step (idea only, from their READMEs; no code read).
Before this, ScriptVox took three commands: `dub --plan`, `translate`, `dub --lines`.

- CLI: `scriptvox dub talk.mp4 --to ar [--from en] [--text-row NAME] [--terms t.json] [--voice V] [--voice-sample s.wav] [--lipsync] [--base-sound none] [--plan] [--approve <plan_id>] --json`.
  MCP: tool `dub` with `{"input": "talk.mp4", "to": "ar", "plan": true}`, then the same with `"approve": "<plan_id>"`.
- It runs the sheet (speech to text of the source), `translate` of the sheet with the text row, then `dub --lines`
  on the translated file. Each step keeps its checks: gates `untranslated` and `terms`, the line budgets, `source_size`.
- One plan, one approval. The plan has three stages, each with `cost_usd` and `cost_is`:
  - `speech`: exact. The row and the audio are known before anything is sent.
  - `translate`: an upper limit from the text row's prices (`translate --plan` on the lines).
  - `voice`: an upper limit: the `make` plan of the dub of the source lines, times 1.5 (a translation can be longer).
  With a free speech row the sheet is made at `--plan` time, so the text and the voice are priced on the real lines.
  With a paid speech row the real lines come only after the approval, so the plan prices a stand-in of fast speech
  (20 characters a second, a line each 2 s) over the whole video.
- A plan that costs money, or a text row on a network with no price, needs `--approve <plan_id>`: exit 4, and nothing
  is sent before it. At run time each step makes its own plan again and runs on its own id. A step that comes out
  above its part of the approved plan stops with exit 4, sends nothing, and names the command to run that step alone.
- The result names three files: `artifacts.lines` (the sheet), `artifacts.translated` (`.scriptvox/dub/<name>-lines.<lang>.json`)
  and `artifacts.video`. To fix a line, change its `text` in the translated file and run `dub --lines` with it, as
  `next` says. `dub --to` again takes the translated file as it is when its lines start where the sheet's lines start
  (`metrics.translated_reused`, no text call); a file that does not match is not written over (exit 2).
- A step that fails returns its own envelope as `dub`, with the files made so far.
- `metrics`: `speech_cost_usd` (the plan's price; a rerun reads the same job and counts it again), `text_cost_usd`
  (spent), `voice_cost_usd` and their sum `cost_usd`.

- Lines the voice reads too long (2 Dec 2026). A real run stopped at step 3 with exit 3, `SVX_LINES_TOO_LONG`, and the
  fix "Cut each line in `line_budgets` to its `budget_chars`". In the one step the tool now does that itself, once:
  - The text row gets one more call (`translate::shorten`) with exactly the lines of `line_budgets`, each with its
    text and `max_chars` = `budget_chars`: keep the meaning and the terms, answer the same count.
  - The first translation moves to `<name>-lines.<lang>.long.json`; the translated file gets the cut lines and keeps
    the others. A rerun of `dub --to` takes the cut file as it is, with no call.
  - The dub step plans again and runs again on the new file. `metrics.shortened_lines` lists the lines cut.
  - Still over: the same exit 3 and `SVX_LINES_TOO_LONG`, with `artifacts.lines`, `artifacts.translated` (the cut
    file) and `artifacts.translated_long` (the first). No second cut ask.
  - Price: the `translate` stage holds the extra call as two of its largest calls (`cost_is` says so). The cut call
    runs on its own plan id and is held to what is left of the translate part; above it, exit 4 and nothing is sent.
    The first voice read counts against the voice part. More than 40 lines to cut: no ask, the first stop stays.

Test (`tests/generate.rs`, `dub_to_asks_the_text_row_once_to_cut_a_line_the_voice_reads_too_long`): a 1 s video, the
stub voice at 0.35 s a word, and fake text answers in order. A 6 word line, then a 1 word line: two text calls, the
dub is made, the translated file has the short line. Long twice: exit 3, four calls in all, the three files named.

Test (`tests/generate.rs`, `dub_to_runs_speech_translation_and_voice_on_one_approval`): a paid speech row on the fake
queue and a fake text row on loopback. `--plan` gives the plan id and three stages; without the approval, or with
another id, exit 4 and no submit and no text call; with it, one submit and one text call, the three files; a second run
takes the translated file again with no call.

Not done: no real run of `dub --to` itself (the three steps ran for real on 2 Dec, above). `--reflect` of `translate`
is not offered here. No test of the free speech row path (sheet made at `--plan` time). The 1.5 margin of the voice part is a fixed guess.

Real run of the one step, 2 Dec 2026 (k8s Job: Chatterbox, faster-whisper and Qwen3-4B in one Job): `dub src.mp4 --to
ar --from en --voice chatterbox-ar --base-sound none`: plan $0 with the stages speech, translate and voice; the run: 30
s, ok. The first try of the day stopped on a too-long Arabic line; after the shortening step the same command shortened
that line itself and made the dub. Finding `base_text` (the source had burned captions) is right.
