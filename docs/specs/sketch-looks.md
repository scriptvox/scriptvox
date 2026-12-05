# Looks `sketch` and `lineart`: a photo or clip as a drawing

Gap G213: OpenArt has photo to sketch (closed product, public pages read 2 Dec 2026, idea only). ScriptVox looks
changed only the colour.

- Two more names for `look` and a scene `look` (with `look_area` too): `sketch` (soft pencil strokes on a cream
  paper tone) and `lineart` (clean black lines on white). `media::look` gives the filter.
- FFmpeg filters only, no model: grey, a small blur, `edgedetect`, `dilation` (thicker strokes), `negate`. `sketch`
  then softens the strokes and tints the paper (`lutrgb`); `lineart` sends every grey to black (`colorlevels`).
- One linear chain, because the graph pastes a look between two labels. No paper grain (it would hide a frozen
  picture from the slideshow gate).
- The chain ends with `scale=out_range=tv,format=yuv420p`. Without it the grey steps made a full-range video
  (`yuvj420p`, measured).
- Captions, cards and the logo are drawn after the look, so they keep their colours and their box.

Measured 2 Dec 2026, `tts: none`, 1280x720, a `testsrc2` still and the fractal fixture: run r_27f11f (video `sketch`,
scene 2 `lineart` with `look_area` on the left half) and run r_56eb6c (video `lineart`, scene 2 `sketch` on the right
half). All 9 gates pass (contrast of the captions 9.1 to 1). Sheets checked by eye: lines are dark and clear, the
captions are readable, the area look stops at its edge. Output `yuv420p`, limited range.

Agent use: `{"look": "sketch"}` in the brief, or on a scene `{"look": "lineart", "look_area": [0, 0, 0.5, 1]}`,
through `make --brief b.json --json` or the MCP `make` tool; on a run, `resume RUN --patch '{"look": "lineart"}'`.
The names are in `scriptvox schema brief`.

Keep the caption box: with `caption_box: 0` white captions sit on light paper, and gate `contrast` warns (run
r_7ee0ff, 1.1 to 1, `brand-kit.md`).

Test `media::tests::looks_are_known_or_refused` (each name maps to a filter with no pad labels).

Open: no real photo or clip in the measured runs (the repo has no photo fixture); a busy photo gives many strokes.
