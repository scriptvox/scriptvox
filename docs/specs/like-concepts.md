# A concept set from a reference: `analyze --like --concepts N` (2 Dec 2026)

Gap: OpenMontage turns a reference into 2 or 3 concepts, each with a cost, and the person picks one. ScriptVox's
`plan` priced one brief, and nothing made a set. Ideas only from OpenMontage (AGPL, no code read or copied); our own
design and code.

CLI and MCP, one line: `scriptvox analyze ref.mp4 --like new.json --concepts 3 [--topic "<subject>"] [--text-row
<name>] --json`; MCP `scriptvox_analyze` with `{"input": "ref.mp4", "like": "new.json", "concepts": 3}`. Add `--plan`
(MCP `"plan": true`) to price the text calls and send nothing.

## What it does

1. The text row first (`write.md`, section 1): a paid row stops for its approval, and a row on a network service
   with no price stops for one too, before any frame or sound is sent. The plan id holds the reference's sha256, N
   and the topic. At most 2 calls (one answer that is not valid is asked again with its fault), the prompt at most
   6000 characters, `max_tokens` 3000 + 2000 per concept. N is 2 or 3. A thinking model needs the row's
   `think = false` (`connect --text --no-think`, `write.md` section 1): with thinking on, the real run below spent
   5583 to 6600 tokens thinking, and one call ran past the 180 s limit of a call.
2. The style read and the starter brief of `like-style.md` (`--concepts` reads the style by itself).
3. One call to the text row for all N concepts (the row runs at temperature 0, so N calls would give one idea N
   times). The prompt has the subject (the reference's words when the speech row gave them, else the vision row's
   subject, or `--topic`), and one line per scene: role, seconds, word count, card kind and what the card needs.
   The model gives words only: `angle`, `structure`, `hook`, and per scene `script` and `card_words`.
4. The code builds each brief from the starter: the same scenes, cards, roles and style fields, the new scripts, and
   the card words in the card (a title's text, list or steps items, diagram boxes chained by arrows). `duration` is
   left out, so the length follows the voice. An answer is valid only when it has N concepts, each with every scene,
   no two with the same angle or hook, and each brief passes `Brief::load`.
5. Files: `<name>.concept1.json` and on, next to the starter brief. Then `main` plans each one as `scriptvox plan
   --brief` does: the result's `concepts` lists `n`, `brief`, `angle`, `hook`, `structure`, `words`, `plan_id` and
   `cost_usd` (or `plan_error`). `metrics.text_calls`, `metrics.cost_usd` (the text calls), a `claims` warning (the
   facts are not checked) and `next`: pick one, then `make --brief`.
6. Errors: N outside 2 or 3 is exit 2; no text row exit 10; no valid answer in 2 calls exit 1 `SVX_WRITE_INVALID`. No
   file is written then (the starter brief neither), so the same command can run again. A text call that fails (a
   timeout of 180 s) also writes nothing.

## Tests (no network)

`like_concepts.rs` unit tests: the prompt holds the shape, the subject and the topic; an answer after a thinking part
with braces is read; two concepts with one hook, a wrong count or a missing scene are not valid. `tests/like_style.rs`:
a fake service plays the vision row and a text row on 127.0.0.1; the first text answer has one hook twice and is
asked again with the fault; two briefs, each with a `p_` plan id and cost 0; `--plan` gives the text plan and sends
nothing.

## Real runs (2 and 3 Dec 2026)

Reference `r_b82290` (20 s, cards over a green gradient, see `like-style.md`). Vision: Qwen3.8-27B on the owner's GPU
service. Text row: the same model, connected through a loopback forwarder on this machine, so it ran as a free local
row with no `--approve`. The same model as an https row with no price stops at exit 4 for `--approve` (`write.md`
section 3); that path was not run for real.

- `analyze ref.mp4 --like c.json --concepts 3 --plan`: plan id, cost 0, 2 calls at most, 6000 characters, nothing sent.
- Thinking on (`connect lab27b --url http://127.0.0.1:18427 --text --model Qwen/Qwen3.8-27B`): one run passed on
  its second call (call 1 spent all 6600 tokens thinking; call 2 thought 5583 tokens, 103 s); 3 concepts, each
  planned at cost 0; concept 1 made with `tts: kokoro-rust` (run `r_eb2862`, 20.7 s, every gate passes). With
  `max_tokens` 9000, the next run's call took 217 s on a loaded server and stopped at the 180 s limit: exit 5, and
  no file was written. So `--no-think` was added.
- Thinking off (`connect ... --no-think`), the committed code: `analyze ref.mp4 --like z.json --concepts 3`, exit 0 in
  1 min 19 s, 1 vision call, 1 text call (948 tokens, 0 thinking, 68 s). 6 scenes (hook with a title, explain,
  explain with a title, explain with a diagram, explain, call to action with a list). 3 concepts, each planned at
  cost 0: "Myth vs Fact", "Think rain is just water falling from the sky?", 65 words; "Personal Story", "I watched
  my street turn into a river.", 66 words; "Question", "Where does the rain go after it stops?", 63 words.
- Concept 2 with `tts: kokoro-rust` (local, free): `plan` cost 0, stages voice, render and check only; `make
  --detach`, `wait`: run `r_ea619e`, 23.3 s, every gate passes. `snapshot --sheet 9`, read by eye: the green
  gradient, the titles "Street Flood" and "Hard Surfaces Cause Runoff", the diagram Rain, Garden, Soil, the list, and
  captions in a dark box with the yellow lit word, as in the reference.

Not done: the concept prompt does not see the frames (only the roles, cards and words); the model's facts are not
checked (a `claims` warning says so); the https row with `--approve` was not run.
