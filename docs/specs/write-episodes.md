# write: a story to episodes (`write --from-text --episodes N`, 2 Dec 2026)

ViMax (MIT) has "novel to episodes". Read: its README feature line only, no code. Own design and code. Scorecard row
"Novel to episodes" (P12.6).

Agent call: `scriptvox write --from-text story.txt --episodes 4 --duration 60 --out series.json --json`, or the MCP
tool `scriptvox_write` with `{"from_text": "story.txt", "episodes": 4, "duration": 60, "out": "series.json"}`.

## What it does

- In: a plain text file (UTF-8), a chapter or a short novel. `--episodes N`, 2 to 12. `--duration` is the length of
  one episode (default 45 s, 10 to 600). `--lang` (default en), `--tts`, `--text-row`, `--plan`, `--max-spend`,
  `--local-only` as in `write`. Not with `--from`, `--topic`, `--cuts`, `--shots` or `--sources-card`.
- Out: N briefs `<out>-01.json` to `<out>-NN.json` (default out `brief.json`). The result lists them in
  `artifacts.briefs`, and `episodes` gives each file, title, ending, scene count and word count. `next` has one
  `scriptvox plan --brief <file>` per episode.

## How

1. The code splits the text into N parts of about the same length, only between lines. A line longer than a part is
   cut between words. Each part is at most 12,000 characters (`PART_CHARS`), so the text is at most N times that.
   Longer, or a part under 200 characters: exit 2 before any call, with the fix. Nothing is cut silently.
2. One outline call. The model sees the start of each part (24,000 characters in all) and answers `cast` (at most 8,
   each with `name` and `look`) and exactly N `episodes` (each with `title`, `summary` and `ending`, a short hook
   line).
3. One call per episode, in order. The model sees the outline, the cast, its own part in full, and the ending of the
   episode before. It answers `hook` and `scenes`, each with `script`, `shot` and `who` (cast names).
4. The code builds each brief: `lang`, `duration`, `hook`, and scenes with `generate: {"prompt": shot, "still":
   true}`, `who` for the cast in the picture, or `character: false` when none of them is in it. The episode's
   `ending` is added to the last scene's script by the code, so every episode ends on its hook.
5. The cast comes from the outline only: every brief has the same `characters` (`name`, `prompt` = the look). `make`
   keys a character's reference picture in the store by the image row, the prompt, the aspect and the brief's
   `style`. So with the same row, aspect and style, episode 2 starts from the same picture as episode 1, with no new
   call.

## Checks (an answer that fails one is asked one more time, with the fault)

- Outline: JSON, exactly N episodes, each field 1 to its limit, no name twice (case is ignored).
- Episode: 1 to the scene limit of `write`, each `script` 1 to 600 and `shot` 1 to 400 characters, every `who` name is
  in the cast (the cast's spelling is kept), at most 4 names in a scene, and the brief passes the brief parser.
- The length is a finding (`fit` warn per episode), not a second call.

## Small models (2 Dec 2026)

A real run with Qwen3-4B-Instruct-2507 (`--episodes 2 --duration 30`) stopped with exit 1, `SVX_WRITE_INVALID`:
"`scenes` must be a list of 1 to 12 scenes", twice. The code read the first JSON object of the answer, so a list of
scenes alone, or an answer cut off inside its list, gave one scene and no `scenes`. Now:

- The episode prompt shows an exact answer of 2 scenes (valid for the outline: its `who` is a cast name), and says
  that all scenes go in the one `scenes` list at the top level.
- These shapes are read as the episode, as they lose nothing: `{"episode": {...}}` (any one key whose value has
  `scenes`), `{"episodes": [{...}]}` with one episode, `scenes` as one object, and a list of scenes alone.
- A fault says what came: the count of scenes, the keys of the answer, or "one scene, not the episode (or it was cut
  off)". The second ask carries it, as before.

