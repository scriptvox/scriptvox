# Steady a shaky clip: `edit --stabilize`

Licence backlog row 21 (G103). A phone clip filmed by hand had no fix in `edit`.

- `edit shaky.mp4 --stabilize`: two passes of FFmpeg's vidstab (detect, then transform with 15 frames of smoothing each way, bicubic, and the least zoom that hides the moved edges), a light sharpen, H.264 crf 18; the sound copied as it is. The length stays.
- Alone: with any other edit option it is refused (two calls; deinterlace first).
- Answer `stabilize`: `shake_before_pct`, `shake_after_pct`: how far the picture jumps around its smoothed path, root mean square, in percent of the width, measured by our own code on 160x90 grey frames (a shift search of up to 10 percent of the width; a frame with too little texture counts as still). A steady pan is not shake.
- Moving things in the picture (people, cars) are not camera shake but can lower the measured gain; a repeating pattern (a grid, test bars) matches itself at many shifts and steadies poorly (FFmpeg testsrc: 2.99 to 2.86).

Real runs (9 Dec 2026): a still photo (`fixtures/photos/made-face-clean.jpg`) shaken by a moving crop, 8 s 720p: shake 1.94 to 0.00 percent, no empty edge by eye. FFmpeg `testsrc2` (moving clock and ball) shaken the same way: 2.04 to 1.29. 57 s for 8 s of 720p on 4 cores at nice 19.

Tests: `stabilize::tests` (the shift search, a flat frame, a pan against a jitter) and `stabilize_steadies_a_shaken_picture` (`tests/edit.rs`).

Provenance: `docs/provenance/stabilize.md`.
