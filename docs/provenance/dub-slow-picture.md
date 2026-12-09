# Picture slowdown for a long dub line (`edit_speed::slow_for_lines`): learned from pyVideoTrans, our own code

Licence backlog row 5 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 10 Dec 2026: pyVideoTrans, https://github.com/jianchang512/pyvideotrans, commit `f019412d3dd1a2a86b5a3847051f1da092f6a507`, GPL-3.0: `videotrans/task/_rate.py` (`_calculate_adjustments`, `_cut_video_get_duration`, `_video_speeddown`).

What we learned: slow the shot under a line whose dub runs long, up to a cap, optionally sharing the overrun with the voice's speed-up; lay every later time from the slowed length.

What is ours: the slowdown is offered only for what our fit order (rate, gap, voice limit) leaves; one range per line over its room, searched against our `fit::fit_line` with 3 percent headroom, through the one time map of `edit --speed` (ease included); given as data (`slow_picture`: speed ranges, moved lines, time map) for two calls. No line, name, constant or comment of pyVideoTrans was copied.
