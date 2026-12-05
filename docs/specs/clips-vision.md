# `clips --by vision`: highlights by what the shots show (2 Dec 2026)

NarratoAI (MIT) has "highlights by a vision model". Read: its README feature line only, no code. Own design and
code. Scorecard row "Highlights by a vision model". Plain `clips` picks by the talk (`clips.md`); a video with no
speech, or whose best parts are in the picture, had no way to its highlights.

Agent call: `scriptvox clips film.mp4 --by vision --count 3 --min 3 --max 8 --aspect 16:9 --json`; MCP
`scriptvox_clips` with `{"input": "film.mp4", "by": "vision", "count": 3, "min": 3, "max": 8, "aspect": "16:9"}`.
Add `--plan` (MCP `"plan": true`) to get the ranked parts with no cut.

## What it does

- The shots: the cuts of `analyze` (threshold 0.25). A shot longer than `--max` is split into equal pieces of at
  most `--max`, so a long take can still be a part. At most 48 shots are scored (8 requests).
- One vision request per 6 shots: each shot's key frame (a third of the way in, 512 px, kept in
  `scriptvox-out/<name>.highlights/`), its times and its measured picture change (`shots::motion`). The service
  answers per shot `score` (1 to 10: action, faces and emotion, a change or a surprise score high; empty, flat or
  still frames low), `what`, `hook` and `why`. A reply that fails or cannot be read is asked once more; a second
  fault is exit 1 with the request named. Text before the JSON (a thinking part) is passed over.
- Each shot is one candidate. The rule of `clips` (`valid_picks`) grows it by whole shots to `--min`, keeps it at
  most `--max`, keeps no two that share a shot, best score first, at most `--count`. No part fits: exit 3.
- `edit` cuts each part on its shot cuts (no air added), crops to `--aspect`, and adds the hook. No speech is read,
  so there are no captions. Names and result shape as `clips`: `clips[]` with `rank`, `score`, `hook`, `why`,
  `from`, `to`, `seconds`, `text` (what the shots show) and `video`; `metrics.shots` in place of `sentences`.
- No speech row is needed. A vision service is (exit 10 with the way to set one).

## Tests

Unit (`clips.rs`): a 12 s take with `--max 5` becomes 3 pieces; scores are read past a thinking part with braces; a
reply with the wrong count or a score of 0 is refused. Integration `highlights_by_the_vision_service`
(`tests/shots.rs`, needs FFmpeg): a fake vision service scores the 4 shots of the test video 2, 9, 1, 7; `--plan`
ranks shot 2 (score 9, "strong motion") then shot 4, and cuts nothing; the run cuts both, 2.5 s each. MCP:
`typed_args` maps `by`.

## Not done

- One key frame a shot: a shot whose action is in its last second is scored by its first third.
- The score is the model's opinion of one frame and the measured change, not a measure of views.
- No captions: a talk with good pictures needs the plain `clips` for its words.
- Shots past 48 are not scored.
- The test film is made with FFmpeg: no face and no real action was scored yet. No MCP client ran it.

## Real run, 2 Dec 2026

The 24 s test film of `write-narrate.md` (5 shots: fractal, green cellular field, gradient, rain diagram, black and
white automaton) and the vision service of this machine (Qwen3.8-27B on a lab server, free).
`clips story.mp4 --by vision --count 2 --min 3 --max 6 --aspect 9:16`: 1 vision request, 5 shots. Rank 1: the
fractal, 0 to 5 s, score 6, hook "Vibrant Fractal Geometry", why "Visually striking and complex, but static and
abstract". Rank 2: the green field, 5 to 9 s, score 4, "Visually busy but lacks a clear subject or narrative". Both
cut as 1080x1920 shorts on their shot cuts. A sheet of 4 frames each: one shot each, the hook drawn, no frame of a
neighbour shot.
