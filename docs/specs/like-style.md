# Style and roles from a reference: `analyze --like --style` (2 Dec 2026)

Gap: OpenMontage reads a reference video's pace and style. `analyze --like` (`like.md`) read the shape and the pace,
and from one vision request only the look, the caption kind and a shot prompt. It had no caption place, size, box or
colours, no cards and no roles. Ideas only from OpenMontage (AGPL, no code read or copied); our own design and code.

CLI and MCP, one line: `scriptvox analyze ref.mp4 --like new.json --style --json`; MCP `scriptvox_analyze` with
`{"input": "ref.mp4", "like": "new.json", "style": true}`. Add `--plan` (MCP `"plan": true`): nothing is sent.

## What it does

1. Frames: one per 2.5 s, 2 to 8, at the middles of equal parts of the video, 512 px wide. They do not follow the
   cuts: a video of cards over one moving background has no cuts (the test reference has 1 shot at the default
   threshold), but its parts still change.
2. One request to the user's vision service (the `judge` service), with one retry when the answer is not valid. The
   model answers with words from fixed lists only, and the code builds every field:
   - `subject` (12 words at most), `look` (the 8 looks of a brief), `light` (10 words at most);
   - `background`: 2 colours as `#RRGGBB` for a plain or gradient background;
   - `captions` (pop, karaoke, reveal, none), `caption_at` (bottom, middle, top), `caption_size` (small, normal,
     large), `caption_box` (true or false), `caption_case` (upper, lower, mixed), `accent` (the lit word's colour).
     `caption_size` and `caption_case` are replaced by the measured values (step 3) when the frames show captions;
   - per frame: `role` (hook, explain, proof, call_to_action, broll), `card` (none, title, list, steps, diagram,
     stat, quote, chart, lower_third, table, other), `picture` (plain or footage) and, for footage, a prompt.
   A word outside its list, a wrong frame count or a colour that is not `#RRGGBB` makes the answer not valid. Text
   before the JSON (a thinking part, with braces in it) is allowed: the first JSON object after `</think>` is read.
3. Measured, not guessed (3 Dec 2026): caption size and case come from 12 RGB frames (short side 720 px, the
   middles of equal parts), with no model. The model got both wrong in both runs of 2 Dec. Ink is light pixels
   (luma 150 or more) in the rows where the captions sit for `caption_at` (the model's word, else bottom); a line is
   a run of such rows. The renderer draws captions at 84 px on a 1080 px short side, times 27/20 for pop and 6/5
   for reveal, times 4/5, 1 or 5/4 for small, normal and large. One line's box is 4/3 of that size (the box adds a
   sixth above and below); two lines are the size apart, baseline to baseline; with no box, the ink from the top
   to the baseline is about half of it. A frame whose reading is not 60 to 200 percent of normal is left out
   (footage or a card), a row light over 60 percent of its width is a light picture, not letters, and fewer than 3
   frames give no measure (the model's words stay). Pop is one short line (64 percent of the short side at most):
   when a quarter of the frames or more show two lines or a wide line the kind is `lines`, so one card or one long
   word does not change it. The kind's factor is 27/20 for pop, else 1, or 6/5 when there is no box and the model
   said reveal. The upper median over the frames is used (pop grows from 85 percent in its first 120 ms), and the
   nearest of 80, 100 and 125 percent is the size. The brief's `captions` follows the kind, so the size is named
   for the kind the brief gets: pop when the measure says pop, karaoke when it says lines and the model said pop. Case:
   capitals fill their whole height, so the dense band (rows with 40 percent of the line's most ink) starts at the
   top of the ink; lower case has it at the x-height under thin ascenders. 9 lines in 10 like that is `upper`,
   else `mixed`. Shape cannot tell lower from mixed, so `lower` is never measured. There is no OCR in the tool.
   `style.measured` has the size, its percent, the case, `kind` (pop or lines), `box` and the frame count. With no
   vision service (4 Dec 2026) `--style` still writes a brief, as plain `--like` does: one scene for the whole
   video and only the measured caption fields (kind, size, case, box), a `like` warn finding that names
   `SCRIPTVOX_VISION_URL`, and `style.measured` and `style.missing`. `--concepts` stays exit 10 with no file.
4. Scenes: frames in a row with the same role, card and picture are one scene. Words from the speech row go to the
   scene that holds the middle of their sentence (as `like.md`); with no words, a placeholder with a word count.
5. The brief: each scene gets its card (title, list, steps and diagram in a form the brief takes, with words to
   replace; the other kinds become a title), a `generate` prompt only for footage, and a `note` with its role. Then
   each style field is added only when `Brief::load` still passes with it: `look`, `background`, `captions`,
   `caption_size`, `caption_box` (0 when there is no box), `caption_case` (when not mixed), `accent` (needs contrast
   3 on the caption box), `caption_at` last (a card takes the middle and the top, so a brief with cards refuses
   it). A field left out is a `like` finding that says why. `light` is in the result only. Brief `caption_case`
   (3 Dec 2026): `upper` or `lower` cases the caption words before the lines are measured; cards, the hook and
   `words.json` keep the script.
6. The result: `style` (every field read, and the scenes with start, end, role, card and picture), `artifacts.brief`,
   `metrics.vision_calls`. No vision service: the measured brief (step 3); with `--concepts`, exit 10. `--plan`: `metrics.vision_calls_at_most` 2 and
   `speech_calls`, nothing sent, no file.

## Tests (no network)

`like_style.rs` unit tests: a reply after a thinking part, each word checked, scene merging, a dark accent and a
`caption_at middle` with cards both left out, every card kind loads, measured `upper` goes into the brief. The
measure on synthetic frames (blocks of ink in a box, as the renderer places them): pop normal with mixed case,
karaoke large in capitals on 2 lines, the same height read as pop normal on one short line and karaoke large on two,
small with no box, one two-line frame in 12 stays pop, the model's karaoke, large and lower become pop, normal and
mixed, and no captions, a light picture or fewer than 3 frames give nothing (the model's words stay).
`tests/like_style.rs`: a 10 s gradient video and a fake vision service whose first answer has a role not in the list: asked again, 4 frames sent,
the brief has the fields, `caption_at` left out with a finding; `--plan` sends nothing; no service gives exit 10.

## Real run (2 Dec 2026)

Reference: a 20 s 9:16 ScriptVox video of title, diagram and list cards over a moving green gradient, pop captions
in a dark box with a yellow lit word (`r_b82290`). Its own recipe (in the MP4) is the truth: background `forest`,
captions `pop`, `caption_at` and `look` not set (bottom, natural), the default yellow accent, a `hook` title, 4
scenes (the first two titles in scene 2, a diagram, a list). Vision service: Qwen3.8-27B on the owner's GPU service.

Two runs of `analyze ref.mp4 --like <file> --style`, the same prompt, about 23 s each with the speech row:

- Right in both: a plain background, its colours `#1A3A2A,#4A7A3A` (the forest gradient), captions in a box, bottom,
  accent `#F5E100` or `#F5E642` (the yellow), a title at the start as the hook, a diagram, a list at the end.
- Changed between runs: look `cool` then `natural`, captions `pop` then `karaoke`, 5 then 6 scenes (the second run
  saw the "Drains overflow" title, the first did not). The "Hard ground" title at 3.75 s was missed in both.
- Wrong in both: `caption_size` large (normal), `caption_case` lower (mixed). The subject was "green roofs" in the
  first run, "rain gardens" in the second; with words from the speech row the concepts do not use it.
- `plan` passes on the brief; a concept made from it looks like the reference (`like-concepts.md`).

## Real run of the measure (3 Dec 2026)

9 ScriptVox references, 10 s, 9:16, pop or karaoke captions in the default box over the forest gradient, made
with `make --local-only --tts kokoro-rust`; their briefs are the truth. Then `analyze ref.mp4 --like x.json --style
--local-only` with no vision service (the lab server was down): exit 10, and `style.measured` from the frames only. All 9
right on size, and case right where shape can tell it:

| Reference | Truth size, case | Measured size (percent), case, kind |
|---|---|---|
| pop, large, as written | large, mixed | large (124), mixed, pop |
| pop, normal, as written | normal, mixed | normal (98), mixed, pop |
| pop, small, script in capitals | small, upper | small (78), upper, pop |
| karaoke, large, as written | large, mixed | large (125), mixed, lines |
| karaoke, normal, script in capitals | normal, upper | normal (100), upper, lines |
| karaoke, small, as written | small, mixed | small (80), mixed, lines |
| karaoke, normal, brief `caption_case` upper | normal, upper | normal (100), upper, lines |
| pop, large, brief `caption_case` lower | large, lower | large (124), mixed, pop |
| the 2 Dec reference `r_b82290` (pop, cards, hook) | normal, mixed | normal (98), mixed, pop |

The `caption_case` lower row is the known limit: lower case reads as mixed. The 2 Dec reference (pop, normal, with
title, diagram and list cards) was read as large by the model; the measure reads normal (98), the cards do not count.

With a vision service: a local canned service (no network, `--plan` first: nothing sent) that answers karaoke,
large and lower for every reference. On `r_b82290` the result and the brief say pop, normal (no field) and mixed;
on pop small in capitals the brief gets `caption_size` small and `caption_case` upper; on karaoke large it keeps
karaoke and gets `caption_size` large. Not run: footage behind the captions, captions with no box, `caption_at`
middle or top, a wide frame, another font or script (the ratio is the Latin font's).

Skipped: music style, the font, and text that moves. Add when an eval asks for them.
