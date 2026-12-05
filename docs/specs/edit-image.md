# Picture edit from a prompt, and inpainting: `scriptvox edit-image` (3 Dec 2026)

Gap: OpenArt row "Edit an image from a prompt, inpainting". ScriptVox could make a picture (`generate --kind image`) and
take a reference picture on an image row, but had no command that changes one given picture and keeps the rest. Own
design; no code of another tool was read.

## What a user or an agent does

```
scriptvox setup image-local                                            # once, about 5 GB (FLUX.2 klein 4B, sd.cpp)
scriptvox edit-image photo.png --prompt "make the ball blue"           # scriptvox-out/photo-edit.png
scriptvox edit-image photo.png --prompt "a green cube" --mask m.png --out cube.png   # white in m.png is changed
scriptvox edit-image photo.png --angle from_above                      # scriptvox-out/photo-from_above.png
```

MCP: the tool `scriptvox_edit-image` with the same fields (`image`, `prompt`, `angle`, `mask`, `seed`, `out`).
Local only: not paid, no network, may replace `--out`.

## How it works

| Part | What |
|---|---|
| Model | The row of `setup image-local` (`image-local.md`): FLUX.2 klein 4B Q4_0, Qwen3 4B text encoder, sd.cpp `sd-cli` (pin 1043 on Linux). 4 steps, cfg 1.0, `--offload-to-cpu --mmap`. One process at a time on a machine (the same file lock as the image row) |
| Edit | The picture goes in as the reference (`-r`) with the prompt, at the picture's own size. FLUX.2 klein edits from a reference, so the result follows the picture; the model still draws every pixel again, so the envelope has a `warn` finding `edit_scope` |
| Inpaint | With `--mask`: the box of the white part, 32 px around it, at least 256 px a side, inside the picture, is cut out. Only that crop goes to the model, as `-r` with the prompt. FFmpeg puts the edited crop back and merges it through the mask, feathered inward (blur sigma 8, times the mask): before the merge the crop's tone is matched to the original (below). Where the mask is black the result is the original pixels, exactly. The output has the picture's own size. A mask with no white is exit 2 |
| Tone match | The model draws the crop a little off in tone (real run: grayer), so the box showed. Two steps, in Rust, on the crop. Global: per channel, the mean and spread of the model's crop are matched to the original's on the ring: the crop pixels outside the mask, at most 24 px from its box. A ring pixel that differs by more than 48 levels in a channel is not counted (the model drew something else there, for example a shadow); the gain stays in 0.67 to 1.5. Local (4 Dec): on the same ring pixels the difference original minus matched model, held to 24 levels, is spread over the whole crop by a normalized blur (three box means; blur of difference over blur of weight) and added; the radius is a quarter of the mask box's shorter side, 16 to 64 px, so it reaches the middle of the mask, so a cast that changes across the crop (the pink of a nearby red ball) is followed. Where no ring pixel reaches, nothing is added. No ring pixels left means no change. Pixels outside the mask stay the original, exactly |
| Angle (4 Dec) | `--angle <name>`: the same scene from another camera (OpenArt row "Camera angle control"). Names: `from_above`, `low_angle`, `from_left`, `from_right`, `wide`, `close_up` (`ANGLES` in `edit_image.rs`). The prompt is the angle's words first, then "The same scene as in the reference picture, seen from this new camera position: the same objects, colours, materials and layout.", then `--prompt` if given (optional with `--angle`). The angle words come first because the local 4 step row copied the reference when they came last (character views, `character.md`). The picture is the reference, as in an edit. `--angle` with `--mask` is exit 2, an unknown name is exit 2. The default output is `<name>-<angle>.png`, so an agent can ask for several angles without `--out`. The envelope has `mode: "angle"`, `angle`, the full `prompt`, and a `warn` finding `angle` (the model can keep the picture's camera; read the result). Its fix, and the help of `--prompt`, tell the agent to name the colours and materials of the main objects in `--prompt` (second run below: `low_angle` kept every colour with them). `--plan` names the output and runs nothing |
| Depth turn (4 Dec) | `--angle from_left` and `from_right` are not drawn from angle words (they kept a front camera, runs below). The depth part (`setup depth`, `depth.md`, plugin `--turn`) warps the picture as seen from a camera that walked 25 degrees around the subject, to its left or right, looking back at it. The depth is relative, so the relief is set: the largest parallax is 18 percent of the width, zoom 1.12. The warp leaves gaps where the new camera sees what the old one did not (and at the frame edge): their mask, pre-filled from the far side, goes through the inpaint above with the warped picture as the picture and the prompt "The same scene as in the reference picture, complete and sharp: the gaps are filled with what stands behind them, the same objects, colours, materials and light.", then `--prompt`. The result has `method: "depth_turn"` (the other angles `"model"`), `steps`, and `turn: {degrees, asked, parallax, holes}`. Since 5 Dec the turn is as large as the depth allows: it asks 40 degrees and steps down by 5 while the gaps pass a fifth of the picture, never under the 25 degrees of 4 Dec, so `degrees` is the turn reached, `parallax` how far near things moved against the subject (a share of the width, measured on the warp) and `holes` the share of the picture that was a gap. The `angle` finding is `warn` with "a small turn" under 30 degrees, else `pass`; both give the numbers and what to look at (the edges of near objects, the filled gaps). No depth part is exit 10 with the fix `scriptvox setup depth`; `--plan` says `ready` for both parts, names the steps and the time |
| Size | With no mask: the picture's size, each side rounded down to a multiple of 16 (at least 64). Over 1 megapixel it is scaled down first, the shape kept. A changed size is a `warn` finding `size` with the fix `scriptvox upscale` |
| Output | PNG only (an `--out` with another extension is exit 2; `upscale --scale 1` changes the format). Written to `<out>.part.png` and renamed; a failure deletes the part. `--out` equal to the input is exit 2 |
| Not installed | Exit 10 with the fix `scriptvox setup image-local` and its dry run in `next` |
| Small machine | `SCRIPTVOX_SD_ARGS` adds flags at the end, as for the image row: `-t 4 --vae-tiling`. Out of memory stops with its own message |

