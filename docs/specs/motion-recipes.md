# Motion recipes: named shot treatments an agent picks by name (3 Dec 2026)

Why: video-shotcraft (Apache-2.0, an agent skill on Remotion) claims 150 motion shot recipes. Idea only: no code of
video-shotcraft, Remotion, HyperFrames or any rival was read. The moves below are our own FFmpeg filters and our
own HTML pages.

## What counts

A motion recipe is a named, reusable camera or motion treatment of a shot that an agent picks by name in the brief,
and that runs the same way each time. `scriptvox recipes --motion --json` lists every one, with one line each, its
category and the brief field that takes it. The list is built from the tables the renderer uses (`media::CAMERAS`,
`media::TRANSITIONS`, `cards::Kind`, `browser::TEMPLATES`, `media::LOOKS`, `motion::PRESETS`), and a unit test holds
that the lines match those tables, so the count cannot drift from what runs.

Counting rules:

- `natural` is not a look: it changes nothing.
- A focus point (`ken_burns@0.7,0.3`) is a parameter, not a recipe.
- The 13 starter briefs of `scriptvox recipes` are whole videos, not shot treatments: not counted.
- The 4 video templates of `scriptvox templates` are ways to start a video: not counted.
- A card and an HTML template with the same idea (`bars`, `lower_third` and `lower-third`, `progress` and
  `progress-ring`) are counted in both categories: they are separate renderers with separate data.
- Mirror pairs (`pan_left` and `pan_right`, `whip_up` and `whip_down`) count as two, as the pans always did.
- A preset counts once, as one name an agent picks. It is a curated mix with a stated use, never a product of all
  combinations.

## The count

| Category | 2 Dec 2026 | 3 Dec 2026 | 3 Dec 2026, second pass | Brief field |
|---|---|---|---|---|
| Camera moves | 4 | 36 | 36 | `scenes[].camera` |
| Transitions | 20 | 20 | 20 | `transition`, `scenes[].transition` |
| Card kinds | 21 | 21 | 21 | `scenes[].card.kind` |
| HTML templates | 12 | 29 | 35 | `scenes[].html: "template:<name>"` with `html_data` |
| Looks | 7 | 19 | 19 | `look`, `scenes[].look` |
| Motion presets | 0 | 20 | 20 | `scenes[].motion` |
| **Total** | **64** | **145** | **151** | |

Without the presets: 131. The scorecard row is H: 151 is 150 or more.

## Camera moves (`media::camera`)

Each is FFmpeg filters on the shot after it is fitted to the frame, over the shot's length, the same on a photo and
on a clip. Zooms: `zoompan` on a 2x frame. Pans and tilts: a per-frame `crop` of a larger frame (`exact=1`). Turns:
`rotate` on a frame made large enough that no corner shows. Two-layer moves use `split` with labels that carry the
shot's number, so the same move on two shots does not clash.

- Zooms: `push_in`, `pull_out`, `slow_push`, `ken_burns` (to the upper third, or `@x,y`), `crash_zoom`, `crash_out`,
  `punch_in`, `zoom_steps`, `pull_back_reveal`, `breathe`, `bounce_in`. Every zoom takes `@x,y`.
- Moves: `pan_left`, `pan_right`, `tilt_up`, `tilt_down`, `drift`, `crane_up`, `crane_down`, `orbit_left`,
  `orbit_right`, `shake`, `handheld`.
- Whips: `whip_left`, `whip_right`, `whip_up`, `whip_down`: the frame and its mirror side by side, a fast eased crop
  across them, 5 frames averaged during the whip only (the sharp copy starts where the blur ends, so a clip does not
  jump back), then a slow push.
- Turns: `dutch_angle` (with a slow push), `roll_left`, `roll_right`, `spin_settle`.
- Focus: `rack_focus`, `rack_out` (a blurred copy mixed in by time with `blend`), `split_diopter` (mixed by place:
  left sharp, right soft; no depth).
