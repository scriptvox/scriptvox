# Drama parts in a recap (`write_remix.rs` `build`, `finish`): learned from NarratoAI, our own code

Licence backlog row 28 (`docs/plan/LICENCE-REWRITE.md`), G220.

Read on 11 Dec 2026: NarratoAI, https://github.com/linyqh/NarratoAI, commit `29a11b6cdf61b69ba90321fc5babc160e0ca2657`, MIT (since 2 Jul 2026): `app/services/short_drama_narration_validation.py` (parts that play the original sound, the opening part narrated, a limit on original-sound parts in a row, narration density against the part's length).

What we learned: a recap reads better when a strong line of the drama is heard at full level between narrations, and the order needs a rule so the viewer is not left with the drama alone.

What is ours: the part is a flag on our existing line-number parts (times still come from the lines, never the model); the scene reuses our `seconds` and `sound: keep`; our two rules (first part voiced, at most two in a row) and the fault text asked once more; the words target counts only voiced parts; narrate and documentary turn it off. No line, prompt or message of NarratoAI was copied.
