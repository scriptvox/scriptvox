# True peak in the loudness gate (`gates.rs` `true_peak`): learned from onetake, our own code

Licence backlog row 27 (`docs/plan/LICENCE-REWRITE.md`), G222, owner rule of 8 Dec 2026.

Read on 13 Dec 2026: onetake, https://github.com/feitangyuan/onetake, commit `10ca725efa17697e31fd48394df0921b18509d97`, PolyForm Noncommercial 1.0.0: `README.md`, `scripts/verify_promo.py` (its legs: cadence, rest, burst, audio peak and clipping, continuity), `scripts/probe.py` (the carry score at each boundary, from page element identity), `scripts/legible.py` (word size while it is read).

What we learned: a film check should read the peak of the sound, not only its loudness; a carry score needs element identity; the rhythm legs did not decide by the author's own notes.

What is ours: the peak comes from the one FFmpeg pass our gates already run; the limit is our own master's limit plus 0.5 dB; it lives inside our `loudness` finding with our fix line. No line, threshold or text of onetake was copied.
