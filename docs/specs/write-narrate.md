# write: a voice-over from the frames (`write --documentary <video>`, `write --commentary <video>`, 2 Dec 2026)

NarratoAI (MIT) has "documentary mode from frames" and "film commentary: script and edit from a film". Read: its
README feature lines only, no code. Own design and code. Scorecard rows "Documentary mode from frames" and "Film
commentary: script and edit from a film".

Agent call, one line each:

- `scriptvox write --documentary film.mp4 --tts kokoro-rust --out doc.json --json`; MCP `scriptvox_write` with
  `{"documentary": "film.mp4", "tts": "kokoro-rust", "out": "doc.json"}`. Then `scriptvox make --brief doc.json`.
- `scriptvox write --commentary film.mp4 --duration 30 --tts kokoro-rust --out c.json --json`; MCP `scriptvox_write`
  with `{"commentary": "film.mp4", "duration": 30, "tts": "kokoro-rust", "out": "c.json"}`. Then `scriptvox make --brief c.json`.

Add `--plan` (MCP `"plan": true`) to see the text row, the shots and the vision requests; nothing is sent.

## What it does

- In: a video under the folder of the brief. `--lang`, `--tts`, `--text-row`, `--plan`, `--max-spend`, `--local-only`
  as in `write`. Needs a vision service (the one of `analyze --shots`) and a text row.
- The shots: the cuts of `analyze` (threshold 0.25). A shot under 1.5 s joins the shot before it (too short for a
  sentence). At most 48 shots (8 vision requests); past that, a `shots` finding and the rest is left out.
- The vision service says what each shot shows (`shots::read`, the same request as `analyze --shots`: `what`,
  `camera`, `light`).
- One call to the text row. It sees the numbered shots with their times and what they show, and answers `hook` and
  `parts`, each with `from` and `to` (shot numbers) and `script`.
  - `--documentary`: calm narration of what the viewer sees, and why it is interesting. The parts cover every shot
    in order, with no gap.
  - `--commentary`: an opinion voice (tension, what to watch for, why it matters) over the parts worth it, in story
    order. `--duration` is the length of the kept parts together (default 60 s, at most the video).
- The times come from the shots, never from the model (`remix::build`).
- Out: one brief that `make` runs, the same shape as `write --remix` (`write-remix.md`): each part is a scene with
  `media`, `media_from`, `media_to` and the new `script`; `sound: under` when the video has sound (its own sound 12 dB
  under the voice); `hook` and `tts` when given; no `duration` (the parts and their words set the length). The result
  has `kept`, `shots` (what the vision service saw) and `metrics.shots`, `vision_calls`, `kept_s`, `words`.

Why scenes over the shots and not `base_video`: `base_video` keeps the video's own times and adds pictures over it.
Here the voice decides each scene's time over its own part, and a commentary drops parts. Scenes with
`media_from` and `media_to` do both in one `make`.

## Checks (an answer that fails one is asked one more time, with the fault)

- The checks of `write --remix`: shot numbers exist, in order, no overlap, each part at least 1 s, each script 1 to
  600 characters, the brief passes the brief parser.
- `--documentary`: each part starts where the one before ended, the first at shot 1, the last ends at the last shot.
- Before any call: the video exists and FFmpeg reads it, the out file does not exist, the video is under the
  brief's folder. `--commentary --duration` is 5 to 600 s and at most the video.
- A shot the vision service did not describe: exit 1, no file.
- Room for a thinking part: the text call asks for 8000 tokens more than the words need. A real run with a thinking
  model (Qwen3.8-27B) spent all of 2000 tokens on its thinking and gave no answer (2 Dec 2026).

## Plan and cost

The text row is planned before any vision request, so `--plan` and a stop for approval send nothing. At most 2 text
calls. The plan id has the hash of the video, the mode, the duration and the language. The vision service is the
free service of `judge` and `analyze --shots`.
A text row on a network service with no price stops for approval (exit 4) as in `write`; the real runs below used
a loopback relay to the free service, so the row counted as local.

