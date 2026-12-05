# Shot cut accuracy of `analyze` (MILESTONE-RIVALS M5, 2 Dec 2026)

Why: rea-video publishes the accuracy of its shot boundaries (idea only). Ours had no published number.

Labels: fades and dissolves are shot boundaries too, as in shot-boundary benchmarks (the first table below counted
them as not cuts, and is kept as it was measured). A hard cut is found when a cut is within 0.25 s of it, a soft join
when a cut falls inside its span with 0.3 s of slack.

Method: `scripts/eval_cuts.py <scriptvox> <ffmpeg> <folder> [threshold]` makes a labelled set with FFmpeg's own test
sources (nothing downloaded, the same numbers each time): 12 shots of 3 s at 640x360, 30 fps (moving test cards, a
Mandelbrot zoom, a cellular automaton, gradients, colour bars, the game of life, colour noise, a pan over a larger
card), joined by 7 hard cuts (labelled cuts) and 4 soft joins, 2 dissolves and 2 fades through black of 0.6 s
(labelled not cuts: an editor cuts only at the hard joins). A found cut within 0.25 s of a labelled cut is a hit.

## First results, 2 Dec 2026 (before the fix; soft joins labelled as not cuts)

| Threshold | Found | Recall | Precision | Found on soft joins | Missed cuts | Extra cuts |
|---|---|---|---|---|---|---|
| 0.25 (default) | 18 | 0.71 | 0.28 | 5 | 25.2, 28.2 | 6.5 to 9.0 (9), 14.75, 30.75, 31.25 |
| 0.40 | 15 | 0.71 | 0.33 | 3 | 25.2, 28.2 | 6.5 to 8.5 (9), 30.75 |
| 0.55 | 8 | 0.43 | 0.38 | 2 | 3.0, 11.4, 25.2, 28.2 | 6.75 to 8.25 (4), 30.75 |

What it says:

- The cellular automaton changes its whole picture every frame, and the detector reads that as a cut every quarter
  second (6.5 to 9.0 s). Real footage rarely does this; screen recordings of fast animations can.
- Both cuts next to the colour-noise shot (25.2 s and 28.2 s) are missed at every threshold: a shot of noise looks
  like a change on every frame, so the cut does not stand out.
- Dissolves and fades are found as cuts 2 to 5 times: their middle frames change fast.
- Raising the threshold buys little precision and loses recall. The detector is a frame-difference test at 4 fps;
  these are its limits, not the threshold's.

## The fix, 2 Dec 2026, and the results after it

`pick_cuts` (`src/analyze.rs`) reads the score of every 4 fps sample once, and a cut is:

- a local peak of the score;
- above the threshold, or a clear peak of 0.12 or more over calm sides (4 times each side's mean): a soft join
  between two still shots scores only 0.16 to 0.23;
- not inside a shot of constant change: rejected when both side windows (0.75 s to 1.5 s away, past a transition)
  are busy (each at least half the peak), or when both next samples are;
- peaks under 0.5 s apart are one cut (a dissolve is one boundary).

| Threshold | Boundaries | Found | Recall | Precision |
|---|---|---|---|---|
| 0.25 (default) | 11 | 12 | 1.00 | 1.00 |
| 0.40 | 11 | 11 | 0.91 | 1.00 |
| 0.55 | 11 | 11 | 0.91 | 1.00 |

Before the fix, with the same labels: 18 found, 12 of them extra, at the default.

Real runs of 1 and 2 Dec, not in the set: a 3-scene video now has both scene boundaries (one before), an 8-scene
video of HTML scenes 5 of 7 (none before), and a scroll clip of a web page no cut. Caveat: the set is small and made
here, and the rules were tuned on it; hand-labelled real videos are still the open proof.

Open: a second test that compares the shot before and after a candidate (rejects a cut inside one shot of constant
change), and hand-labelled real videos (none yet).
