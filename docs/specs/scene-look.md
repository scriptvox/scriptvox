# Scene `look` and `look_area` (MILESTONE-RIVALS M5, 2 Dec 2026)

Why: HyperFrames claims a grade that changes in time or covers part of the frame (idea only). ScriptVox had one
`look` for the whole video.

- Scene `look`: the same values as the brief's (`warm`, `cool`, `film`, `punchy`, `mono`, `sketch`, `lineart`, or a `.cube` file of the
  project), on top of the video's look, during that scene only. `natural` adds nothing.
- Scene `look_area`: `[x, y, w, h]` as fractions of the frame; the scene's look covers only that part. It needs a
  scene `look`, and must lie inside the frame (exit 2 otherwise).
- In the graph: after the video's look and before the motion blur, the cards, the captions and the HTML layers, the
  picture is split, the copy gets the look (and the crop), and it goes back over the picture with
  `overlay=enable='between(t, start, end)'` of its scene, as scene overlays do. Captions keep their colours.

Real run, 2 Dec 2026: three scenes over one colourful page picture: no look, `mono`, and `mono` on `[0, 0, 0.5, 1]`.
At 1.5, 5 and 9 s: colour; all grey; grey on the left half only (the yellow button and the teal band on the right stay
in colour). Captions are in colour in all three.

Not done: a look that changes inside one scene (a ramp from one look to another), and an area that moves.