## Tests

Unit (`write_narrate.rs`): a short shot joins the one before it; a documentary answer with a gap or a missing end
is refused. Integration `documentary_and_commentary_briefs_from_the_shots` (`tests/shots.rs`, needs FFmpeg): one
fake service is both the vision service (its answer has text with braces before the JSON, as a thinking model
gives) and the text row. `--plan` counts 1 vision request and sends nothing; a documentary answer with a gap is asked
again; the brief covers 0 to 10 s on the 4 shots; a video with no sound gets no `sound`; a commentary keeps shots 2
and 4 in order; a `--duration` longer than the video is exit 2; `Brief::load` takes both briefs. MCP: `typed_args`
maps `documentary` and `commentary`.

## Not done

- One test film only: no real documentary footage, no real feature film. No person listened to the voice-over.
- The vision service sees one key frame a shot, a third of the way in. A shot that changes a lot inside is read by
  that one frame.
- The commentary has no line of the film's own speech: it does not read the dialogue (`write --remix` does that).
- The film's own sound stays under the voice (`under`); no mode lets a kept part play at full level between lines.
- The brief has no `aspect`: `make` frames it 9:16 by default and crops a wide film. Give `make --aspect 16:9` for
  a wide film.
- The voice-over runs about 20 % long. The prompt gives words per second, and the model kept to it (72 written
  words for 24 s). `kokoro-rust` reads by letters (`fit::spoken_words`), and the long words of a description count
  88. So the parts slow down to fit the voice (28.9 s over 24 s, 17.2 s over 14 s), with the `fit` finding.
- No MCP client ran the tools; only `typed_args` tests cover the MCP fields.
- A thinking model can take long: the real runs spent 4,230 and 5,693 thinking tokens in under the 180 s a text call
  may take. A slower service can stop at that limit (exit 5).

## Real runs, 2 Dec 2026

Test film: 24 s, 1280x720, 5 shots with hard cuts made with FFmpeg (a fractal zoom, a cellular field in green, a
purple to orange gradient, a 5 s piece of an earlier ScriptVox video with a rain diagram, a black and white
automaton), brown noise as its sound. Vision service and text row: Qwen3.8-27B on vLLM on a lab server (free), the text row
through a loopback relay on this machine (`connect lab27b --url http://127.0.0.1:<port> --text`), voice
`kokoro-rust`.

- `write --documentary story.mp4 --tts kokoro-rust --out doc.json`: 1 vision call, 5 shots read right ("a colorful,
  spiky fractal shape", "a dense field of small, bright green pixelated shapes", "a smooth vertical color gradient",
  "a simple diagram with two dark blue boxes", "a dense, monochrome pattern"). 1 text call, 5 parts that cover 0 to
  24 s, 88 words (a `fit` finding: target 72). `plan --brief doc.json` passed. `make --brief doc.json`: 28.9 s, all 12
  gates pass. A sheet of 9 frames: each line of narration is over its own shot.
- The first try asked 2000 tokens: the model spent all of them thinking, twice, and gave no answer (exit 1, no
  file). That is why the call has room for a thinking part.
- `write --commentary story.mp4 --duration 15 --tts kokoro-rust --out com.json`: kept shots 1 to 2 (0 to 9 s) and
  shot 5 (19 to 24 s), left out the gradient and the diagram; an opinion voice ("turning beauty into pressure. Watch
  the motion: it hints the system is losing control"). `make --brief com.json --aspect 16:9`: 17.2 s, all gates
  pass; a sheet of 6 frames: the hook on the fractal, each line over its part.

Note on the real runs (2 Dec 2026): the text row was the lab model reached through a small relay on this machine,
so the row counted as local. A remote text row with no price stops for `--approve` (by design: its price is unknown),
and the test rules allowed no approval. The model calls were real; the approval path was not used.
