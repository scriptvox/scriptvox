# Dub lines on the source's times (G018, 6 Nov 2026)

`fit.rs` fits only the whole narration, so one long sentence moves every later line away from its picture. Dubbing tools (pyVideoTrans, VoiceStudio, ElevenLabs, Synthesia) keep each line on its source time. The fit steps below came from their behaviour and docs; the picture slowdown came from reading pyVideoTrans's code (see "Slow the picture").

## Brief

`lines: [{"start": s, "end": s, "text": "..."}]` in place of `script`, `script_file` and `scenes`. It needs `base_video`, and it cannot go with `narration`. `duration` defaults to the length of the video. Lines must be in time order, without overlap, inside the video.

## Fit, per line

1. Read each line once and measure its speech (the last word's time, not the file length: a voice file ends in silence).
2. Up to 3 percent over stays as it is. Faster up to `LINE_RATE` 1.10 if that fits the line's own time.
3. Else borrow the gap, up to 0.05 s before the next line.
4. Else go faster, up to `LINE_MAX` 1.25.
5. Past that: exit 3, `SVX_LINES_TOO_LONG`, nothing rendered, and `line_budgets` holds `budget_chars` for every line over. A second read is not paid for until all lines fit.

A voice with a rate (Edge, ElevenLabs) reads the line again at that speed, and `atempo` takes what is left. The open voice takes only `atempo`. `plan` gives the same check from an estimate, as warning `line_fit`. `metrics.lines` reports `ran_s`, `borrowed_s`, `rate_pct` and `tempo`. Both limits are constants in `fit.rs`, set by judgement, not by a listening test.

## Slow the picture (licence backlog row 5, 10 Dec 2026)

When a line is over the limit, the same answer (exit 3, `SVX_LINES_TOO_LONG`) also gives `slow_picture` if slowing the picture under the long lines makes them fit:

- `speed`: the value for `scriptvox edit <base video> --speed ...`, one range per long line, from its start to the next line's start (or the video's end), down to 0.8 at most. `edit --speed` slows the sound with the picture, pitch kept, with its 0.4 s ease at each end.
- `lines`: all the lines on the slowed video's times.
- `map`: source time to new time at each range's ends, for any other time of the brief (cutaways, `captions_second` times).

The agent runs the `edit`, then the same `make` or `dub --lines` on the slowed video with `slow_picture.lines`. The range is picked so the line fits with its speech 3 percent longer than measured, because the second run reads the line at a new rate. Past 0.8, or past 8 long lines, `slow_picture` is `null` and only the budgets remain. `budget_chars` is always given.

From reading pyVideoTrans (`videotrans/task/_rate.py`, commit `f019412d`, GPL-3.0): it cuts each line's shot and slows it with `setpts` to the dub's length, up to a cap, or shares the overrun half and half with the voice's speed-up when both are on; then it lays the later times from each slowed shot's measured length. Ours keeps our fit order (rate, gap, voice limit first) and slows the picture only for what is left, as data through the one time map of `edit --speed`. VoiceStudio, ComeCut and Clips Kitty were not read.

Real run, 10 Dec 2026, Edge English, 3 lines on a 24 s video, line 2 of 83 characters in 3.5 s of room:

| Check | Result |
|---|---|
| First `make` | exit 3, `speed_needed` 1.38, `budget_chars` 75, `slow_picture.speed` `5.000-8.500@0.86` |
| A line of 111 characters (1.81x) | `slow_picture` null |
| `edit --speed` | 24.51 s, the map said 24.503 |
| Picture, by a burned-in source clock | at 9.003 s the source's 8.52 s; at 12.6 s the source's 12.08 s (each within a frame of the map) |
| `dub fv.mp4 --lines` with the same lines | the same exit 3 with `slow_picture` in the answer |
| Second `make` on the slowed video | all lines fit: line 2 at +20 percent rate, 0.53 s borrowed |
| Voice starts (`silencedetect`) | 1.25, 5.21 and 9.25 s: each the line's start plus the voice's 0.2 s lead-in |

## Measured, 6 Nov 2026

The eval's 30 s English promo with its 6 sentence times, Arabic lines, Edge `ar-AE-FatimaNeural`, `base_sound: background`:

| Check | Result |
|---|---|
| All gates | pass; `words` 37 of 39 |
| Line starts in the voice track (`silencedetect`) | each 0.19 to 0.21 s after its `start`, which is the voice's own lead-in |
| Line 3, 3.24 s | rate +15 percent, borrowed 0.208 s, ended 0.05 s before line 4 |
| A line of 157 characters in a 3.24 s line | exit 3, `speed_needed` 5.5, `budget_chars` 35; `plan` warned first with 37 |

Sheet read by eye: the Arabic captions join and read right to left, with the words of the line at that time. Listening was not done by a person.

## The plan's estimate (fault of 6 Nov, fixed 7 Nov)

The plan warned 1.36x on line 3 of the eval promo, and the real read needed +18 percent. The whole-script count rounded 31 letters to 7 words, and a whole-script rate holds pauses that a single line does not. `fit::line_seconds` keeps the fraction, and Arabic on a voice with a rate reads 7.3 letters a second, the slow end of 12 real lines (7.3 to 9.1).

| Check, Edge | Result |
|---|---|
| The eval's Arabic lines, `plan` | no warning, real run needed 1.18x at most |
| Line 3 at 62 characters | `plan` 2.00x, budget 38; `make` exit 3 with 1.89x, budget 41 |
| 6 English lines of 9 to 18 words | no warning, real run needed no rate; 2.7 to 3.9 words a second, so 3.3 stays |

The estimate stays a little high on purpose: a warning is cheap, and `make` measures. Only one video and voice were run. Paid voices and the open voice were not.

## Not done

- The picture slowdown inside one `make`: it is given as data for two calls. The source sound's sync after the slowed span was not measured on this run (its sound had no gaps); it rests on the `edit --speed` tests.
- A paid voice and the open voice: Edge only. The open voice path is `atempo` and did not run on a real line.
- Lip sync with lines, and `tts: none` on real text beyond the test.