Tests: `tests/edit_image.rs` with a stub `sd-cli` that paints the picture blue: the flags passed, the size kept, and
with a mask the left half blue and the right half still the original red (all another colour, so the tone match
leaves it). `work_size`, `tone_match` (a grayer crop is put back within 1.5 levels) and `local_match` (a red cast from
180 to 240 across the crop: the global match leaves a step over 10 levels at the left and right mask edges, the local
match under 3) have unit tests. With `--angle` the stub test checks that `-p` starts with the angle words and ends
with the user's words, `-r` is the picture, the default output name, that `--plan` runs no `sd-cli`, and that no
prompt and no angle, an unknown angle, and `--angle` with `--mask` are each exit 2. Unit test
`the_angle_words_come_first`. Depth turn: with no depth part `--angle from_left` is exit 10 naming `setup depth`, and its
`--plan` has `ready: false` and the steps; with a stub depth plugin (the turn is the picture, the gap the left half)
the stub asks 40 and reaches 20 degrees, so the result has `method: "depth_turn"`, `turn` with `degrees` 20, `asked` 40 and the stub's `parallax`, and the "small turn" `warn` finding (unit test: 35 degrees is `pass`), the model gets the fill words and not
the angle words, the left half is the model's blue and the right half the original red, and the turn folder is gone.
CI does not run the model. The warp itself is checked with no model by `plugins/depth/check_depth.py` (run by `just
test`, numbers below).

## Real runs, 3 Dec 2026

Worktree build, CPU only (Ryzen 5 7600X; `--list-devices` showed only the CPU), `SCRIPTVOX_SD_ARGS="-t 4 --vae-tiling"`,
`nice -n 19`, pin 1043, a scratch data folder. The picture: a red ball on a white table that the image row made
before, cut to 512x512. No faces.