- Layers: `parallax` (the picture as a card at 84 percent over a dark blurred copy, the two move opposite ways),
  `float` (the card bobs), `dolly_zoom` (the edges zoom 25 percent, the centre keeps its size, mixed by distance from
  the centre: a vertigo look with no depth; a soft ring shows where the two meet).
- Depth (3 Dec 2026, `depth.md`): on a photo, with `scriptvox setup depth`, `parallax` and `dolly_zoom` move 3 layers
  cut by depth instead (the near layer keeps its size while the far ones grow; or near and far slide opposite ways).
  `dolly_in` (5 Dec) is the depth push in: near layers grow more than far ones; with no depth part it is the `push_in`
  zoom.
  On a clip, or with no depth part, the flat split above stays, and `explain` says so.

A move that held a photo still failed the slideshow gate in a first real run (`crash_zoom`, `crash_out`,
`split_diopter`, `dutch_angle`, and a `static` move). The first four now carry a slow push; `static` was dropped,
because on a clip it is the same as no `camera`, and on a photo it is a frozen frame.

A true dolly zoom or parallax needs depth: done on photos by the depth part (`depth.md`), not on clips.

## Looks (`media::look`)

New: `teal_orange`, `bleach`, `noir`, `sepia`, `faded`, `neon`, `golden`, `day_for_night`, `muted`, `high_key`,
`low_key`, `duotone`. Each is one linear chain (it is pasted between labels), with no grain (per-frame noise would
hide a frozen picture from the slideshow gate). `like` and `review` still offer the first 7 only.

## HTML templates (`browser::TEMPLATES`, `docs/specs/scene-html.md`)

