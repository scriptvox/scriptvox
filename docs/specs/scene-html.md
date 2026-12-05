# Scene `html` and `scriptvox setup browser` (MILESTONE-RIVALS M2, 2 Dec 2026)

Why: HyperFrames and Remotion draw anything a web page can draw; ScriptVox had fixed cards. Owner decision of 1 Dec
2026: yes to an opt-in browser part, so the core binary stays one file with no browser. Ideas only: no code of
HyperFrames (Apache-2.0), Remotion (custom licence) or any rival was read; the design is from the public Playwright
and Chrome DevTools descriptions.

- `scriptvox setup browser`: the notice, then the pinned Chrome headless shell 158.0.8127.88 from Chrome for Testing
  (132 MB zip, checked by sha256, about 220 MB on disk; linux-x86_64 only for now: another system gets "no browser
  build is pinned") and the plugin `plugins/browser` (Playwright for Python 1.65.2, Apache-2.0, in its own uv
  environment, about 45 MB). `--dry-run` lists the downloads.
- Scene field `html`: a page inside the project, relative to the brief. It is drawn over its scene as a full-frame
  layer with alpha, through the same path as scene `overlay` (no second compositor). Not with `overlay` (exit 2). The
  plan has an `html` stage per scene and the page's hash and the browser version in its id; a brief with no `html`
  keeps its old id. With no part set up, `plan` and `make` stop with exit 10 and the one setup step.

## Templates (2 Dec 2026)

