# `scriptvox timeline <run>`: the timeline for an agent (agent-first, 2 Dec 2026)

The owner's main rule: an AI agent makes and edits the whole video through the CLI and MCP; a page is only a view.
So the timeline edits of `serve` (move, trim, words, takes) are a command first, and the page calls that command.

- `scriptvox timeline <run> --json`, with no edit: the run's scenes, each with its number, words, start, end and length
  (from the run's `scenes.json` and its length), what shows (`media`, `generate`, `stock`, `html`, `background`), the
  clip part (`media_from`, `media_to`), `seconds`, the generate prompt and the takes made.
- Edits, by the scene numbers of the run (the reorder comes last, so numbers never shift):
  `--order 3,1,2` (a scene left out is removed), `--trim 2=1.5:6` (`2=1.5:` to the clip's end), `--seconds 4=3.5`
  (a scene with no words), `--text 1="New words"` (empty: no words, 3 s), `--media 2=clips/b.mp4` (a file inside the
  project), `--prompt 2="a red kite at dusk"` (a new generated shot, priced), `--remove 3`, `--take 2=2`.
- The edited brief is written to `scriptvox-edit.json` in the project, and `resume <run> --brief scriptvox-edit.json
  [--take ...]` runs: a new child run, in the background (`--wait` to wait), with the plan, the approval of a paid
  change (exit 4 with `plan_id`) and `--plan` as `resume` has them. The result is `resume`'s, with command `timeline`.
- Length: a `--text` edit that changes the number of words is fitted to the run's `duration` again, as `resume
  --duration <that duration>` (2 Dec 2026 eval: the edit kept the parent's pace and a 20 s video came out 22 s). The
  duration is the run's own, or the one its kept pace was fitted to. `--keep-pace` keeps the parent's pace instead:
  the unchanged scenes keep their voice, and the length follows the words (`resume-scene-voice.md`).
  Words far too many or too few for the duration stop on the same length check as `make`; then use fewer words, or
  `--keep-pace`.
- Refused (exit 2, nothing written): a scene number out of range, a trim of a scene that is not a clip, an end before
  the start, `--seconds` on a scene with words, a scene twice in `--order`, a media file outside the project, a
  `--prompt` on a scene with no `generate`, no scene left.
- MCP tool `scriptvox_timeline` with the same fields. The `serve` page sends `POST /v1/runs/<id>/timeline` with the
  same edits as JSON, and the server runs this command (`serve.md`).

- `next` (2 Dec 2026 eval: it was empty after `timeline --wait`): the usual steps of a finished run, as `make` and
  `resume` give them. For `make`, `plan`, `resume`, `timeline`, `wait` and `check`, each warn finding whose `fix` has a
  command in backticks (`scriptvox ...`) puts that command into `next` once, before the usual steps and after a
  `scriptvox wait` line.

- Background or foreground: `make` runs in the foreground unless `--detach`; `resume` and `timeline` in the background
  unless `--wait`. Every start in the background answers the same way: `status: "running"` and `next` starting with
  `scriptvox wait <run>` (test `every_background_start_says_running_and_wait_first`).

How an agent uses it: `scriptvox_timeline {"run": "r_ab12cd"}` to read, then `scriptvox_timeline {"run": "r_ab12cd",
"order": [2, 3, 1], "trim": ["2=0:2.5"], "wait": true}`, then `check` or `snapshot` the new run.

## Tests and real run

Unit `edits_use_the_run_numbers_then_the_order`. `tests/generate.rs` `serve_holds_a_paid_change_until_its_own_plan_is_
approved` drives a paid `--prompt` edit through the page route. Real run, 2 Dec: a 3-scene run (two pictures and a clip
1 to 4 s); `timeline r_2eb276 --order 2,3,1 --trim 2=0:2.5 --text 3="Now a close look at her face." --wait` made
`r_2eb276.2`: the clip first at 2.5 s, the new words, the pictures after it.
