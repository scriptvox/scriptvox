# `scriptvox write --posts <run>`: the texts that go with a video (2 Dec 2026)

OpenCreator lists "Writing: scripts, posts, covers" (idea only, from its README; no code read). ScriptVox had the
script (`write`) and the cover (`export --cover-prompt`), and `export` wrote plain platform texts cut from the script.

- CLI: `scriptvox write --posts r_abc123 [--lang ar] [--text-row NAME] [--plan] [--approve <plan_id>] --json`.
  MCP: tool `write` with `{"posts": "r_abc123"}`.
- From the run's `request.json`: its script (or the scenes' scripts), its hook and the facts of `sources`. One call to
  the text row asks, for each platform of `registry/platforms.toml`, a `title`, a `description`, `hashtags` (1 to 8
  words) and a `post` (at most 280 characters).
- The code checks each text: not empty, no `<` or `>` (YouTube refuses them), the title and the description with its
  hashtags within the platform's `title_max` and `description_max`. An answer with faults is asked one more time with
  the faults listed; a second miss is exit 5 and nothing is written.
- Limits on record (2 Dec 2026): YouTube and YouTube Shorts, title 100 and description 5,000 characters, from YouTube's
  own help page (`text_url` in the table). The Instagram and TikTok help pages could not be read, so their texts are
  not held to a limit, and the finding `post_limits` says so.
- Saved as `.scriptvox/runs/<run>/posts.json` (`scriptvox.posts/v1`), never written over (exit 2). Each platform's
  entry has its texts and the limits it was checked against. Same money rules as `write`: `--plan`, `--approve`,
  `--max-spend`, `--local-only`.
- `scriptvox export <run>` takes posts.json: `metadata.json` gets `posts`, and `platforms.youtube.title` and
  `description` from the `youtube` entry (`youtube-shorts` for a 9:16, 1:1 or 4:5 run). `publish youtube` reads those
  two fields, so the upload carries them. The run's chapter lines are added to that description when they fit 5,000 characters
  (`chapters_in_description` says if they are there). posts.json is copied into the export folder too.

Tests: unit `posts_are_held_to_the_limits_on_record` (`src/write_posts.rs`); integration
`write_posts_holds_each_platform_to_its_limits_and_export_takes_them` (`tests/research.rs`): a fake text row answers a
120 character YouTube title, then a good one; 2 calls, the second names the fault; posts.json, no overwrite, and
`export` puts the title and description in `metadata.json`.

Not done: no real model run. No Instagram or TikTok limits (pages not read). The post is not sent anywhere: `publish`
covers YouTube and Hugging Face only.

Real run, 2 Dec 2026 (Qwen3-4B in a k8s Job): `write --posts <run>` on a 3-sentence run: 10 s, ok, `posts.json` with a
title, a description with hashtags and a short post for each platform; finding `post_limits` warns that Instagram and
TikTok have no limits on record.
