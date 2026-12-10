# Takes: brief `takes`, a contact sheet, `resume --take` (G065, MILESTONE-RIVALS M3)

Why: OpenMontage approves a contact sheet of takes with their cost, and ViMax makes two keyframes per shot and picks
one. A generated scene is a gamble: the first take is often not the best. Own design, ideas only.

- Brief `takes` (2 to 4): each generated scene from words alone (a still or a clip, no first frame, no character, no
  start picture) is made that many times. The plan has one `takes` line per scene: how many more takes, how many are
  in the store already, and their cost (each take costs as much as its scene; on a free row, 0).
- Take `n` sends seed (brief `seed`, or 1) + n - 1 when the row takes a seed. The take number is always part of the
  store key, so each take is kept apart even on a row that takes no seed (its picture is new each time).
- The run uses take 1, or the scene's `generate.take`. The other takes are made after the scene clips (one at a time)
  and kept in the content store. The run folder gets `takes.json` (scene, take, file, used) and `takes.png`: one row
  per scene, its takes left to right, a frame from the middle of each clip, in one box each of the run's shape (240 by 426 for 9:16).
- The result has `takes`, the artifact `takes_sheet`, and the next command `scriptvox resume <run> --take <scene>=<take>`.
- `resume <run> --take 3=2` (repeat for more scenes) sets scene 3 to take 2. A take the run made comes back from the
  store: no call, no charge. A take out of 1 to `takes`, or a scene without `generate`, is exit 2 at once.
- Exit 2 for `takes` above 4, or a scene `take` above the brief's `takes`.

## A judge picks: brief `judge_takes` (3 Dec 2026)

ViMax makes two keyframes per shot and a judge picks one. Own design, ideas only.

- Brief `"judge_takes": true` with `takes`. Agent call: the brief, then `scriptvox make --brief b.json --json` (MCP
  `scriptvox_make` takes the same brief). No new flag and no new tool.
- Each judged scene makes all its takes first (a take in the store is not made again). The vision service
  (`SCRIPTVOX_VISION_URL` or the file `vision-url`, model `SCRIPTVOX_VISION_MODEL` or `vision-model`) gets one request
  per take: a frame from the middle (a still is itself, 512 px), the shot prompt and the scene words. It answers strict
  JSON `{"score": 0 to 10, "reason": "one sentence"}` (`response_format` json_schema, temperature 0); a reply that
  cannot be read is asked once more. The highest score leads; a tie keeps the lower take.
- Pairs (licence backlog row 15, 10 Dec 2026): each other take whose score is within 2 of the leader's is shown next to
  it, both pictures in one request, twice with the order swapped: "which take shows it better", strict JSON
  `{"better": "first" or "second", "reason": ...}`. It takes the lead only when it wins both orders; a split keeps the
  leader. `takes.json` gives each challenger's `pairs`: `against` and `result` (`won both orders`, `lost both orders`,
  `split: the leader stays`, or `not compared: the vision service failed`, which keeps the scores' pick). Cost: up to
  2 more vision requests per close take; a take far below the leader asks nothing more.
- Why, measured 10 Dec 2026 on Qwen3.8-27B with three takes from the tool-made face (sharp; the same blurred and
  faded; a crop through the eyes) under three wordings of the shot prompt: the scores were 10/9/9, 10/10/10 and
  10/10/10, so the scores alone picked take 1 whatever it was; the pairs gave sharp over blurred over crop, the same in
  both orders under all three wordings. The pairs were run by a script with the same request as `first_is_better`,
  not by `make`; `make` with pairs ran against the fake service only (`a_vision_judge_picks...`: a 7/7 tie, take 2
  wins both orders and is used).
- The scene then uses that take: the scene loop takes it from the store, so the clip check, `ambience`, `upscale` and
  `smooth` run on the pick. `takes.json` and the result `takes` give `score` and `reason` on every take; `used` marks
  the pick. The pick goes into the run's `request.json` as the scene's `generate.take`.
- A plain `resume` keeps the pick and asks nothing again. `resume <run> --take 2=1` wins: a scene with its own `take` is
  never judged.
- The plan has one `judge` stage per judged scene, cost 0, `network` false when the service is on this machine.
- Stops before any call: `judge_takes` with no `takes` is exit 2; no vision service is exit 10. Under `--local-only`
  only a service on this machine (loopback) is used; one on the network is exit 10. Other vision steps still stop
  under `--local-only`.
- The vision service fails after the takes are made: the scene keeps its take, a `takes` warning says so and points to
  `resume --take`. Takes that were paid for stay in the store.

Not done: takes for scenes that start from a picture or a character; takes at once on network rows (G201 groups). The
judge sees one frame of a clip, not its motion. The real run below had a stand-in image row, not a real generator, and
no judged run went through `--local-only` (only its stop and its pass in the plan are tested). A child run's
`takes.json` has no scores: its scenes carry the pick as their own `take`. For the same reason a later prompt change of
a judged scene is not judged again until its `take` is dropped (`resume --patch`).

## Real run, 2 Dec 2026

