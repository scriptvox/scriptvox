# Brief `look`: one colour grade for the whole picture

Gap: ComfyUI ships grading blueprints (colour curves, film looks), Remotion and HyperFrames users grade with CSS
filters. ScriptVox had none.

- `look`: `natural` (default, no filter), `warm`, `cool`, `film`, `punchy`, `mono`, `sketch`, `lineart` (`sketch-looks.md`). `media::look` gives the FFmpeg
  filter. It goes on the background track before behind titles, cards, the logo and captions, so text keeps its own
  colours (yellow karaoke stays yellow in `mono`).
- No film grain: per-frame noise would hide a frozen picture from the slideshow gate.
- Fault fixed with it: an unknown `transition` panicked after TTS (exit 101, no envelope). `make` now checks
  `transition` and `look` names first: exit 2 with the list of names.

Measured 3 Nov 2026: one still and one Wan clip in each of the 6 looks, all gates pass, the difference is clear on a
side-by-side sheet; a gradient-only video in `mono` works (empty graph case). Test `media::tests::looks_are_known_or_refused`.

`.cube` (5 Nov 2026): `look` also takes a 3D LUT file, relative to the brief or the brand file (HyperFrames #27, ComfyUI colour blueprints). FFmpeg `lut3d`, same place in the graph, so text keeps its colours. A file with no `LUT_3D_SIZE` line stops at `plan`, before any voice.

## On `edit` (8 Dec 2026, eval sentence 44)

"Make it look warmer, like sunset": only a brief had `look`. Now `edit --look NAME` takes the same names (`warm`, `golden`, `cool`, `film`, `teal_orange`, ...) or a `.cube` file in the project folder, through the same `media::look` and its checks. It runs after the cuts and the crop and before the zoom and the progress bar, so the bar keeps its colour. Alone it is an edit. A wrong name is exit 2 with the list. To make room in the MCP tool list, the first sentences of `--words` and `--enhance` were shortened.

Test: `cut_silence_removes_the_pause_and_reframe_makes_it_tall` (`tests/edit.rs`: `warm` moves the frame's mean red minus blue up by more than 5; on the test clip -7 to +5).

8 Dec 2026 (eval sentence 55): `edit --look "mono@0:05-end"` puts the look on one part of the result (seconds or M:SS, `end` for the end, as `--keep` reads them): the picture is split, one copy graded, and the graded copy shown over it only in that time (`overlay` with `enable`), so any look works, a chain or a .cube. A .cube path with an `@` stays whole when the part after it is not a range. Test: `cut_silence_removes_the_pause_and_reframe_makes_it_tall` (`tests/edit.rs`: colour early, grey after 1 s). Real run: at 0.5 s (0, 254, 252), at 2 s (179, 181, 181).
