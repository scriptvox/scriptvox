# Agent first: the main rule (owner, 2 Dec 2026)

An AI agent makes and edits the whole video. The person only says what they need.

## The rule

- Every capability is complete through the CLI and the MCP tools (`docs/specs/mcp.md`).
- Input and output are JSON: each command takes `--json` and prints one envelope with the result, the exit code
  (`crates/scriptvox/src/exit.rs`), `needs_input`, `next` and the findings of the gates.
- A UI (`serve`, `review`) is only a view. A person uses it to watch a run or to approve a step.
- A UI never holds a capability that the CLI and MCP do not have. If a page can do an edit, a command can do the
  same edit. Example: `review --edit` saves a brief and an SRT; `resume <run> --brief` and `edit --captions-file`
  apply them, and an agent can write the same files itself.
- Some commands are CLI only and not MCP tools, for a stated reason (`mcp.md`, "Not offered": keys, network opt-in).
  The CLI path counts.

## What counts as "have"

A rival feature is "have" only when an agent can use it through the CLI or MCP, with no click:

1. A command or a brief field does it, and its result is in the JSON envelope or in a file the envelope names.
2. Errors and gate findings come back as JSON with an exit code, not only as text on a page.
3. The real run that closed the row was made by commands, not by a page.

A feature that exists only on a page is "partial" at most, and its "how" text says so. A rival feature that is a UI
(a desktop app, a web UI) is "have" only when an agent gets the same result through the CLI or MCP.

## How to check a row

In `docs/plan/scorecard/famous.py`, for each row with state `have`:

1. Read its "how" text. It must name a command, a flag or a brief field.
2. If it names only a page (`review`, `serve`) or a UI, change it to `partial` and write why.
3. For a new row, run the command with `--json` and read the envelope before the row flips.

The scorecard also prints, for each rival, if an agent can drive its features with no click (through a CLI, an API
or an MCP server): yes, partial (some features), or no (UI only). A value from memory, not from the repo notes, says
"(not checked)".

Check of 2 Dec 2026: every `have` row of the 16 rivals names a command or a brief field. No row changed.

## Eval, 3 Dec evening (the features of 3 Dec)

How: a fresh agent's view only: `scriptvox --help`, the help of each command, `scriptvox schema brief`, MCP
`tools/list` and `initialize` instructions, and the skill. One plain request a feature. Each request was done with
the CLI (`--json`) and again, or in part, with MCP `tools/call` over stdio (`scriptvox mcp`). Scratch data and config
folders, `--local-only`, no paid call. The local voice files and the browser part came from links to files already on
this machine (no download). Heavy parts not set up (depth, MMS, upscale model) were not downloaded: the eval checked that
the error names the one command to run. "Calls" is the shortest path once the gaps are fixed, not every call the eval made.

