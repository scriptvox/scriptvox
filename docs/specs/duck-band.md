# Brief `duck: band` (MILESTONE-RIVALS M5, 2 Dec 2026)

Why: HyperFrames claims a sound chain that carves the voice band out of the music bed (idea only). Our duck lowered
the whole bed under the voice, so the music lost its bass and its shine each time the voice spoke.

- `"duck": "full"` (default, as before): the whole bed goes about 9 dB down while the voice speaks.
- `"duck": "band"`: the bed is split at 300 Hz and 4 kHz (FFmpeg `acrossover`, 4th order); only the middle band, where
  speech lives, is compressed under the voice (ratio 8, quick attack, 350 ms release); the three bands are added
  back. Another value is exit 2. In the plan id only when not `full`, so an old brief keeps its id.
- `resume --brief` now carries `duck` and `motion_blur` (the second was missed on 2 Dec and is fixed here).

Measured, 2 Dec 2026: the same 2-scene video (local voice `am_michael`, bed `pulse`), `full` against `band`, seconds 1
to 4 of the mix while the voice speaks: below 70 Hz (music only) -42.7 dB RMS with `full` and -38.7 dB with `band`, so
4.0 dB more of the music's bass stays under the voice; the same bed alone is -31.5 dB there.

Not done: `edit --music` keeps the full duck. A band choice per voice (a high voice would want other split points).
