# Brief `stick_figure`: a stick-figure video from a script (2 Dec 2026)

Calls: CLI `scriptvox make --brief brief.json --json` with `{"stick_figure": true, "script": "...", "tts":
"kokoro-rust"}`; MCP `scriptvox_make {"brief": "brief.json"}` with the same file.

One agent call makes a stick-figure video from words. Needs `scriptvox setup browser` (the template is a scene
`html` page); it renders on the CPU with the pinned headless Chrome, free and local.

- `stick_figure: true` with `script` and no `scenes`: the script is cut into one scene a sentence. With `scenes`, the
  scenes stay as written. Each scene with words and no `html` or `overlay` of its own gets
  `html: "template:stick-figure"` and `html_data` `{pose, walk}`; a scene with its own page keeps it.
- The pose comes from the scene's words, whole words, first match in this order: `run` (run, ran, rush, hurry,
  race, chase, escape, fast, quick, sprint ...), `jump` (jump, happy, win, won, celebrate, excited, great, hooray,
  yes ...), `think` (think, idea, wonder, why, how, question, remember, learn, plan, maybe, know ...), else `wave`.
  The list is `stick::POSES`.
- What each pose draws (template `stick-figure`, also usable by hand with `pose`): `wave` walks in and waves; `run`
  runs in fast, leaning, then runs on the spot; `jump` walks in, then jumps with its arms up; `think` walks in, puts
  a hand to its head, and a question mark in the `accent` colour comes in. `walk` (the walk in) is about a third of
  the scene, 0.6 to 2 s (a run at most 1 s), so a short scene still shows its pose. The bubble shows only with `text`;
  this mode leaves it empty, as the captions already show the words.
- The field is used when the brief is read: the run's request has the scenes with their `html`, so `timeline`,
  `resume` and `plan` see ordinary scenes.

Not done: one figure only (no second character, no props or scenery), four poses, the words are English only (a
scene in another language waves), no lip or gesture timing to single words.

## Tests and real run

Unit `the_words_pick_the_pose_and_a_script_becomes_scenes` (poses, sentences to scenes, a scene with its own page
kept, no words refused, the short walk).

Real run, 2 Dec 2026, local (`tts: kokoro-rust`, `--local-only`, browser part set up): a 4-sentence script about Sam
made 4 scenes with poses wave, run, think, jump; all gates pass, 11.9 s. `snapshot` at one time in each scene: the
figure walking in, running with a lean, a hand at its head with the yellow question mark, and both arms up in the
air. The first try (`r_e7e7e7`) had scene 1 (1.6 s) end before its 2 s walk, so it never waved; the walk now follows
the scene's words, and the second run (`r_a4debd`, walks 0.6, 1.0, 1.6 and 1.3 s) waves in scene 1 at 1.5 s.
