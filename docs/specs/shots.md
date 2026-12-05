# `analyze --shots` and `analyze --like --per-shot`: a video shot by shot, and its clone as a brief (2 Dec 2026)

Why: rea-video claims a shot by shot breakdown with a remake plan per shot and shot types (avatar, screen, mixed);
hypit claims "clone a reference video as a workflow" (README claims only, no code read). Our own design and code.

CLI and MCP, one line each:

- `scriptvox analyze ref.mp4 --shots --json`; MCP `scriptvox_analyze` with `{"input": "ref.mp4", "shots": true}`.
- `scriptvox analyze ref.mp4 --like new.json --per-shot --json`; MCP `scriptvox_analyze` with
  `{"input": "ref.mp4", "like": "new.json", "per_shot": true}`. Then `scriptvox plan --brief new.json` and `make`.
- Add `--plan` (MCP `"plan": true`) to either: the count of vision requests, and nothing is sent.

## `--shots`

The cuts are those of `analyze` (`pick_cuts`, `analyze-cut-eval.md`). The result's `shots` list has, per shot:

- `shot`, `start`, `end`, `seconds`, and `frame`: a key frame a third of the way in (past a crossfade), 512 px wide,
  in `scriptvox-out/<name>.shots/shotNN.jpg`.
- `motion`, measured with no model: one FFmpeg pass gives a 64x36 grey frame every 0.25 s. Per pair of frames inside
  the shot (0.1 s from each cut): the mean difference, and the whole-frame shift (up to 6 px across, 4 down) that
  fits clearly better than none (under 0.8 of the plain difference).
  - `change`: the mean difference, 0 to 1.
  - `shift`: `[x, y]`, the share of the frame width and height the picture moves per second; right and down are
    positive.
  - `camera`: the picture moves left when the camera pans right. A shift of at least 0.03 a second gives `pan_right`
    (picture moves left), `pan_left`, `tilt_up` (picture moves down) or `tilt_down`; else `moving` when `change` is
    over 0.03, else `still`; `unknown` for a shot under about 0.5 s.
  - Not measured: zoom, and a subject that moves on a still background (both read as `moving`).
- With a vision service (`SCRIPTVOX_VISION_URL` or the file `vision-url` in the config folder, the same as `judge`):
  `type` (`avatar`, `screen`, `broll`, `product`, `text`, `mixed`), `what`, `camera_seen`, `light` and `prompt`
  (15 to 40 words to make the same kind of shot). 6 key frames per request, each with its times and measured camera;
  at most 8 requests (48 shots). Shots past 48 are measured only, with a finding.
- The reply is checked: JSON, one entry per shot, a known type, a prompt. Long text is cut (prompt 400 characters,
  the rest 120 to 200). A request that fails or gives a reply that does not pass is asked once more; a second fault
  leaves those shots without vision fields, with a finding.
- With no service, or with `--local-only`: the measured parts, exit 0, and a `shots` finding with the way to set one.
  Nothing is sent.
- Metrics: `vision_calls` (sent), `shots_seen`. With `--plan`: `vision_calls`, `vision_frames`, `vision_set`.

## `--like <brief> --per-shot`

One scene per shot, cut on the same shots (`transition: cut`), the reference's shape and frame rate:

- Length: the reference's sentences whose middle falls in the shot are its `script` (a guide, with the warning to
  write your own); a shot with none gets `seconds`, its own length (0.2 to 600, the range a brief takes).
- `avatar`: `generate` with the prompt, and a `note`: use your own clip as `media`, or give the clip a voice with
  `edit --lipsync`.
- `screen`: no picture and a `note`: no generator can make your screen; record it and set `media`, or for a web page
  `scriptvox capture <https address> --out <new folder> --scroll 6`.
- `text`: a `title` card with "Your title" and a `note` with what the reference card showed.
- `product`: `generate` with `still: true`. `broll` and `mixed`: `generate` (a clip).
- A measured pan goes on a generated scene as its `camera` (`pan_left`, `pan_right`).
- A shot with no vision answer: no picture and a `note` that says to give it one.

`note` is a new optional scene field: text for whoever edits the brief; `make` does not read it. The brief loads as
is, so `plan` and `make` run it.

## Tests

Unit (`shots.rs`): a picture that moves left reads as `pan_right` with the right speed, a still one as `still`; a
reply needs one known type and a prompt per shot; the request count and its cap; each type gets its scene.
Integration `shots_apart_and_a_per_shot_brief` (`tests/shots.rs`): a 4 part FFmpeg test video (dark, a pattern that
scrolls left, white, colour bars): with no service 4 shots at 0, 2.5, 5 and 7.5 s, key frames on disk, shot 2
`pan_right`, the finding; `--plan` counts 1 request and sends none; a fake service whose first answer has an unknown
type is asked again, then the 4 types are set; `--per-shot` writes 4 scenes of 2.5 s with the right picture per type
and the measured `pan_right` on the generated scene, and `Brief::load` takes it. MCP: `typed_args` maps `analyze`
with `like` and `per_shot`.

## Not done

- No run with a real vision model yet. How well an open model tells `avatar` from `mixed` is not measured.
- No zoom measure. No look or caption style in the per-shot brief (plain `--like` asks for those).
- A screen shot stays a note: the user records it.
- A generated clip is asked at the default length (the row's or the words'), not the shot's: `plan` priced a 5 s clip
  for a 2.5 s shot. `make` cuts it to the scene.

Real run, 2 Dec 2026, with the vision service of this machine (`vision-url`, an open vision model on a lab server): a 9.4 s
video of 3 shots (a woman reading by a window, a test pattern, a close-up of her). `analyze --shots`: 1 vision call,
3 shots at 0, 2.25 and 5.75 s, all `still`; types `broll`, `screen`, `broll`, with right descriptions ("A woman in a
green scarf and glasses sits by a window, reading a book"; "A digital color bar test pattern"). `--like --per-shot`:
a brief with 2 generated shots and a note for the screen shot; `plan` accepts it. No avatar shot was in that video.