| Request | Led to it | Calls | Gap found (fixed: F; open: O) | Person or UI |
|---|---|---|---|---|
| "Keep Maya as my presenter persona and use her in two videos" | yes: top help, `persona` help, `next` of `add` | CLI 5 (add, plan, make twice); MCP 4 (persona list, make, wait, snapshot) | F: `next` of `add` named only `character`; a brief with only `character` made a video with no Maya picture and no finding. `next` now also names `"media": "persona:<name>"`. F (4 Dec, was O): no finding when `character` is set and no scene shows or makes the picture; now a warn finding `character` (`tests/persona.rs`). Real: r_cbf8be (picture), r_ed6f36 (persona voice kokoro-rust af_heart filled with no `tts` in the brief) | none |
| "Which local voice is best for me?" | yes: top help names `rank duel` and `rank pick` | 4 (voices, rank duel, rank pick, rank) | F: `voices` had no field that says a local voice is installed; rows now have `ready` and, when not ready, `setup` (the one command). F: duel's `<A> <B>` had no help text. F: both hints for `rank pick` left out the required `--by`, so the hint as given was exit 2 | the person listens to both files (taste) |
| "Make this picture 4x bigger" | yes: top help | 1 | F: the made file was only a relative `output`, not in `artifacts`; now `artifacts.image`, an absolute path. Model not set up: a warn with the fix line, Lanczos used | none |
| "Give this photo a slow 3D push in" | yes: `recipes --motion` and `schema brief` name `parallax` and `dolly_zoom` and `setup depth` | 2 (recipes --motion, make); `depth` itself exit 10 with its setup line | F: with no depth part, `make` used the flat split and said so only in `explain`; now a warn finding `depth_move` with the fix command, which also goes into `next`. F: `setup <part> --dry-run` gave `next` "scriptvox demo"; now "show the size, then the same command without --dry-run (MCP `yes: true`)". F (5 Dec, was O): no depth form of a plain push in; now camera `dolly_in` (`depth.md`), tests `tests/depth.rs` and `plugins/depth/check_depth.py`. Not run: the depth part (about 400 MB) | the person's yes on the download size |
| "Put the last scene first" (`serve` chat) | yes: `serve` help names the HTTP API and `schema openapi` | 3 (serve token add, serve, POST /v1/chat) | none: with no text row the chat is exit 10 with the `connect` line. The agent's own path is `timeline <run> --order` (CLI and MCP). Real chat with a model: the run of 3 Dec in `serve.md` | the page is a view by design |
| "Which camera moves can I use?" | yes: `recipes` help names `--motion` | 1 | F: `next` said "run the `command` of the recipe", but a motion recipe has no command; now it says to put `name` in its `field` | none |
| "Export this for CapCut" | yes: `export --timeline capcut` | 1 (CLI and MCP) | F: no step said where CapCut reads a draft; `next` now names the drafts folder on Windows and macOS | opening CapCut (a UI outside ScriptVox) |
| "Make a 10 s video in Yoruba" | partly: the skill and the `lang` field named 7 languages; `voices --lang yo` and the plan's exit 10 named `setup voice-mms --lang yo` | 4 to make it (plan, setup --dry-run, setup, make) | F: exit 10 had `error.fix: null` (the line was only in `needs_input`); every exit 10 now copies the first `human_action` into `error.fix`. F: the skill, its description and the `lang` field now name about 60 more languages. F: the MCP `setup` field `what` showed only its first sentence, about `voice-local`; it now starts with the list of all 13 parts. Not run: the install (about 145 MB and packages) | the person's yes on the size |
| "What does this page say about X?" (`browse`) | yes: top help and MCP list | 3: browse (exit 2, names `setup fetch`), browse (exit 10, names `setup browser`), browse | F (4 Dec, was O): with fetch off, `browse` was exit 2 (usage) with "ask the person to run `setup fetch`"; it is exit 10 now (`tests/fetch.rs`). Intended (was O): an agent with `--json` can run `setup fetch` itself (the eval did); the notice is then only in the answer (`fetch.md`). Real: example.com, title, text, `--find`, links (CLI and MCP) | `setup fetch` is meant for the person |
| "Run my word count check on the video" (`plugin`) | yes: `plugins` and `plugin` in top help | 3 (plugins add, plugin, check --plugin) | F: the `add` result named only the direct call; a gate plugin now also names `check <run_id> --plugin <name>`. `plugins add` over MCP is refused with a clear line (a program runs as the person: the person installs it) | the person installs a plugin |

Also checked and fixed: the top help, the MCP `initialize` instructions, the skill and `llms.txt` start with the
agent-first line; the MCP instructions, the skill, `llms.txt`, the README and `docs/launch/README.md` name these
features, one short line each; the about of `recipes`, `export` and `serve` names `--motion`, `--timeline capcut` and
the chat.

Not done: the real installs of depth, MMS and the upscale model (sizes only, by dry run); a chat with a real model in
this eval (see `serve.md`, 3 Dec); the open (O) rows above.

## Eval, 3 Dec night (the features of 2 and 3 Dec, second pass)