| Run | Result |
|---|---|
| `edit-image ball.png --prompt "make the ball blue"` | Exit 0, 577 s, $0. Read by eye: the same ball, now blue, in the same place, with the same light, shadow, table edge and even a small speck. Outside the ball PSNR about 38 dB against the input (37.9 on the top 140 rows, 37.1 on the empty table at lower left): very close, not exact. This closes the row |
| First inpaint design, `-r` the whole picture plus `-i`, `--mask`, `--strength 0.75`, mask a 170x150 box of empty table, "a small green cube on the table" | Exit 0, 655 s. No cube. Inside the box PSNR 47.8 dB: nearly the original |
| Direct `sd-cli`, the same at `--strength 1.0`, no merge | 530 s. No cube. Inside the box the same 47.8 dB: the strength did not matter |
| Direct `sd-cli`, the mask inverted, strength 1.0 | 590 s. The cube replaced the ball, the small box stayed (31 dB). So white is the part sd.cpp changes; the mask was not inverted |
| Cause | With the whole picture as reference, FLUX.2 klein draws the scene again and edits its main subject. A small spot of empty table comes back as table. So the design changed to the crop (above) |
| `edit-image ball.png --prompt "a small green cube on the table" --mask mask.png` (the crop) | Exit 0, 209 s ($0; a 256x256 crop is faster). A green cube stands on the table in the box, with a shadow. Outside the mask 0 of 236,644 pixels changed. Weak point: the model drew the table in the crop a little grayer, so the box shows as a visible rectangle. The 8 px inward feather does not hide it. A mask that follows the object more closely, or a tone match, is open |

### Tone match, 3 Dec 2026

The same setup. A new 512x512 picture from the same model (sd-cli, "a red ball on a white wooden table", seed 11), a
mask box 150x120 of empty table at x 20, y 360 (left of the ball), "a small green cube on the table", seed 42. The
binary without the tone match and the one with it, one after the other; the model crop is the same in both.

| Measure | Without | With |
|---|---|---|
| Time | 204 s | 204 s |
| Changed pixels outside the mask | 0 of 244,144 | 0 of 244,144 |
| Inside the box against the original, clean table 60x40 at (36, 436): mean R, G, B difference, mean abs | -4.2, -0.6, -0.2; 1.74 | +1.8, +0.7, +0.1; 0.93 |
| The same near the top edge, 40x30 at (36, 376) | -5.9, -1.9, +0.6; 4.54 | +0.4, +1.2, +1.4; 2.46 |
| Step at the box edge (band 12 to 20 px in against 12 to 20 px out), bottom and left sides; the original picture gives 0.7 and 0.3 | 3.0 and 1.9 | 0.5 and 1.5 |

The top and right sides are not counted: the top crosses the table edge, and the cube stands in the right band.
Read by eye, also with the contrast stretched 5 times: without the match the box shows as a grayer, bluish rectangle,
its top edge clear. With the match the top and left edges are gone. One faint seam stays on the right, next to the
cube: there the original table has a pink cast from the ball, and the model drew a neutral table; one gain and offset
for the whole crop cannot follow a cast that changes across it. The cube's shadow is also cut at the box edge (the
mask is a box; a larger mask holds the shadow).

The pictures were read by eye and not kept (they are test output, under 1 MB each).

### Local tone match, 4 Dec 2026

The same setup and the same kind of picture, made again (sd-cli, "a red ball on a white wooden table", seed 11,
512x512), the same mask box 150x120 at x 20, y 360, "a small green cube on the table". Two real inpaint runs with the
new build, seeds 42 and 7 (168 s and 203 s, $0). A wrapper kept each model crop, and the binary of main (global match
only) merged the same crop again for the comparison. Outside the mask 0 pixels changed in all four results.

Measure per side, in the band 12 to 20 px inside the box edge: the offset, the mean of the result minus the original
per channel (0 is no seam from tone), and its colour part, R minus B (a pink cast is R up, B down; grain and shadow are
mostly brightness). Edge positions where either result is more than 48 levels off in the band (the cube, its shadow)
are left out, the same ones for both. The spec's step (band inside minus band outside) is given with the original's own
step: on these crops main was already near the original's floor (top, bottom, left 0.6 to 2.8 against 1.2 to 2.7), so
the offset is the finer measure. The right side keeps 20 to 26 of 80 positions: the cube and its shadow stand there,
and its step of about 100 is the dark groove of the table just outside.

