# `edit` output at -14 LUFS, and the clip factory hand eval

Found in the clip factory hand eval (3 Nov 2026): a clip cut from a quiet talk kept the talk's level, -20.6 LUFS, and
`check` warned. `make` always masters to -14 LUFS; `edit` did not.

- After the encode, `edit` measures the output (`audio::measure`). Outside -14 plus or minus 1 LU, one linear
  `loudnorm` pass on the sound only (picture copied), `-shortest` so the new AAC start delay does not leave the sound
  a frame longer than the picture. `metrics.loudness_lufs` reports the target or the measured level.
- A video with no sound is left as it is.

Measured: the 36.95 s clip (captions, 9:16) -20.6 to -14.9 LUFS on `check`, A/V drift 22.3 ms (one frame is 33.3);
a plain 30 s cut -14.9 LUFS, drift 7.0 ms.

Eval: a 4 min 53 s talk made for the test (Edge narration over a still, no burned captions). `analyze --transcript`
59 s, 40 sentences (12.5 KB of JSON); the skill's rule (start 0.15 s before the first sentence, end 0.2 s after the
last) cut sentences 3 to 7 in 6 s; `check --hear` 115 of 120 words; captions read and end with the last word (sheet).
The slideshow gate failed because the test talk is one still picture, as expected.

## Alone (8 Dec 2026, eval sentence 42)

"Make my voice louder and the music quieter": every edit already brings the sound to -14 LUFS, but with no other change the edit was refused as "nothing to do". Now `edit --loudness` is that step alone: the picture is copied (the same bytes), the sound measured and brought to -14 LUFS in one linear pass. A test tone at -55.8 LUFS came out at -14.0. The music under a voice in the same clip cannot be lowered on its own: that needs voice apart from music, gap G218. To make room in the MCP tool list, the first sentence of `clips --parts` was shortened.

Test: `cut_silence_removes_the_pause_and_reframe_makes_it_tall` (`tests/edit.rs`: `--loudness` alone, `loudness_lufs` within 1 of -14).