New, in the same contract (data as text only, drawn from the frame's time only, `lang` and `accent`):

| Template | Data |
|---|---|
| `typewriter` | `text`, `cps` (characters a second): typed in with a block cursor |
| `word-pop` | `text`, `mark` (word index in the accent), `each`: words pop in on a spring |
| `slam-title` | `text`, `sub`: a big title slams in and shakes, the sub line follows |
| `split-title` | `top`, `bottom`: two lines slide in from opposite sides, a rule grows between |
| `glitch-title` | `text`, `seconds`: a colour-split glitch from a hash of the frame number, then clean |
| `marker-highlight` | `text`, `mark` (word index or [first, last]): a marker sweeps behind the words |
| `wipe-panel` | `text`, `hold`, `color`: a full-frame panel wipes in with the text and wipes out |
| `iris-reveal` | `x`, `y`, `seconds`, `color`: the scene opens from black through a growing circle |
| `letterbox` | `ratio` (2.39), `title`: black bars slide in, each at most 30 percent of the height |
| `countdown` | `from` (1 to 10), `each`, `label`, `end`: numbers with a ring and a pulse |
| `callout` | `x`, `y`, `text`: a dot with a pulse on a point, a line, a label |
| `highlight-box` | `box` [x, y, w, h], `label`, `dim`: a box closes in on a region, the rest dims |
| `circle-mark` | `x`, `y`, `r`, `label`: a hand-drawn ring round a point |
| `map-pin` | `pins` [{x, y, label}] (at most 6) or `x`, `y`, `label`, `each`: pins drop in on the scene's own map or picture |
| `split-screen` | `first`, `second` (pictures of the project), `first_label`, `second_label`: two halves slide in; one over the other on a tall frame |
| `ticker` | `label`, `text` or `items`, `speed`: a news bar near the top (the captions keep the bottom) |
| `sticker` | `text`, `x`, `y`, `angle`, `round`: a badge pops in at an angle |
| `before-after` | `before`, `after` (pictures of the project), `before_label`, `after_label`: a handle sweeps across, before behind it and after ahead, and stops in the middle |
| `quote-card` | `text`, `author`: a card rises, the quote comes word by word, then a rule and the author |
| `timeline` | `items` (`{when, what}` or text, up to 6), `each`: a line draws and each step lights up as the line reaches it; down a tall frame, across a wide one |
| `chat-bubbles` | `messages` (`{from, text}`, up to 6; `from: "me"` on the far side in the accent colour), `each`: chat messages pop in one by one |
| `spotlight` | `points` (`[x, y]`, up to 5), `labels`, `r`, `each`: the frame goes dark but for a soft circle that moves from point to point |
| `logo-reveal` | `image` (a logo of the project), `title`, `subtitle`: the logo springs in, a shine passes over it, then the title |

A second unit test checks that the 6 templates of the second pass read every field the brief lists for them.
A unit test holds for every template: a whole page, no `innerHTML`, no outside address, and no clock but the
frame's (no `Math.random`, `Date`, `requestAnimationFrame`, CSS animation or transition).

## Motion presets (`motion::PRESETS`, scene `motion`)

`documentary`, `trailer`, `vlog`, `noir`, `dream`, `action`, `tech`, `luxury`, `news`, `horror`, `nature`, `sports`,
`music_video`, `memory`, `product`, `suspense`, `travel`, `reveal`, `impact`, `calm`: each a camera move, a
transition into the scene and a look, with a stated use. `Brief::load` fills the scene's `camera`, `transition` and
`look` where the scene leaves them open, then takes `motion` out, so the plan sees only the fields it sets. The first
scene takes no transition. An unknown name exits 2 with the names.

## Tests

- `media::tests::camera_moves_are_known_or_refused`: names unique, each builds, focus point, tags in labels.
- `tests/camera_moves.rs`: every camera move on a photo and on a clip, the same move on two shots, and every look,
  run through real FFmpeg in the shot graph of `make` and encoded with libx264; each keeps every frame. Skipped
  when `SCRIPTVOX_FFMPEG` is unset.
- `browser::tests::every_template_is_a_whole_page_with_the_boot_and_no_html_from_data`.
- `motion::tests`: the list matches the renderer's tables, every preset's parts are real names, a preset fills only
  what the scene leaves open.

## Real runs (3 Dec 2026, 720x1280, 24 fps, `tts: none`, `--local-only`)

Each category was made with `scriptvox make` on one photo and one test clip, then seen with `scriptvox snapshot`
(3 frames a scene) and read by eye. Every gate passed unless a line says otherwise.

- Camera moves: all 36 in one video (63.5 s), 0 % frozen. The pushes, pans, tilts, ken_burns toward its focus point,
  whips, rack focus, orbit, parallax card and float look right. Seen and fixed: `whip_right` and `whip_down` ended on
  the mirrored copy; the mirror now comes first and `tests/camera_moves.rs` compares the last frame with `slow_push`
  (PSNR, fails at 0.7 dB on the old order). `dolly_zoom` shows a faint ring where the two layers blend. The test
  picture has little depth, so the crane moves read as plain tilts.
- Looks: all 19, in parts of 5 scenes. Seen and fixed: a `sketch` or `lineart` scene turned every later scene grey
  (FFmpeg chose gray for the whole chain); `make.rs` now puts `format=yuv420p` before each scene look (saturation of
  the next scene 62.4, was 1.1). `neon`, `golden` and `day_for_night` were too weak on the first run and were made
  stronger.
- Presets: all 20, in parts of 5 scenes. Each shows its camera, transition and look.
- HTML templates: the 17 new ones, in parts of 6 scenes. All animate on the frame clock. Seen and fixed: the
  `circle-mark` label had no backing and was hard to read; it now has a dark box. `ticker` gives a `html_text` warning,
  because its line scrolls past the frame by design. `iris-reveal` opens from black, so `blank_cut` warns.
- Second pass: the 6 templates above and the 3 stronger looks, in one brief, all gates passed. All 6 templates
  work; `neon` is pinker and more saturated, `golden` warm orange, `day_for_night` dark blue, each clearly apart from
  the same picture with no look. Seen and fixed: `timeline` never showed its last step's text, because its fade
  started as the line ended; each step now fades in over 0.3 s after the line reaches it.

Not done: depth-based dolly zoom and parallax on a clip (a photo has them, `depth.md`), `like` and `review` still offer only the
first 7 looks, and no Arabic render of the new templates.