| Side | Seed 42, main | Seed 42, local | Seed 7, main | Seed 7, local |
|---|---|---|---|---|
| Top: offset R, G, B; R minus B | +0.7, -1.9, -2.2; +2.9 | +1.0, -0.1, -0.8; +1.7 | -0.9, -0.6, -1.6; +0.7 | -1.7, -1.6, -1.8; 0.0 |
| Bottom | +1.8, +0.4, -1.4; +3.2 | 0.0, -0.4, -1.4; +1.3 | +2.0, +1.3, +1.0; +1.0 | 0.0, +1.8, +0.8; -0.9 |
| Left | +1.6, -0.1, -1.2; +2.7 | +0.9, +0.8, -0.7; +1.6 | -0.6, -3.0, -2.2; +1.6 | -1.9, -1.8, -2.6; +0.7 |
| Right (cube side, near the ball) | -0.4, -2.4, -4.3; +3.9 | -0.7, -2.9, -3.9; +3.2 | -12.7, -11.5, -8.8; -3.9 | -9.8, -8.9, -7.7; -2.1 |
| Step, top, bottom, left (original 1.4, 1.2, 2.7) | 1.1, 2.1, 2.8 | 1.4, 1.8, 3.0 | 0.6, 1.1, 1.2 | 0.3, 0.6, 0.6 |
| Inside, 30x30 cells without the cube: mean abs offset | 1.54 | 1.27 | 2.66 | 2.49 |

What it shows: the colour part falls on every side, top, bottom and left R minus B 2.9 to 1.5 (seed 42) and 1.1 to
0.5 (seed 7, mean abs). The brightness offset falls with seed 42 (mean abs 1.2 to 0.7) and not with seed 7 (1.5 and
1.6). The cast side itself cannot be judged well: the cube and its shadow stand in that band in both runs, and the
model's shadow, not tone, gives seed 7 its -9 there. A tighter map near the edge (radius 8) was tried on the kept crops:
under 1 level better on top, bottom and left, but it drew the dark groove and the shadow on the ring into the mask on the
right (seed 42 right 2.5 to 5.3), so it was left out.

Read by eye with the contrast stretched 3 times: with main the box shows as a pinkish (seed 42) or bluish (seed 7)
rectangle; with the local match that tint is mostly gone and the top and left edges are hard to find. What still shows:
the model's wood grain does not continue the original's lines, so a faint box stays where the lines break, mostly on
the bottom edge; no tone match can fix that. The cube's shadow is cut at the box edge: outside the mask the result is
the original exactly, so a mask with room below and beside the object is the way to keep a shadow (the mask is not grown
on purpose, to keep that promise).

The pictures were read by eye and not kept (test output).

## Camera angles, real run 4 Dec 2026

Worktree build, CPU only (`sd-cli --list-devices` showed only the CPU; `SCRIPTVOX_SD_ARGS="-t 4 --vae-tiling --backend
cpu"`, `nice -n 19`), a scratch data folder, pin 1043, seed 42 (the default). The scene was made by the tool: `generate
--kind image --model flux2-klein-4b-local --aspect 1:1 --seed 7` (450 s), "a small round wooden cafe table by a large
window in daylight, a white coffee cup on a white saucer, a small green potted plant, a red wooden chair behind,
eye level, medium shot". The model joined the cup and the plant: the result is a terracotta cup with a handle, a
plant in it, on a white saucer; a round wood table on a black stand, two red chairs, a window on the left. A slightly
high camera. No faces. Then `edit-image cafe.png --angle <name>` for all 6 names, one at a time. Read by eye: the
asked camera, and the same scene (objects, colours, layout).

