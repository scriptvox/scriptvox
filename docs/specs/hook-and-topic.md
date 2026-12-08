# Hook title card and `make <topic>` (night of 2 Nov, polish)

- `make --hook "text"` (or `hook` in the brief): a big centred headline (1.5x the caption size) in the same 65% black box for the first 1.6 s, with a short pop-in and fade. It is measured with harfrust and wrapped greedily inside 86% of the frame width (libass never re-wraps), escaped like captions, and checked by the text lint.
- `scriptvox make "<topic>"` with no script or brief: exit 10 `kind:"script"`. The calling agent writes the narration (PLAN-R1 D3: no LLM call in v0.1), and `next` points to `scriptvox schema brief`.
- Tests: hook style and first line, escaping, the wrap width, and topic-only giving `kind:"script"`.

## Text at a time on `edit` (8 Dec 2026, eval sentence 51)

"Put the text 'Sale ends Friday' in the middle at 0:05 for 3 seconds": `edit` had big text only in the first 1.6 s (`--hook`), a corner label for the whole video, and a lower third at the start. Now `--hook "Sale ends Friday@0:05-0:08"` shows the hook's big centred text from 5 s to 8 s of the result (seconds or M:SS, at least 0.5 s). The part after the last `@` is a time only when it reads as one, so a text with an `@` stays whole. No new flag: the MCP tool list is at its size cap. `make` keeps its hook in the first 1.6 s.

Tests: `a_hook_takes_its_time_after_an_at` (`edit.rs`) and `cut_silence_removes_the_pause_and_reframe_makes_it_tall` (`tests/edit.rs`: the Hook line from 0:00:01.00 to 0:00:02.50). Real run: the centre of the frame changes at 1.5 s and not at 0.5 s.

8 Dec 2026 (eval sentence 64): "Add a countdown 3 2 1 at the start." A `--captions-file` with three cues made one caption page "3 2 1", small. Now `--hook` takes a list split by `;`, each entry with its time: `--hook "3@0-1; 2@1-2; 1@2-3"` draws each as the timed hook does. Only a list of two or more where every entry has a time is a list; any other `;` stays text of one hook. Tests: `a_hook_list_needs_a_time_on_each` (`edit.rs`) and the countdown in `cut_silence_removes_the_pause_and_reframe_makes_it_tall` (`tests/edit.rs`: three Hook lines at 0-1, 1-2, 2-3 s). Real run checked by eye.

8 Dec 2026 (eval sentence 69): "Add my website address at the end for 3 seconds." A timed hook needed the result's length, which an agent had to read first. Now `--hook "site.com@-3"` puts it on the last 3 s; the start is set once the cuts and the speed are known. At least 0.5 s. Tests: `a_hook_takes_its_time_after_an_at` (`edit.rs`) and `cut_silence_removes_the_pause_and_reframe_makes_it_tall` (`tests/edit.rs`: the hook line ends at the result's end and is 2 s long).