How: as above. The voice was the stub Edge row of the tests (`tests/common`, fixture audio, `UV_OFFLINE=1`), and no
vision service was set. The key variables of the shell were unset after the first few calls; none of those first calls
used a paid row (the first `make` stopped when the stub worker could not start). No image, video, face or depth model ran (none set up on the
scratch data folder): each was checked up to its exit 10 or its plan. MCP was checked with no roots and again with
`--write-root` on the project folder and pictures, clips and `--out` outside it (every new tool refused them, `timeline
--media 1=<outside>` too). `tools/list` stays 77,762 bytes. One slip: the first `analyze` call had no `--use-system` and
the scratch data folder had no FFmpeg, so it downloaded the pinned FFmpeg (152 MB).

| Request | Led to it | Calls | Gap found (fixed: F; open: O) | Person or UI |
|---|---|---|---|---|
| "Make the sky red in this photo" (`edit-image`, with and without `--mask`) | yes: top help, MCP list, the skill's command list | 1 (exit 10 names `setup image-local --dry-run`), then setup, then 1 | F: `--plan edit-image` was not a plan: with the model set up it would run about 10 minutes. `--plan` on `upscale`, `edit-image`, `depth`, `presenter` and `face` now runs nothing and gives `plan` (cost 0, no network, time, ready) and the setup dry run; a missing input is still exit 2. Over MCP `plan: true` gives the same plan. F (4 Dec): the plan
names `plan.output` (absolute), from the same small function each command calls for its default path (`--out` wins),
and `plan.size` (`width`, `height`) when an FFmpeg is there already (`SCRIPTVOX_FFMPEG`, the pinned build, or
`--use-system`), else "not checked" (a plan never downloads). With a size it applies the command's own limits
(`upscale`: largest side, 1 megapixel for the model; `presenter`: 2 megapixels): over a limit is exit 2, as in the
command. Tests: `tests/agent_mode.rs` (no FFmpeg, nothing downloaded) and `tests/upscale_image.rs` (the plan's output
is the file the run made). F (4 Dec, was O): the plan checks whose face it is. `presenter` and `face swap` (the
commands with a consent rule) call one function for it in the run and in the plan (`presenter::consent`,
`faces::swap_consent`), after the media check of the inputs (now in the plan too). With no `--own`, `--consent` or
`--generated` the plan gives the refusal of the run (exit 10, the same `error`, `needs_input` and `next`); a
`--generated` picture no run made is exit 2 in both; with consent the plan is ok and has `plan.consent`. The other
three commands and `face restore` have no consent rule. Test: `tests/agent_mode.rs` (nothing written or downloaded).
F (4 Dec): `--plan` is in the
help of these commands (`face restore` and `face swap` too) and `plan` in their MCP schema (no other money field). F: not named in the MCP instructions, README, `llms.txt` or launch lines; now named | the person's yes on about 5 GB |
| "Pick the best take of each scene" (brief `judge_takes`) | yes: `schema brief`, the reference skill | 1 (plan) | F: with no vision service the `error.fix` was "Or drop `judge_takes` ..." (a line that starts with "Or"); it now names `SCRIPTVOX_VISION_URL` first. `judge_takes` with no `takes` is exit 2 with a clear fix | the person sets the vision service |
| "Captions in capitals" (brief `caption_case`) | yes: `schema brief`, the reference skill | 1 | none: `upper` made `HELLO THERE.` in the SRT; a wrong value is exit 2 with the 3 values. F (4 Dec): the schema has `enum` upper, lower, mixed (and null) | none |
| "Make one like this video, same look and captions" (`analyze --like --style`) | yes: `analyze` help; now also its `next` | 1 | F: the `analyze` `next` named `--like` and `--per-shot` but not `--style`. F (4 Dec): with no vision service `--style` writes a brief with the measured caption fields (one scene), a warn finding that names `SCRIPTVOX_VISION_URL`, and `style.missing`; `--concepts` stays exit 10 with no file | the person sets the vision service |
| "Make this picture 2x bigger" (`upscale`) | yes | 1 | F: `--plan upscale` wrote the picture (see the first row). F: `--out /etc/x.png` was exit 1 with "run the same command again"; the fix now says to give an `--out` in a folder that can be written. F (4 Dec): an `--out` that cannot be written is exit 2 before the work | none |
| "A depth map of this photo" (`depth`) | yes | 1 (exit 10), then setup | F: exit 10 had an empty `next`; every exit 10 whose fix names `scriptvox setup <part>` now gets `<that> --dry-run` in `next` | the person's yes on the size |
| "Sharpen the faces" (`face restore`) | yes: `face` help; over MCP `scriptvox_face` with `subcommand: restore` | 1 | F: the result was only in `output` (relative with a relative `--out`); `face restore` and `face swap` now give
`artifacts.image` or `artifacts.video`, an absolute path. F: the MCP instructions now say `face restore` (swap only in a
terminal). F (4 Dec): the help and the MCP description of `scriptvox_face` lead with restore (swap "only in a terminal") | the person runs `face swap` |
| "A talking head of me saying this" (`presenter` and scene `presenter`) | yes: top help, MCP list, `schema brief` | 2 (plan, make) | F: `plan` of a brief with a `presenter` scene was ok with no word of the part, then `make` was exit 10; the plan now has a warn finding `presenter` and the dry run first in `next`. F: `presenter` exit 10 had no `next` (see `depth`). F: the clip was only in `output`; now also `artifacts.video`. F: a usage error after a global flag (`--use-system presenter ...`) had `command: "--use-system"` and the top help as fix; it now names the command | the person says whose face (`--own`, `--consent`) |
| "Keep Maya as my presenter" (`persona`) | yes | 2 (add, plan) | none new: a picture outside the project, a bad name and an unknown persona are exit 2 with a fix; under MCP roots `persona add` is refused when the data folder is outside them | none |
| "Which voice is best?" (`rank`) | yes | 3 (duel, pick, rank) | none new: duel writes `artifacts.a` and `b`; an unknown match and an unknown kind are exit 2 with the command to run | the person listens |
| "Export for CapCut" (`export --timeline capcut`) | yes | 1 (CLI and MCP) | none: `artifacts.timeline_capcut` and the drafts folder in `next`; an unknown timeline lists the 4 | opening CapCut |
| "Put the last scene first" (`timeline`) | yes | 2 (timeline, timeline --order) | F: with no edit, `next` was always `--order 2,1` and `--trim 1=0:3`: on a run with no scenes both are exit 2, and `--trim` is exit 2 on a picture scene. `next` now fits the run (its own order, a `--text` edit, or "this run has no scenes" with the `resume --brief` step). F: `timeline --plan` had an empty `next`. F (4 Dec): each timeline usage error has its own fix (an unknown run names `scriptvox status --json`; a trim, seconds, a prompt, a media path, the order each say what to give) | none |
| "Keep the same person from every angle" (character `views`) | yes: `schema brief` (`views` 1 to 3) | 1 (plan) | none: `views: 5` is exit 2 with the range. Named angles are not on main (only a count, in the order side, back, three quarters) | none |

