# Subtitle fit to speech (`subsync.rs`): learned from AutoSubSync and alass, rewritten in Rust, no code copied

Licence backlog row 22 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026: read the source, understand the logic, write our own in Rust.

Read on 8 Dec 2026:

- AutoSubSync, https://github.com/denizsafak/AutoSubSync, commit `865e98936be235fa1afc0efc828b5c1f657b1da7`, GPL-3.0. A desktop app that drives other sync tools; read `main/sync_auto.py` and `main/sync_core.py` to learn what it adds (tool choice, frame-rate guess, a split mode and its penalty, file handling).
- alass, https://github.com/kaegi/alass, commit `874f02d9577182752a0f969b6d6b98fd65bdf1fc`, GPL-3.0. Read the overview and public functions of `alass-core/src/lib.rs`: subtitle lines and reference lines as time spans, a score from their overlap, one best offset, or a different offset per line at a split penalty, and scale factors for frame-rate changes.

What we learned: score a move by how much the moved lines overlap the reference; one offset unless a jump pays for its penalty; try the usual frame-rate scales.

What is ours: the reference is the speech of the video itself (the complement of FFmpeg `silencedetect`, which `edit` already reads), not a second subtitle file; a 50 ms mask with prefix sums for the overlap; one dynamic-programming pass over a grid of shifts with a fixed jump cost in seconds, and the walk back from one table of choices; seven scales; the `@sync` value form on `edit --captions-file`, the fitted SRT as an artifact, the before and after share of caption time on speech, and a warning when the fit is weak. No line, name, constant, comment or test of either project was copied; the code was written from `docs/specs/subsync.md`.
