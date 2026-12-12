# write: a short drama to a recap (`write --remix <video>`, 2 Dec 2026)

NarratoAI (MIT) has "short-drama remix": a recap that keeps parts of a drama under a new narration. Read: its README
feature line only, no code. Own design and code. Scorecard row "Short-drama remix".

Agent call: `scriptvox dub drama.mp4 --plan --json`, then `scriptvox write --remix drama.mp4 --duration 60 --out
recap.json --json`, or the MCP tools `scriptvox_dub` with `{"input": "drama.mp4", "plan": true}` and `scriptvox_write`
with `{"remix": "drama.mp4", "duration": 60, "out": "recap.json"}`. Then `scriptvox make --brief recap.json`.

## What it does

- In: the video, and its timed lines. `--lines <file>`: a dub sheet (`{"lines": [{"start", "end", "text",
  "speaker"}]}` or a list) or an SRT. Default: `.scriptvox/dub/<video name>-lines.json`, the sheet that `dub <video>
  --plan` writes. No sheet: exit 2, and the fix names that command. `--duration` is the length of the recap (default
  60 s, 10 to 600). `--lang`, `--tts`, `--text-row`, `--plan`, `--max-spend`, `--local-only` as in `write`.
- Out: one brief that `make` runs. Each kept part is one scene: `media` (the video, relative to the brief),
  `media_from`, `media_to`, `sound: under` (the drama's own sound 12 dB under the new voice, `scene-clip-sound.md`)
  and `script` (the new voice-over). Plus `lang`, `hook` and `tts` when given, and no `duration` (see "Length"). The result has `kept`
  (each part's times) and `metrics.kept_s`, `source_s`, `parts`, `words`.

Why scenes and not `edit --keep` or `base_video`: `edit --keep` cuts but has no new voice, and `base_video` plays the
whole video on its own times. Scenes with `media_from` and `media_to` cut and narrate in one `make`, with one plan.

## How

1. The code reads the lines (in time order, `start` < `end`), at most 600 lines and 40,000 characters, and probes the
   video's length with FFmpeg. A file that FFmpeg cannot read is exit 2. With no FFmpeg it takes the end of the
   last line, and says so in a `source` finding.
2. One call. The model sees the numbered lines with their times and speakers, the target length and the word range.
   It answers `hook` and `parts`, each with `from` and `to` (line numbers) and `script`.
3. The code takes the times from the lines, never from the model: a part runs from the start of line `from` to the
   end of line `to`, cut at the end of the video.

## Checks (an answer that fails one is asked one more time, with the fault)

- Line numbers exist, `from` is not after `to`, every part starts after the part before it ends (in order, no
  overlap), each part is at least 1 s, each script 1 to 600 characters, the brief passes the brief parser.
- Before any call: the video exists, no line starts after its end, the video is inside the brief's folder (the
  brief writes it relative), the out file does not exist.
- Findings, not a second call: the whole length (`fit`), and a part whose voice-over is much longer than the part
  (its clip slows, then holds its last frame).

## Length (2 Dec 2026)

A real run with a 4B model and `--duration 10` kept one part of 4.76 s with a short voice-over. The brief said
`duration: 10`, and `make` stopped with exit 3, `SVX_NEEDS_LONGER_SCRIPT` ("narration is 0.60x the 10.0 s target").
The model picks the parts, so `--duration` cannot be a promise to `make`. Now:

- The brief has no `duration`. Each scene takes the time of its words over its part, as a `base_video` brief does,
  so `make` has no length target the parts cannot fill.
- `--duration` stays the ask: the prompt asks for parts of about that much drama in total, and gives the voice's rate
  (`fit::words_per_s` for the language and voice) as words for each second of a part, so each voice-over fills its
  own part whatever parts are kept.
- The `fit` finding and `metrics.words_target` use the kept seconds (`metrics.kept_s`) at that rate.

Test: `write_remix_keeps_parts_of_a_drama_by_its_lines` is unchanged; `a_remix_brief_asks_no_length_its_kept_parts_cannot_fill`
(`tests/research.rs`, fake text row, needs FFmpeg) answers as the real run did (one part of 4.76 s, 5 words, `--duration
10`): the prompt has the words per second, the brief has no `duration`, and `plan --brief` passes with no length stop.

## Plan and cost

At most 2 calls. The plan id has the hashes of the video and the lines, the duration and the language. `--plan` sends
nothing; a paid row stops for approval as `write` does.

## Tests

Unit (`write_remix.rs`): times from line numbers, order and range faults; a sheet and an SRT give the same lines.
Integration `write_remix_keeps_parts_of_a_drama_by_its_lines` (fake text row): no sheet gives the `dub --plan` fix,
`--plan` sends nothing, parts out of order are asked again, the brief has the right times, a video outside the brief's
folder is refused. With `SCRIPTVOX_FFMPEG` set it makes a 30 s test video, `plan --brief` passes on the brief, and a
file that is not a video is refused; with no FFmpeg the `source` finding is there. MCP:
`typed_args` maps `remix` and `lines`, and `dub` with `{"input": ..., "plan": true}`.

## Not done

- No run with a real model or a real drama yet; no recap was watched by a person.
- No vision: the model picks by the words of the lines only, not by what the picture shows.
- The drama's own voice stays under the narration (`under`); there is no mode that removes the voice from the kept
  parts. (A kept line at full level between narrations: "Drama parts" below.)

Real run, 2 Dec 2026 (Qwen3-4B in a k8s Job): `write --remix src.mp4 --duration 10` kept 0 to 6.22 s with a new
voice-over; the brief has no `duration`; `make` with the open voice: 13 s, ok, 6.33 s, no warning.

## Drama parts (11 Dec 2026, G220)

NarratoAI (MIT since 2 Jul 2026) mixes narrated parts with parts where the original plays alone, and checks the
order. Read: `app/services/short_drama_narration_validation.py` at commit 29a11b6. Own rules and code
(`docs/provenance/remix-drama-parts.md`).

- The model may answer a part as `{"from": 4, "to": 4, "drama": true}` with no script: the drama speaks for itself.
- The brief scene is `seconds` (the part's length), `media`, `media_from`, `media_to` and `sound: keep`: the
  drama's sound at the voice's level, with no voice-over to duck it (`no-words.md`, `scene-clip-sound.md`).
- Checks (a fault is asked once more): the first part has a script, so the recap opens on the new voice and its
  hook; a drama part has no script; at most two drama parts follow each other.
- `kept` marks such a part `"drama": true`. The words target and the `fit` finding count only the parts with a
  voice-over.
- `write --narrate` and `--documentary` use the same check with drama parts off: a film's commentary keeps a
  voice-over on every part.

Test: unit `a_drama_part_plays_the_drama_after_a_voiced_start_and_never_three_in_a_row`. Not run with a real model
or a real drama yet.