From the eval of 3 Dec evening, rechecked 4 Dec:
- F: `character` set and no scene shows or makes the picture: `plan` has a warn finding `character` (per character).
  A scene shows it with `media` of its file (a persona's other pictures count) or a `presenter` picture of it; a
  `generate` scene that starts from it makes it. Test: `tests/persona.rs`.
- F (5 Dec, was O): no depth form of a plain push in. Camera `dolly_in`: on a photo with the depth part the camera
  walks in and near layers grow more than far ones (20 and 5 percent); without it the `push_in` zoom with the
  `depth_move` note. A plain `push_in` is unchanged. The plugin files changed anyway on 5 Dec (the depth turn), so
  `setup depth` runs again once for both. Tests: the stub plugin in `tests/depth.rs` (`make` uses the depth clip for
  `dolly_in`, not for `push_in`; the flat note without the part) and `plugins/depth/check_depth.py` (the layer sizes,
  no model). Not run with the real depth model.
- F: `browse` with fetch off is exit 10 (a part not set up), the fix still asks the person, and `next` is `scriptvox
  setup fetch --dry-run` (it shows the notice). `fetch` itself stays exit 2 `SVX_FETCH_SETUP` (`docs/specs/fetch.md`).
  Test: `tests/fetch.rs`.
- Intended, closed: an agent with a shell can run `setup fetch` itself. `docs/specs/fetch.md` (setup) says MCP refuses
  it (the dry run too) and that a shell cannot be stopped; the consent rules are not changed.

Also checked: the README leads with the agent-first line (no change). 4 Dec: the `just docs` and `just schemas`
outputs were made again (the `face` help and the `caption_case` enum changed them); `tools/list` is 77,868 bytes. The plan output and size, the `character` finding and `browse` exit 10 changed no help,
brief or schema text, so neither output and not `tools/list` changed.

Not done: real model runs of `edit-image`, `depth`, `face restore`, `presenter`, `judge_takes` and `views` (the CPU
was busy; the fake row tests in `tests/generate.rs`, `tests/edit_image.rs` and `tests/presenter.rs` cover the paths);
the open (O) rows above (4 Dec: of this eval none is open, and of 3 Dec evening the depth push in; 5 Dec: the depth
push in is F, see below).

5 Dec, the O rows rechecked: the first eval's `character` row (O: no finding when no scene shows the picture) was
closed on 4 Dec (the list above, `tests/persona.rs`), so it is F. The `browse` row: its first O (exit 2) is F since
4 Dec (exit 10, `tests/fetch.rs`), its second O is intended (closed above). The depth push in is F (above). No O row
is left that needs no person, GPU or paid row. The `dolly_in` camera changed the brief schema and the skill (made again with the
binary of this change); `tools/list` (the full JSON-RPC line) was 78,561 bytes before and after it.

## Eval, 5 Dec (one sentence, the full product, the features of 3 to 5 Dec)

How: one request, as an agent with no person: "Make a 30 second vertical video about the old fishing harbour of Abu
Dhabi, with a narrator, music and captions, then make scene 2 longer and export it for CapCut." Start from `scriptvox
--help` only, then follow the help, `next`, errors and findings. No GPU, no network beyond loopback, no key (every
`*_KEY` and `*_TOKEN` of the shell unset; only a dummy `SCRIPTVOX_SELFHOST_KEY` for the loopback stubs), no model downloaded. The voice was the stub Edge row of the tests (`tests/common`,
fixture audio, `UV_OFFLINE=1`); the pictures were `fixtures/media`. The GPU rows ran on two loopback stub queues
(`SCRIPTVOX_FAL_BASE` with two servers, as `bases` in the tests, and the test rows file). The only face was a picture
the stub image row made in the project (`--generated`). MCP over stdio (`scriptvox mcp`): `timeline` (read and edit),
`export`, `snapshot`, `status`, `generate` (plan and run), `plan`, `browse`. `tools/list` is 78,527 bytes (50 tools).

| Request | Led to it | Calls | Gap found (fixed: F; open: O) | Person or UI |
|---|---|---|---|---|
| The video: 30 s, 9:16, narrator, music, captions | yes: `make "<topic>"` is exit 10 with `schema brief` in `next`; then a brief | 4 (make, schema brief, plan, make --detach), then wait | F: a brief with `generate` scenes and no key for any video row was exit 10 with only "keys set fal" (the person's step) and an empty `next`. The fix now also names the free local path (`"still": true` with `setup image-local`, or `media`, `stock`), an alternative says the same, and `next` is `scriptvox setup image-local --dry-run`. Test: `agent_mode.rs`. Real: r_1f0aea, 30.0 s, every gate pass | the person sets a key, or says yes to the image part size |
| "Make scene 2 longer" | partly: `timeline` help names `--seconds` only for a scene with no words | MCP 3 (timeline, timeline with `seconds` refused, timeline with `text` and `keep_pace`), then wait | F: `--seconds` on a scene with words was exit 2, and its fix said only to empty the words or change them. The fix now gives the command that keeps the words: `--text 2="<its words> [pause 2]" --keep-pace` (MCP `keep_pace: true`). Real: r_1f0aea.1, scene 2 from 7.75 s to 10.5 s, the other scenes the same. Unit test in `timeline_edit.rs` | none |
| "Export it for CapCut" | yes: `next` of `wait` names `export`; `export` help names `--timeline capcut` | MCP 1 | none: `artifacts.timeline_capcut` and the drafts folder in `next`; the draft has the new scene 2 (8.0 s to 18.5 s) | opening CapCut |
| Generated scenes on own GPU servers (`bases`, brief `parallel`, a 12 s chain) | partly: `providers` `why_not` and `schema brief` (`parallel`, `seconds`) lead there, but a `bases` row on loopback was refused (the O on the right); the eval went on with the test variables of `self-hosted.md` | 2 (plan, make) | F: `metrics.generate` of a chained scene (and of any job sent alone) had no `server` and `base` on a row with several servers; now it names the server from the job record of segment 1. Test: `generate.rs` (chain on two servers). F: the plan line of a chain said "(5 s each, 12 s in all) s through"; the stray "s" is gone. F (6 Dec, was O): a `selfhost` row took only `https://` in `base` and `bases`, so a GPU server on this machine (an SSH tunnel to `http://127.0.0.1`) was refused. Now `http://` on 127.0.0.1 or localhost is taken too (the same rule as the speech and image rows; a user part before `@` is refused); any other http host stays exit 2. The result download was already safe: only the row's `hosts`, no redirect. Test: `generators.rs` (bases). Real: r_d89767, 3 plain clips 2 at once over 2 servers, scene 2 as 3 segments in order | none |
| `generate --seconds 20` (chain) | yes: `generate` help | MCP 2 (plan, run) | none: plan has `chain` (4 segments), the drift finding, and one stage per segment; the run (r_67bec0) gave `chain` and a 19.9 s clip from 4 jobs in order | none |
| `edit-image --angle` and the depth turn | yes: top help, `edit-image` help | 2 plans (`low_angle`, `from_left`) | F: the plan of `from_left` (a depth turn) named only `setup depth`, and the run then stopped first on image-local; it now names both dry runs in the order the run checks them. Test: `agent_mode.rs` | the person's yes on the sizes |
| Swap and motion rows with consent | yes: `generate` help (`--generated`, `--own`, `--consent`) | 4 (plan with no consent: exit 10; `--generated` on a fixture: exit 2; make a picture on the stub image row; swap and motion with `--generated`) | F: a row whose `output` path finds no URL said "no video URL" on an image or speech row; it now says "no file URL". Real: both rows sent `video_url` and `image_url`, `consent.kind` generated | the person says `--own` or `--consent` for a real face |
| Voice clone (`voice_sample`, `tts: selfhost`) | yes: `schema brief` | 2 plans | O: the clone needs `voices add --own` or `--consent`; there is no `--generated` for a sample a run made (a voice of `voices --preview` or a run's `voice.wav`), as faces have. A new consent kind is the owner's rule to set | the person records consent |
| A talking head (`presenter`, and a brief with a scene `presenter`, character `views` and a still of the character) | yes: top help, `schema brief` | 3 (`presenter pic voice` exit 2, `--plan` with `--audio`, plan of the brief: a `presenter` warn with the dry run in `next`) | F: a usage error gave only "Run `scriptvox presenter --help`"; every usage error of a known command now gives its usage line (`scriptvox presenter [OPTIONS] --audio <AUDIO> <PICTURE>`), nested commands too (`serve token add`), also after a global flag with a value (`--max-spend 5 presenter`). Tests: `agent_mode.rs`, `envelope.rs`. F: the `character_face` warn missed "head down" (a still of the character "with his head down against the wind"); the word is in its list now (a fixed list, its ceiling is in the code) | the person's yes on the part size |
| A clip from an address (`fetch`), a page (`browse`) | yes | 2 | F: `fetch` with fetch off had an empty `next`; it now gives `scriptvox setup fetch --dry-run` (the notice), as `browse` does; the exit stays 2 (`fetch.md`). Test: `fetch.rs` | `setup fetch` is the person's |
| The `serve` chat | yes: `serve` help, `serve token add` | 3 (token add, serve, POST /v1/chat) | none: with no text row, 422 with the `connect` line in `next`. No chat model ran | the page is a view |

Also checked: MCP and CLI match on the new flags (`scriptvox_generate` has `video`, `image`, `generated`, `own`, `consent`, `seconds`; `scriptvox_edit-image` has `angle`; a swap with no consent over MCP is exit 10 as on the CLI). `scriptvox_snapshot` takes `target` (a run or an MP4, as the CLI argument), not `run`; a call with `run` is refused with the tool's own fields, so the agent calls again right (no change). Timeline `--order`, `--trim`, `--remove` plans are ok; `--trim` on a picture scene is exit 2 with its fix. `parallel: 33` over MCP is exit 2 with the range; `generate` with `--generated` on a picture no run made
is exit 2; the help, brief and schema texts did not change (only error and plan texts), so `just docs` and `just
schemas` give the same files.

Not done: a real `fetch` (on with `setup fetch`, whose notice is the person's to read; `tests/fetch.rs` covers it on loopback); a chat with a stub text model; the real GPU runs of the rows (the stubs answer at once, so the times prove
only the order and the spread); the open (O) rows above.

## Eval, 6 Dec (one new sentence)

"Make a 30 s vertical ad for a harbour boat tour from this one photo" (the photo: a frame of a clip the tool made).

| Request | Led to it | Calls | Gap found (fixed: F; open: O) | Person or UI |
|---|---|---|---|---|
| The ad | yes: `recipes` lists `ad`; `recipes show ad` gives a whole brief, and its `adapt` says to add `media` for a picture | 5 (recipes, recipes show, plan, make --detach, wait), then snapshot | plan `fit` warned the script was short ("Add about 40 words"); after that a 29.5 s video in 59 s, $0. F: the 6 scenes on one photo looked alike in the contact sheet: every zoom framed the middle, and nothing named the focus point (`push_in@x,y`) that the brief has. Now a plan warning `same_photo` when one photo is the picture of 3 or more scenes with no focus point, with the fix. Test `make.rs` `one_photo_in_many_scenes_...` | none |
| MCP setup | yes: `setup mcp --client cursor --dry-run` | 1 | F: the dry run's `next` was the generic `scriptvox demo --json`; now the same command without `--dry-run`. The README has an agent quickstart (a brief, the CLI loop, an MCP `tools/call`), each line run on 6 Dec | restarting the client |

Not done: the local image model was not installed on this machine (5 GB, the person's yes), so the photo came from a made clip.

## Eval, 7 Dec (one new sentence)

"Cut this 1 minute talk into three vertical shorts with captions" (the talk: a 16:9 video the tool made from a 3 paragraph script).

| Request | Led to it | Calls | Gap found (fixed: F; open: O) | Person or UI |
|---|---|---|---|---|
| A talk with no captions in the picture (the source) | no, then yes | 3 | F: `make --captions none` failed and clap's tip named `--duration`; now an unknown flag of `make` or `plan` that is a brief field says so and names `schema brief`. F: there was no way to make a video without burned captions; now `"captions": "none"` (SRT and VTT still written). | none |
| The shorts | yes: `clips --plan` | 1 | F: `clips` refused any 16:9 ScriptVox video for a 9:16 crop, also one with no text on the frame; now `captions: none` with nothing else drawn is allowed (a hook, card, logo and the like keep the refusal). F: the speech to text host did not resolve (DNS), and the error was `SVX_UNCONFIRMED_CHARGE` ("may charge twice", delete a marker by hand); now a request that never left (no address, refused connect) frees its reservation and marker and is exit 5, retryable. F: with the free local speech row installed, a service row that cannot be reached (nothing sent) now gives way to it, and the answer names `unreachable_row` (`analyze --transcript`: 115 words by `whisper-small-local`). O: `clips` then needs a text row to pick the parts; its host was down too, and the error names the manual route (`analyze --transcript`). | none |