| Angle | Time | Seen | Pass |
|---|---|---|---|
| `from_above` | 590 s | Looks down on the round table top: the plant cup on its saucer from above, the red chair, the window sill, the floor | yes |
| `wide` | 641 s | The camera far back: the same table, cup and red chairs small in a room, the window wall and the street beside them, more chairs | yes |
| `close_up` | 579 s | The cup with the plant and the saucer fill the frame, the wood grain of the table, a red chair and the window soft behind | yes |
| `from_right` | 533 s | A new camera across the room: the window corner is now the background, the table with the cup on the right, two red chairs nearest. Same objects and colours, but the chairs are placed again | yes, weak |
| `low_angle` | 466 s | A true worm's-eye camera: the table from below, the plant over its edge, red chair legs, the wall and the window above. But the table edge is red, not the warm wood | no (angle right, colours not) |
| `from_left` | 590 s | Nearly the reference camera: the window still on the left, the chairs placed again around the table | no |

3 clear passes, 1 weak (`from_right`), 2 fails. The first words for left and right ("the camera has moved 90 degrees around the scene to
its left side") kept the camera in both (from_left 568 s, from_right 576 s: the same table from nearly the same side,
the handle flipped, a chair moved). A probe through `--prompt` with orbit words that say where the near and far edges
go ("walked a quarter circle around the scene to its right and now looks back toward the left; what was on the left
edge is now far in the background") moved the camera, so those words were shipped. `--angle from_right` with the shipped words then gave the same
file as the probe, byte for byte (533 s). The mirror words for `from_left` did not
move the camera on this scene: its left edge is the window, and the camera cannot stand outside it. No chain from a
nearer view was tried. The pictures were read by eye and not kept (test output).

### Second scene: chain, colour words and new side words, 4 Dec 2026

The same setup (`--backend cpu`, `-t 4 --vae-tiling`, `nice -n 19`, seed 42), measured under a machine load of about
20, so the times are high. A new scene made by the tool: `generate --kind image --model flux2-klein-4b-local --aspect
1:1 --seed 7` (1319 s, it gave 1024x1024; scaled to 512x512 with FFmpeg Lanczos), "Inside a quiet cafe in daylight,
eye level, medium shot. In the middle, a small round table with a light oak wood top on one black metal leg. On the
table a white coffee cup on a white saucer and a yellow lemon. A large window on the back wall. On the left side of the
room a tall green potted plant on the floor; on the right side a blue wooden bookshelf with books. One red wooden chair
behind the table. Open floor space on both sides. No people." The
result has all of it: the plant in a white pot at the left wall, the shelf against the right edge, the window behind.
So the room has a wall or shelf at both edges, not open floor. No faces. Eight pictures in all, read by eye.

| Try | Input, words | Time | Seen | Pass |
|---|---|---|---|---|
| `wide` | the scene, shipped words | 691 s | The camera far back in a narrow room: the same table, cup, lemon, red chair, plant, window. The shelf runs longer and got small plants on top | yes |
| (a) chain: `from_left` | `wide.png`, shipped words | 454 s | Nearly the `wide` picture again, the camera a little nearer. The camera did not move to the left | no |
| (b) `low_angle` | the scene, `--prompt "Colours and materials: the round table top is pale natural oak wood, the table leg and base are black metal, the chair is red, the bookshelf is blue, the floor is gray concrete, the walls are white."` | 453 s | A true worm's-eye camera under the table: the pale oak top from below, the black leg and base, the red chair, the blue shelf at the right, the plant at the left, the window above. The cup and lemon are on the top, so out of view, as from below they must be. Every colour kept | yes, with `--prompt` |
| `from_right` | the scene, shipped words | 417 s | The camera turned to a corner, but the room changed: a second window and a second plant, the shelf only a strip at the right edge (it should be nearest) | no |
| (c) `from_right`, new words | the scene, plain `--prompt`: "the camera now stands at the right wall and looks toward the left wall; the wall that was behind the scene is now on the right edge; the objects on the right are nearest" (full text in the probe below the table) | 432 s | The camera still near the front; the shelf now runs along the right wall; a second table and a second red chair appeared | no |
| (c) `from_left`, new words | the same words for the left | 422 s | The camera still faces the window; the red chair moved to the left foreground, the table to the back right | no |
| `from_above` | the scene, the same colour words as `low_angle` | 429 s | Looks straight down on the round pale oak top: the cup of coffee on its saucer, the lemon, the red chair, the blue shelf at the right, the plant at the left wall, the window sill. One object too many: a second potted plant by the window | yes, weak (an extra plant) |

The (c) words, for the right (the left is the mirror): "Side view from the right: the camera now stands at the
right wall of the room and looks across the room toward the left wall. The wall that was behind the scene in the
reference picture is now on the right edge of this picture, seen at a steep angle. The objects that were on the right
side of the reference are now nearest the camera, large in the foreground and seen from their side; the objects that
were on the left side are now at the back, small." Then the same sentence as `angle_prompt`. Not shipped.

What it shows. (a) The chain does not help on this scene: from `wide` the model copied `wide`, as it copies the
original, so no chain was built. (b) `low_angle` passed with colour words (no control: `low_angle` without them was not run on this scene; the red table was on the first scene): the hint went into the finding's fix and the help
of `--prompt`; no colour fix after the picture was tried (a gain per channel cannot undo one object that changed hue).
(c) Left and right: 3 word sets (90 degrees, quarter circle, stands at the wall) and one chain, about 8 tries on two
scenes. Only one was a pass, a weak one (`from_right`, quarter circle words, first scene); on this scene every try kept a
front camera and moved the objects instead. The row stays partial. On this scene: `wide` and `low_angle` (with colour words) pass,
`from_above` (colour words) passes weakly, `close_up` was not run (the 8 picture budget), `from_left` and `from_right` fail. The
pictures were read by eye and not kept (test output).

### Third scene: a depth turn for left and right, 4 Dec 2026

The same setup (`--backend cpu`, `-t 4 --vae-tiling`, `nice -n 19`, `OMP_NUM_THREADS=4`, seed 42), a scratch data
folder with `setup image-local` and `setup depth`. A new scene made by the tool: `generate --kind image --model
flux2-klein-4b-local --aspect 1:1 --seed 7` (1202 s, 1024x1024, scaled to 512x512 with Lanczos): "A bright living room
seen at eye level, medium wide shot. In the middle of the room a yellow fabric armchair, beside it a small round black
side table with a white lamp. On the left side, a tall green potted plant in a white pot standing on open light wooden
floor. On the right side, a blue round floor cushion on open light wooden floor. A plain white wall with one window
behind. Open floor space on both sides. No people." The result has all of it: plant left, yellow chair in the middle,
black table with a white lamp, blue cushion right, a window, a side wall at the left edge. No faces. Six image model
pictures in all, each read by eye; the warps alone (no model) were tried first and read too.

| Try | Time | Seen | Pass |
|---|---|---|---|
| Control: `from_left` with the model's angle words (the method before; by mistake a binary of another worktree's build in the shared target folder, its prompt was the shipped angle words of main) | 501 s | The camera did move to the left: the chair is seen from its left side, the plant large and nearest. But the room was drawn again: a second plant, a second and third window, the lamp table gone | no (layout) |
| Free warps, no model: 20 degrees, relief 10 percent | a few seconds each, not timed | Reads as a small pan: the camera hardly moved. Relief and degrees were raised to 25 and 18 percent (gaps 23 and 18 percent of the picture) | - |
| Depth turn `from_left`, first warp | 456 s | The plant now large and nearest, the cushion farther, the right wall opens: a small move to the left. But the white lamp base turned dark, a small gold thing appeared by it, a table leg doubled, a brown smear at the right edge. Cause: the warp dropped the pixels on both sides of every depth step and the mask grew 15 px over them, so the thin lamp was all mask and the model drew it again | no (colours) |
| Depth turn `from_right`, first warp | not kept (the output was cut) | The mirror of it: the cushion nearest and large, the plant smaller, the window wall opens on the left. The lamp base again dark | no (colours) |
| Fix in the warp (free warps read before) | - | Only the far side of a step is dropped; the mask grows only over pixels at the far depth; the pre-fill reads only the far side. The lamp stays white in the warp; gaps 15 and 13 percent | - |
| Depth turn `from_left`, shipped | 511 s | The camera a small step to the left: the plant large in front at the left edge, the chair seen a little from its left side, the cushion farther back, more of the right wall. The same plant, yellow chair, black table, white lamp, blue cushion, window and floor, in the same places. Marks: a thin dark dotted outline along the chair and the plant, a faint shade of the lamp behind the real one | yes, weak (small turn, edge marks) |
| Depth turn `from_right`, shipped | 463 s | The camera a small step to the right: the cushion large and nearest, the plant smaller and farther, more of the left wall and window. The same objects, colours and places. Marks: the dotted outline along the chair, a faint double of the thin table leg | yes, weak (small turn, edge marks) |

