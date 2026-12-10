# Takes compared in pairs (`judge::first_is_better`, `make.rs` `judge_shot`): learned from SeeCut, our own code

Licence backlog row 15 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 10 Dec 2026: SeeCut, https://github.com/YeJe-cpu/SeeCut, commit `b05d7ed27404a064060e0d370402f562b0c0c02e`, PolyForm Noncommercial 1.0.0: `README.en.md` (the judge claim), `skill/seecut/scripts/agy_judge.py` (the pair mode: two runs with X and Y swapped, a winner only when both agree, else a tie, and invalid when a run fails) and `scripts/schemas/pair.json`.

What we learned: a score from a vision model moves with the prompt; "which of the two" asked in both orders is steadier; a winner must win both orders.

What is ours: pairs only for takes whose score is close to the leader's (the score still screens out a clearly wrong take, so fewer requests); a challenger replaces the leader only on two wins, a split keeps it, a failed request keeps the scores' pick; one picture per take (a frame from the middle), both in one request; the measurement in `takes.md`. No line, prompt, schema or comment of SeeCut was copied.