Test: `write_episodes::tests::an_episode_is_read_from_the_shapes_a_small_model_gives` (fixed answers in each shape,
a cut answer, other keys, 13 scenes, and the prompt's own example).

## Plan and cost

One `text_rows::plan` for the whole command: at most 2 + 2N calls (the outline and each episode, each asked at most
twice), each with the largest prompt. The plan id has the hash of the file, N, the duration and the language, never
the text. `--plan` sends nothing and shows the files and the part sizes. A paid row or a network row with no price
stops for approval (exit 4), as `write` does. When an episode fails after paid calls, the episodes already written
stay and are listed in `written`. No valid answer in 2 tries: exit 1, `SVX_WRITE_INVALID`. A failed call keeps the
exit of the row (for example 5 for a timeout, 10 for a key).

## Tests

Unit (`write_episodes.rs`): the split, the outline checks, an episode with the cast and the ending, the file names.
Integration `write_from_text_makes_episodes_with_one_cast` (fake text row): no row sends nothing, `--plan` sends
nothing, 4 calls with one ask again for a name not in the cast, episode 2 has only its part and the ending of
episode 1, both briefs have the same `characters`, `plan --brief` reads both briefs and stops only for the missing
image row (exit 10; the test home has none), existing files and a paid row stop before any call. MCP: `typed_args` maps `from_text` and `episodes`.

## Not done

- No episode was read by a person. The 4B run was not repeated after the fix below.
- The outline sees only the start of each part when the text is longer than 24,000 characters.
- No ask again for a missed length; no check that the story of an episode follows its part.
- The look of a person is words only; there is no picture from the text.
- `make` needs an image row for the stills (`scriptvox setup image-local`, or a row with a key).
- Lengths are counted in characters (`chars`), so Arabic gets the same room as English.

Real runs, 2 Dec 2026 (Qwen3-4B-Instruct-2507 in a k8s Job, a 5-paragraph story, `--episodes 2 --duration 30`):
1. The outline named only Mariam as cast, and episode 1 named Saeed: the whole command stopped. Fixed: a name outside
   the cast stays out of `who` (no reference picture) and the scene's `note` says so.
2. After that fix, episode 1 was valid (5 scenes with Mariam, ending on the outline's hook line); episode 2 came back
   twice as one scene, likely cut at the token room. Fixed: an episode gets at least 3000 tokens. The failed command
   names the files it wrote (`series-01.json`).
3. With Qwen/Qwen3.8-27B (vLLM on a lab server, a thinking model), episode 2 failed twice: "the answer is not JSON". The raw
   answers (`SCRIPTVOX_TEXT_DEBUG`) showed the cause: `finish_reason: length`. The model spent its room on reasoning
   (it counts the words one by one), 3000 of 3000 tokens, and the answer was empty; episode 1 was also cut once
   (2785 tokens of reasoning, the JSON cut after 2 scenes). Episode 2 is the harder one: its part is 2 short
   paragraphs, so the model pads to the word count and counts more. The same request with 12000 tokens of room
   finished with 3334 tokens (2992 of reasoning) and 4 valid scenes. Fixed in `text_rows::Budget::chat`, for every
   command that asks a text row: an answer cut at `max_tokens` is asked one more time with 4 times the room, when the
   approved cost has room for it. So a call can be 2 requests; the cost cap of the plan still holds.
   Test: `a_thinking_model_cut_at_its_token_room_is_asked_again_with_more_room` (the real answers of this run).
4. Real run after the fix (Qwen3.8-27B, same story, `--episodes 2 --duration 30 --tts edge`): exit 0, 3 calls, about
   2 minutes. Both briefs written with the same `characters` (Mariam, Saeed). Episode 1 (4 scenes, 102 words) tells
   paragraphs 1 to 3 and ends on the outline's hook "The waves answer her call, and she is alone."; episode 2
   (4 scenes, 105 words) opens from that line, tells paragraphs 4 and 5, and its last line is the outline's ending
   "Every summer, the sea still keeps its promise." In this run no answer was cut (reasoning 2017 and 2410 of 3000), so
   the second ask did not fire; the resend above is its proof on the real service.

Debug: `SCRIPTVOX_TEXT_DEBUG=<folder>` writes each text-row request (messages, `max_tokens`) and the raw answer to
`call-NN.json`. It is off by default, and the key is never written.