A free try to drop the outer pixel of a near object too (so no dotted outline) gave a yellow halo around the chair
instead; it was left out.

What it shows. The depth turn is the first method that keeps the same room on a side view: every object, colour and
place stays, and the camera moves to the asked side (near objects on that side grow, the far side shrinks, the opposite
wall opens). It is a small turn, about 25 degrees on paper (the depth is relative, so the relief is set, not measured):
the main object is still seen mostly from the front, so it is not a quarter circle view. Thin dark marks stay at the
edges of near objects (the Small depth model's soft edges). Both are weak passes under the strict bar, so the OpenArt
row stays partial: 5 of 6 clear angles on one scene is not reached (left and right weak here; the other 4 angles were
not run on this scene, because with 2 pictures left 5 of 6 could not be reached). The pictures were read by eye and
not kept (test output).

### Depth turn, larger and cleaner, 5 Dec 2026

No depth model and no image model on this machine (none downloaded), so only the warp was run: the plugin's `turn` with
a stand-in depth, on the repo's fixture photos, CPU, 512x344. The check is `plugins/depth/check_depth.py` (run by `just
test`); it can take another plugin file, so the same numbers were taken from main's plugin. Stand-in depths: "scene" is
`alpine-ridge.jpg` as the far ground (nearness rising to 0.35 at the bottom), an ellipse cut from `forest-trail.jpg`
as a near object (nearness 0.9) and a thin white pole (0.7), with a 3 px blur on the depth for the soft edges of a
depth model; "landscape" is `alpine-ridge.jpg` with only that ground depth (0 at the top, 1 at the bottom). Synthetic
depth: the numbers say what the warp does with such depth, not what Depth Anything gives on a real photo.

Where the seam came from (read by eye at 3x and 8x, and in the numbers): (1) the soft depth edges give the pixels of a
step depths in between; the warp throws them into the gap as dots and thin curtains, and because they are nearer than
the far side they were kept out of the mask, so the model never drew over them: the dotted outline. (2) The same soft
depth split the thin pole: its edges moved less than its middle, a double (the "faint double of a thin leg"). (3) The
pre-fill (OpenCV Telea) pulled colours from the near object beside the gap: dark trunk and red bag smears in the gap,
which the model then copies from the reference (the "faint shade of the lamp behind the real one"). The blend (the 8 px
feather of the inpaint) was not the cause. Fixes in the plugin: at a step (the depth changes by over 4 px of parallax
within 9 px, and that is most of its change within 25 px, so a floor's smooth slope is not a step) each pixel takes the
near or the far depth around it, whichever is closer, 4 px into the soft tails too; kept pixels left in a gap (under 40
px, or 1 to 2 px wide) join the mask; the pre-fill takes each row of a gap from its far side, mirrored over the kept
pixels at that depth (so a thin pole behind is not copied in), softened up and down.

Seam measure: kept pixels with at least 15 of their 5x5 neighbours in the gap, per 1000 pixels of gap border. "Dark
gap": the share of gap pixels darker than 90 (the near object's trunks; the far ground and sky are bright).

| Plugin | Scene, ask | Degrees reached | Parallax | Gaps | Seam | Pole | Dark gap |
|---|---|---|---|---|---|---|---|
| main (4 Dec) | from_left (25) | 25 | not given | 30.6 % | 60.3 | 1 piece | 13.5 % |
| main (4 Dec) | from_right (25) | 25 | not given | 30.8 % | 61.5 | 2 pieces | 1.6 % |
| main (4 Dec) | from_left (40) | 40 | not given | 37.0 % | 21.8 | 1 piece | - |
| main (4 Dec) | from_right (40) | 40 | not given | 37.6 % | 19.7 | 2 pieces | - |
| new | from_left (40) | 25 (the floor) | 26.3 % | 28.4 % | 6.1 | 1 piece | 0.8 % |
| new | from_right (40) | 25 (the floor) | 23.2 % | 29.2 % | 3.6 | 1 piece | 0.2 % |
| new, floor 15 (tried, not shipped) | from_left (40) | 15 | 15.7 % | 19.6 % | 1.2 | 1 piece | 0.5 % |
| main (4 Dec) | landscape (25) | 25 | 23.6 % (1) | 10.3 % | 3.4 | - | - |
| new | landscape (40) | 35 | 33.4 % | 18.1 % | 0 | - | - |

(1) Main gives no parallax; this is the new plugin's warp at 25 degrees, which on the landscape (no depth step, so
no snap) is main's geometry: its gaps are the same 10.3 %. So on gentle depth the turn grew from 25 to 35 degrees and
the parallax from 23.6 to 33.4 % of the width; on the scene with a near object it stays 25 degrees, as on main, and
is only cleaner.

The check fails at seam over 15, a pole in 2 pieces, a dark gap over 10 %, a turn under 25 or over 40 degrees, gaps
over the cap at a turn above 25, or a landscape turn under 30 degrees or 25 % parallax; on main's plugin it fails on
each (asked 40: seam 22 and 20, 2 pieces, gaps 37 % at 40 degrees; at its own 25: seam 60 and 62, 13.5 % dark). Read by eye
(contact sheets, scratch, not kept): with the new plugin no dotted line stays by the gaps, the pole is one, and the gaps
hold mirrored ground and sky with no trunk or bag colour. The landscape at 35 degrees is a strong move (the near ground
slides about a third of the width); its stand-in depth makes the trees of `forest-trail.jpg` lean, because every pixel
of a row has one depth there. On the scene the turn stays at the floor, 25 degrees: the near object opens gaps of
over a fifth of the picture at any larger step, and the finding says the turn is small. A first try let the turn step
down to 15 (gaps under a fifth there too), but then a scene with a large near object turned less than on 4 Dec, so the
floor is the 4 Dec turn. The real room of 4 Dec had 15 and 13 % gaps at 25 degrees, so by the same scale it may turn
to about 30 (not run). Not run: the
fill model on the new warp, the real depth model, other pictures. A new plugin file means a new plugin folder, so an
install runs `scriptvox setup depth` again (the packages come from the uv cache, the model is kept).

## Open

- Angles: `from_left` and `from_right` are a depth turn (weak passes on one scene, 4 Dec: edge marks, 25 degrees). The
  larger turn and the seam fix of 5 Dec were checked on the warp with a stand-in depth only: the real depth model and the
  fill model were not run on them, so the filled picture is not seen. Not done: a quarter circle side view, other
  seeds, a GPU row or a larger model. With the model's angle words left and right kept a front camera on two scenes and
  drew the room again on a third. The turn was run only at 512x512: it warps the picture at its own size (no 1
  megapixel cap as for the other angles), so a large photo is not tested for memory, and its fill comes from a model crop
  that is scaled up. The cafe scenes were not run again with the turn. `close_up` was not run on the second scene; no angle but left and right was run on the
  third.
- Inpaint seam: tone is matched globally and locally (4 Dec). A faint box can stay where the model's texture (wood
  grain) does not continue the original's; a seam blend on texture (for example a wider feather or a Poisson blend) is
  open. Next to a shadow or a dark line the ring has few pixels, and the local map there can be off by a few levels.
  A mask box with a short side over about 380 px: the widest map (radius 64) may not reach its middle, which then gets
  only the global match.
- Shadows: the mask is not grown, so a shadow that falls outside the white is cut; the user gives a larger mask.
- Not run: a GPU through this path, macOS and Windows pins, a picture over 1 megapixel, a gray (soft) mask.
