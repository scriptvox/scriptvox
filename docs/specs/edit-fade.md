# edit --fade: in from black, out to black

Eval 8 Dec 2026, sentence 54: "Fade in from black at the start and out to black at the end." `edit` had no fade: only `join` had transitions, between clips.

- `edit talk.mp4 --fade 0.5`: the picture fades in from black over the first 0.5 s and out to black over the last 0.5 s, and the sound fades with it (`fade` and `afade`).
- The fades run after the cuts, the speed and the zoom, at the end of the picture chain, so their times are the result's and the progress bar and the look fade too. A logo and a b-roll sit over the chain and do not fade.
- 0.2 to 3 s, and both fades must fit in the result; else exit 2. Alone it is an edit.
- To make room in the MCP tool list, the first sentences of `--layout` and `--background` were cut at their first colon.

Test: `cut_silence_removes_the_pause_and_reframe_makes_it_tall` (`tests/edit.rs`: the mean of the first and last frames under 60 of 765, the middle over 150; `--fade 40` refused). Real run on a 3 s clip: first and last frames (8, 10, 9), the middle (125, 129, 123).