A k8s Job on a GPU cluster (one H100 through HAMi; 47 GB was too small for FLUX and FastWan loaded together) ran
the gen server of `services/gen` inside the Job on 127.0.0.1 (`SCRIPTVOX_FAL_BASE`), with the free rows
`flux2-klein-4b-self` and `fastwan22-self`, the release binary and our own FFmpeg (the image's 7.0.2 failed the
render). Brief: 3 scenes (2 stills, 1 clip of 5 s), `tts: none`, `takes: 2`.

- Plan: 3 `takes` lines, cost 0. `make`: 94 s, 6 generations, the video, `takes.json` and `takes.png` (3 rows of 2
  takes; every take a different picture). The sheet is item 27 in the review folder.
- `resume <run> --take 1=2 --take 3=2`: 8 s, no new generation (the server's job count stayed the same), result
  `takes` used (1, 2), (2, 1), (3, 2).
- Fixed after the run: the sheet box was square, so 9:16 takes had wide black bars; the box now has the run's shape.

## Real run of the judge, 3 Dec 2026

Vision: Qwen3-VL-4B-Instruct on this machine's CPU through llama.cpp `llama-server` b12939
(`llama-b12939-bin-ubuntu-x64.tar.gz`, sha256 `eebe8be35ecdb31d4c34ee1c80bcc3e8b197c5373874a37818e170d60679cdd6`,
MIT), `-ngl 0 -t 4 -tb 4 -c 8192 --jinja`, `nice -n 19`, on 127.0.0.1. Weights `Qwen/Qwen3-VL-4B-Instruct-GGUF` rev
`1cd86afb9a95c410a6038ab3b40d8b578c892266`, Apache-2.0: `Qwen3VL-4B-Instruct-Q4_K_M.gguf` sha256
`66358cb18bb6b3b1b6675aa412c7a88ef01d228f481184d13668e5201c730a0a`, `mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf` sha256
`30ba2c7dd3127a4561b6cba9d13d0f711c91bdb38742e2f56d73c8cb596bd06d`. Weights deleted after the run.

The image side was a stand-in: a small loopback server in the shape of the self-hosted queue, behind the row
`flux2-klein-4b-self`, gave each prompt its next picture from a fixed list. The pictures were 4 photos from Wikimedia
Commons with no face (a camel, CC0; two of a red bicycle, CC0; a stormy sea painting with a ship, public domain). So
the takes were not made by a model; the judge was real. `make --local-only` stops on that row (a generated scene needs
the network), so the run was without `--local-only`; the vision service was on loopback (plan `judge` stages
`network: false`). Scratch data and config folders, `tts: none`, `--aspect 16:9`, `takes: 3`.

| Scene, prompt | Take 1 | Take 2 | Take 3 | Pick |
| --- | --- | --- | --- | --- |
| 1, stormy sea painting with a ship | sea painting 10 | camel 0 | bicycle lamp 0 | 1 |
| 2, close photo of a camel | bicycle 0 | bicycle lamp 0 | camel 9 | 3 |
| 3, a whole red bicycle on cobblestones | bicycle lamp, close 8 | whole bicycle 10 | sea painting 0 | 2 |

Reasons, for example: scene 2 take 1 "shows a red bicycle with a hose reel, not a camel in the desert"; scene 3 take 1
"correctly features a red bicycle on cobblestone ... though the framing is tight and the shot is not a full view of the
bicycle as requested". Every pick is the right one, including the close call in scene 3.

- `make`: exit 0 in 84 s, 9 takes made once each (9 submits), 9 vision requests of about 4.5 to 5 s each, no warning.
  Frames of the video at each scene: the sea painting, the camel, the whole bicycle. `request.json` has takes 1, 3, 2.
- `resume r_da916e`: 13 s, picks kept (1, 3, 2), 0 vision requests, 0 submits.
- `resume r_da916e --take 2=1`: 14 s, used (1, 1), (2, 1), (3, 2), 0 vision requests, 0 submits.

## Tests

`tests/generate.rs` `takes_are_made_with_a_sheet_and_resume_picks_one_free`: a still and a clip with `takes: 2` on
the fake free self-hosted rows. The plan has 2 `takes` lines; the run makes 4 takes, 2 used, and the sheet; `resume
--take 2=2` makes nothing new and uses take 2 of scene 2; `--take 2=3` is exit 2.
`paid_takes_are_all_in_the_plan_and_the_cap_holds_them`: on a paid fake row the plan prices every take, and a cap
below the total stops before any submit.
`a_vision_judge_picks_the_best_take_and_resume_take_overrides_it`: no vision service is exit 10 and a network one
under `--local-only` is exit 10, with no submit; the plan has 2 `judge` stages with `network: false`; the fake vision
service scores scene 1 2 and 9 (a thinking part before the JSON) and scene 2 7 and 7: the run uses (1, 2) and (2, 1),
with 4 submits and 4 vision requests, and keeps score and reason; a plain `resume` asks nothing and keeps the pick;
`resume --take 1=1` wins with no request; `judge_takes` with no `takes` is exit 2; under `--local-only` the loopback
service passes (the stop is the generated scene's); a service that gives no score leaves take 1 in each scene with a
`takes` warning each, and no take is made twice (4 submits for 4 takes). Unit `judge.rs`: a take reply past a
thinking part, a score over 10 and an empty reason are refused.
