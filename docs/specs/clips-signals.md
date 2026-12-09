# Highlights from footage with no speech: `clips --by signals`

Licence backlog row 17, gap G092. `clips` picked parts by the speech (`talk`) or by a vision service (`vision`); footage with no speech and no service had no way in.

- `clips game.mp4 --by signals --count 3`: no service, FFmpeg and our own measures only. The video is cut into shots (`analyze` cuts), each shot gets three signals, each a robust z-score from 0 to 4:
  - `loud`: its loudest second against the median of the two minutes around it, in median absolute deviations (so a quiet and a loud master score the same moment alike);
  - `motion`: how much the picture changes inside the shot (4 frames a second, 0.1 s kept clear of each cut), against the other shots;
  - `pace`: shots starting within 5 s of the shot's middle, against the rest of the video (fast cutting).
- The mark (0 to 10) is the mean of the three; the parts grow by whole shots to `--min` and stay under `--max`, best first, as with `--by vision`. Each clip's `why` names the strong signals with their values ("loud at 11 s (4.0), a lot of motion (4.0)"). No captions (no speech is read).
- A long video keeps all its shots (the vision path caps them to hold down its calls); a long take with no cut is scored in pieces of at most `--max` (real run: a 50 s take with no cut, a 2 s tone at 30 s: the clip 30 to 40 s). The sound is read one second at a time, no copy of the samples is kept.
- Limits: a passage loud all through is its own neighbourhood, so it does not stand out; a still shot with a loud cheer scores on `loud` only.

Real run (9 Dec 2026): 30 s of made footage, three 10 s shots (still and quiet, moving test pattern with a loud tone, still and quiet): one clip, 10.0 to 20.0 s, mark 7, "loud at 11 s (4.0), a lot of motion (4.0)".

Tests: `signals::tests` (a burst against its neighbourhood, the same at another level; the loud moving shot marks highest) and `clips_by_signals_finds_the_loud_moving_part` (`tests/edit.rs`).

Provenance: `docs/provenance/clips-signals.md`.
