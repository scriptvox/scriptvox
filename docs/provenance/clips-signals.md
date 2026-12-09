# Signals (`signals.rs`): learned from VideoHighlighter, our own scoring in Rust, no code copied

Licence backlog row 17 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 9 Dec 2026: VideoHighlighter, https://github.com/Aseiel/VideoHighlighter, commit `a1ded4c35cbffad0f5c5e30ee5d084439a11037d`, AGPL-3.0: `modules/audio/loudness_bursts.py`, `modules/audio/reaction_bursts.py` (its outline), `modules/segments/motion_curve.py` (its notes).

What we learned: loudness per second against a rolling median, in median absolute deviations scaled to a standard deviation, does not depend on the master's level, where a fixed dB threshold does; a loud passage all through raises its own baseline; a cut is not motion, and frames next to a cut must not count as motion.

What is ours: the unit is the shot, not a run of seconds; three signals (loudness, motion inside the shot from our existing `shots::motion`, cutting pace) each as a capped robust z-score and one mark from 0 to 10; the parts grow by whole shots with our existing `valid_picks`; the reason in words. No line, name, constant, comment or test of VideoHighlighter was copied; the code was written from `docs/specs/clips-signals.md`.
