# `scriptvox review`: a local page of the runs (MILESTONE-RIVALS M4, first slice, 2 Dec 2026)

Why: the famous rivals have a browser UI (NarratoAI, ViMax, ShortGPT, MoneyPrinter) or a review link (baocut).
ScriptVox is a CLI and MCP tool; a person still wants to see the videos of a project in one place. Own design.

- `scriptvox review [--out FILE] [--limit 50]` writes `scriptvox-out/review.html`: the project's runs, newest first.
  Each card: the run id, its state, command, length, start time and cost; the video to play (from its file, by a
  `file://` address); the error of a failed run; every gate with its state and detail; the next commands.
- Read only, and safe to open: no server, no script in the page, nothing from the network. Every value is escaped,
  and the page's own policy (`default-src 'none'; media-src file:`) forbids script and any address but local files.
- Not an MCP tool: it is for a person; an agent has `status` and `check`.

Real run, 2 Dec 2026: the page of a project with 9 runs (HTML templates, a failed run with its error), opened in the
pinned headless Chrome of the browser part and looked at. Unit test `every_value_is_escaped_and_the_page_runs_no_script`.

## The editor: `review --edit` (2 Dec 2026)

Each `make` run gets an "Edit this run" part:

- Scenes: each scene's words, its card text, its own look; move a scene up or down, or remove it. "Save the brief"
  writes `<run>-brief.json`: only the fields of the brief schema, with no run fields (`out`, `local_only`) and no
  `script` beside `scenes`. The page shows the next command: `scriptvox resume <run> --brief <file>`.
- Captions: each cue's start, end and text under a picture of the run's sound (FFmpeg `showwavespic`,
  `scriptvox-out/review/<run>-wave.png`). "Save the captions" writes `<run>-captions.srt` for
  `scriptvox edit <video without captions> --captions-file <file>`.
- Queue: a running run shows `wait` and `cancel`; a run that stopped before its end shows `resume`.
- The page now runs a script of our own, so its policy allows inline script, and still no network: `connect-src`
  falls back to `default-src 'none'`. The run data sits in the page as JSON that cannot close its script tag (`</` is
  escaped). Files are saved by the browser's download; the page writes nothing itself and runs no command.

Real run, 2 Dec 2026, driven in the pinned headless Chrome: the third scene's words changed and moved up, the brief
saved; the first caption changed, the SRT saved; no page error. `resume <run> --brief` with that file made the child
run with the new order (15.4 s), and `edit --captions-file` with the SRT made a recaptioned video. Test
`the_editor_keeps_brief_fields_and_cannot_be_broken_out_of`.

## Projects: `review --projects <folder>...` (2 Dec 2026)

Each project folder (one with a `.scriptvox` folder) gets its own page, made as `review` there (with `--edit` if
given), and one index page (`scriptvox-projects.html` here, or `--out`) lists them: the project, its runs, how many
are done, running, and failed or stopped, its newest run, and a link to its page. A folder that is not a project is
exit 2. The index has no script. Real run, 2 Dec 2026: 4 project folders of that night (2, 2, 9 and 8 runs, 3 failed or
stopped), the index looked at, and its link opened the project's page; a folder with no `.scriptvox` gave exit 2.

## Live: `review --live` (2 Dec 2026)

The page is written again every 3 s while a run of the project works, and reloads itself every 5 s (a `refresh`
meta tag; still no script in the read-only page). A running run shows its stage ("Now: ..."), the stage `status`
shows. A run made with `make --storyboard` shows its storyboard sheet on its card. When no run works, the last page is
written without the reload, and the command ends (at most 2 hours). Real run, 2 Dec 2026: a `make --detach` of 6 s;
the page at 4 s showed "Running. Now: ... 2 scenes" and reloaded; the last page, written the second the run ended,
shows it done and does not reload. Not run: a storyboard sheet on the page (no image row here).

Not done (the rest of M4): stills that fill in scene by scene as a storyboard is made, a timeline with trims and drag, the waveform as a timeline for the captions, a button
that runs the next command (it needs a local server: `serve` waits for the owner), and a link to share.
