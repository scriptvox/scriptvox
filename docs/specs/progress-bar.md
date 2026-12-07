# Progress bar (brief `progress`)

- `"progress": true`: a bar along the bottom edge that fills from left to right over the video, in the `accent` colour (default the caption highlight yellow), 1/120 of the height (16 px at 1920). With an `outro` it fills by the outro's start and is gone on the end card.
- Made in the one render: an FFmpeg `color` strip as wide as the frame, laid on with `overlay=x='-w+w*t/D'`. `drawbox` was tried first: its width is read once, so the bar stood full from the first frame.
- Patch: `{"progress": true}` or `false` with `resume --patch`. `clips` treats it as drawn on the frame (no 9:16 crop of a 16:9 video with it).
- Measured 7 Dec 2026, r_ed52d6 (9:16, 11.0 s, outro 2.5 s, accent `#00c2a8`): bar 254, 532 and 1012 of 1080 px at 2, 4.2 and 8 s (23, 49 and 94 percent of the 8.5 s before the outro), none at 10 s; all gates pass; frame at 4.2 s checked by eye: bar under the caption box, clear of it.
- Ideas only: progress bars are common in short-video editors; no code was read.
