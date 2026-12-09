# A copy at a quality target: `export --format av1@93`

Licence backlog row 26. "Make the file as small as possible but still looking good" had only fixed CRFs.

- `--format av1@93` (also `hevc@N`, `webm@N`, N a VMAF score from 50 to 99): the copy at the highest CRF whose picture still scores VMAF N. Written as `video.av1.q93.mp4`, so `av1@93,av1` keeps both copies.
- Search (`quality_target.rs`): at most 6 probe encodes, each on short parts of the video (the whole video up to 12 s, else 3 s at 20, 50 and 80 percent); the worst part's mean VMAF decides. The first probe is the middle of the CRF range; then the bracket (highest CRF that met the target, lowest that missed it), the next CRF read off the line between them, never a CRF twice. The highest CRF that met the target wins; if none did, the lowest tried.
- The finished copy is scored again whole, at every 2nd frame like the probes: VMAF's motion part depends on the frame step (on noisy footage every 5th frame read 97.9 where every 2nd read 99.3, 9 Dec). A copy that misses the target gives a `quality_target` warn finding in the answer too. `metadata.json` `formats[].quality`: `target_vmaf`, `crf`, `probes` (crf and the worst part's VMAF of each), `vmaf` (the whole copy) and `met` (the whole copy within 0.5 of the target: the probes sample other frames).
- CRF ranges: av1 18 to 55, hevc 14 to 40, webm 15 to 55. prores and hls take no target (refused, exit 2).

Real run (9 Dec 2026): a 9:16 1080x1920 face video of 6.6 s: `av1@93` took 4 probes (37: 93.4, 46: 91.3, 39: 93.0, 40: 92.8), chose CRF 39, whole copy VMAF 92.7, 290 KB against 374 KB for the fixed `av1` (CRF 34), 105 s on 2 threads.

Tests: `quality_target::tests` (the search on a made-up encoder, a target out of reach, the values) and `export_format_at_a_vmaf_target` (`tests/edit.rs`).

Provenance: `docs/provenance/quality-target.md`.