`"html": "template:<name>"` with scene `html_data` (JSON): our own pages, in the binary (`crates/scriptvox/html/`),
written into the run folder and drawn like any page. Each sets its data as text only (no HTML from data; a unit
test holds this), draws from the frame's time only, takes `lang` (right to left for Arabic, Persian, Urdu and Hebrew;
Arabic-Indic digits for Arabic) and `accent` (#rrggbb).

| Template | Data |
|---|---|
| `kinetic-title` | `text`, `mark` (index of the word in the accent colour): words rise in turn |
| `counter` | `from`, `to`, `label`, `prefix`, `suffix`, `decimals`, `seconds` |
| `bars` | `title`, `items` [{`label`, `value`}] (at most 8), `unit` |
| `lower-third` | `name`, `role`: slides in from the reading side |
| `list-reveal` | `title`, `items` (at most 7), `each` (seconds between items) |
| `progress-ring` | `value` (0 to 100), `label` |
| `mask-reveal` | `text`: revealed through a moving mask, then an underline |
| `stick-figure` | `text`, `walk` (seconds), `pose` (`wave`, `run`, `jump`, `think`): a figure walks in, does the pose, and says the text if any. Brief `stick_figure` picks the pose from the words (`stick-figure.md`) |
| `lottie` | `file` (a Lottie JSON of the project), `fit` (`contain` or `cover`), `speed`, `loop`: the frame of the animation at the scene's time |

| `map` | `file` (a GeoJSON of the project: polygons as land, line strings as routes that draw in, points as pins with their `name`), `title`, `seconds` (route drawing time): Web Mercator fitted to the data, no tile service. Real run, 2 Dec 2026: a rough outline of our own with a route and two pins; at 0.3, 1.5 and 3 s the pins come in turn and the route draws. The first try was flat (degrees against radians), fixed |

| `3d` | `shape` (`knot`, `torus`, `box`, `sphere`, `card`), `color`, `image` (a picture of the project on the shape), `spin` (turns in 5 s), `title`: a lit shape that turns on the scene's clock, with WebGL in software (no GPU needed). Real run, 2 Dec 2026: a knot, and a card with a captured page on it, in 9:16; 4 frames looked at; the knot touched the captions at first and the camera moved back for tall frames |

| `page-zoom` | `image` (a picture of the project, such as `capture`'s `page.png`), `zoom` ([x, y, w, h] as fractions of the picture), `label`, `cursor` (false hides it), `hold`, `zoom_s`: the page fits the frame, then zooms into the region while a cursor moves there; a box marks it and the label comes in. A product promo shot from your own page (video-shotcraft claims such shots; idea only). Real run, 2 Dec 2026: a captured page zoomed into its main button; the white label was hard to read on a white page and got a dark pill |

17 more templates (3 Dec 2026): `typewriter`, `word-pop`, `slam-title`, `split-title`, `glitch-title`,
`marker-highlight`, `wipe-panel`, `iris-reveal`, `letterbox`, `countdown`, `callout`, `highlight-box`, `circle-mark`,
`map-pin`, `split-screen`, `ticker`, `sticker`. 6 more the same day: `before-after`, `quote-card`, `timeline`,
`chat-bubbles`, `spotlight`, `logo-reveal`. Their data is in `motion-recipes.md`.

`3d` uses three.js 0.187.0 (MIT, three.js authors; licence read in the npm package). Its two module files (2.1 MB) are
not in the core binary: `setup browser` downloads the pinned npm tarball (sha256) with the browser, and `make` copies
the two files beside the template page in the run folder.

`lottie` inlines lottie-web 5.13.0, its light SVG player (MIT, Bodymovin; taken unmodified from the npm tarball,
sha256 in `html/vendor/lottie_light.min.js.license`, licence read in the package). The page loads the animation file
from the project through the route, and the plugin waits for `window.scriptvoxReady` before the first frame: any
page may set it to a promise for data it loads first. Real run, 2 Dec 2026: a hand-made Lottie file (a ball that
moves and grows over 2 s) in a 9:16 scene; frames at 0.2, 1.0 and 1.9 s show the ball at three places and sizes.

Real run, 2 Dec 2026: one 9:16 `make` with the eight templates (one in Arabic), 1 min 40 s on 2 cores; `html_text`
pass for all 8; the sheet looked at. The lower third and the figure sat on the bottom captions at first and were
moved up. The plan id holds a template's page and data.

## The page is untrusted

It runs script, so the plugin:

- serves the page from a made-up origin (`https://scene.scriptvox.invalid`) through one route that answers only files
  under the project folder (real path checked, so `..` and symbolic links out are refused) and refuses every other
  request: no network, no `file://`. `data:` addresses stay (they are in the page already).
- serves only web, picture, sound, video and font files, never a dot path (`.env`, `.git`) except the run folders
  under `.scriptvox/runs`, where a template is written.
- closes every WebSocket (the request route does not see them), and starts Chrome behind a proxy that does not
  exist, with WebRTC kept off UDP outside that proxy: what slips past the route reaches nothing. A hostile test page
  (2 Dec 2026): `fetch` to an outside host blocked, `.env` 404, the WebSocket closed.
- keeps the Chrome sandbox on, blocks service workers, and has a time limit (20 s a second of video, at least 2
  minutes), at most 60 s and 3600 frames a scene.

## The clock

Time moves only when a frame is taken, never in real time. An init script of our own sets `requestAnimationFrame`,
`Date.now`, `new Date()`, `performance.now` and every Web Animation (so CSS animations and transitions) to the
frame's time, then fires the event `scriptvox:frame` with `{t}` in seconds for a page that draws on its own. Timers
(`setTimeout`) do not follow the clock. Each frame is a PNG with alpha (`omit_background`), and FFmpeg makes a ProRes
4444 clip from them. The page uses the run's own fonts (`FONTCONFIG_FILE` is the run's `fonts.conf`).

## Gates

The ASS gates (`text_bounds`, `safe_area`, `contrast`) do not see HTML text. The plugin returns the text boxes of
the last frame, and gate `html_text` warns when one is past the frame; it says that contrast and platform zones are
not checked for HTML.

## Measured, 2 Dec 2026 (WSL, 2 cores)

- A 2 s page at 540x960, 10 fps, in the plugin alone: 20 frames; frame 1 empty, frame 5 fading in, frame 20 whole;
  the page's request to an outside host was refused and the page still drew.
- `make` of a 9:16 brief with two HTML scenes, English and Arabic (`tts: none`, 1080x1920, 30 fps): 29 s in all;
  gates pass, `html_text` pass for both; the sheet shows the bar fill moving, Arabic shaped right to left with the
  run's fonts and Arabic-Indic digits.
- Tests: `plugins/browser` route (`python/tests/test_browser_route.py`: project files only, `..` and `%2e%2e`
  refused, outside hosts and `file://` refused); `tests/scene_html.rs`: exit 10 with no part, exit 2 with `overlay`,
  and a real render when the part is set up on the machine (skipped with a message in CI's empty data folder).

## Not done

Pins for Windows and macOS. (Element packs from other people: `packs.md`, 3 Dec 2026.) A gate for HTML text over the captions. HTML text in `contrast` and
`safe_area`. Lottie, maps and 3D (each library's licence read first). A page that loads a font from the network gets
none: fonts must be files of the project or the run's.
