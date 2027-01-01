# Changelog

## 0.2.2

- Muse accepts ordered pictures and voice samples through the CLI, briefs and MCP. Saved personas can carry a consented voice sample. Plans use the list price.
- Eleven v4 can read each scene with a different voice. Bracketed directions stay out of captions. See [talking scenes](docs/specs/talking-scenes.md).
- Generator settings can no longer supply unchecked voice URLs.
- Incomplete voice consent records are refused. Existing proof and own-voice records still work.
- Persona saves refuse linked folders.
- A character’s voice sample overrides the saved persona’s sample.
- Changing speech engines on resume clears the previous engine’s model.
- A resume patch can set `tts_model` for the first time.
- Eleven v4 directions no longer add time to generated clips or trigger timing warnings.
- ScriptVox rejects oversized samples before loading them and checks the duration of the audio it sends.
- Muse keeps the opening image for older scenes with `who` and no voice or explicit references.

## 0.2.1

A full test of every function by command and by MCP, and the repairs that came out of it.

Data safety
- `uninstall --purge` removes only ScriptVox's own standard folder. A folder that you set with `SCRIPTVOX_DATA` is never
  deleted: the command lists what is there and leaves the choice to you.
- A new edit of the same video gets a new name and no longer replaces the last one. `--plan` writes no file.
- `--local-only` refuses every step that needs the network, before any approval. A service on this computer is allowed.

Make
- Many scenes with a `look` render in groups: 16 scenes take seconds, not minutes.
- Old videos keep the voice that made them when you replay, remake or change them, also after `setup voice-rust`.
- Each caption edit has its own caption file. A video whose captions were overwritten by 0.2.0 stops with a clear text.
- The title of the `3d` template has an outline, and an unknown shape is refused with the list.

Edit
- `--keep a-b@copy` works together with a look, a fade, a duration, a speed range, a lower third or a progress bar.
- Sound up to one second shorter than the picture is accepted with a warning. Loops join with no gap.
- `edit --plan` refuses what the real run refuses.

Paid models
- `generate --detach --approve` starts in the background as it says, so a job can be cancelled.
- `analyze` reads a folder of raw clips and makes a plan for a vlog.
- After a locked provider account is paid, the same command can go on. New rows for talking people and for moving shots.

## 0.2.0

Main change: every feature is complete through the command line and the MCP tools, with JSON in and out, so an AI agent
makes and edits the whole video. The pages of `serve` and `review` are only a view.

New: make
- `make "<topic>"` and `write`: a topic, a text or a story to a brief, episodes with one cast, posts and covers, a
  narration for a film, a recap of a drama (`--remix`). These need a text model that you name.
- Scenes in HTML (`scriptvox setup browser`), stick figures, 20 motion recipes, motion blur, depth moves
  (`setup depth`), and a post card with replies that come in with the voice.
- A talking picture (`setup presenter`), face restore and face swap (`setup faces`), picture edits from words
  (`edit-image`), picture upscale. A real face needs a consent record, and a changed face carries a label.
- `takes`: several takes of a scene with a contact sheet; places, objects and people that stay the same, saved by name
  (`persona`); shots up to 30 s from chained clips; several clip jobs at the same time.
- A free music library of 11 CC0 songs, a saved brand kit, and Chinese, Japanese and Korean captions and voices.

New: edit
- `timeline`: trim, move and change scenes by command. `captions`: change one caption by its number.
- `edit`: stabilise, lower third, layouts, fades, a new voice-over, and cuts that copy the untouched parts
  (`--keep a-b@copy`). Captions can keep off the faces (`--caption-size large@auto`) and take one of ten looks.
- `edit --captions-file late.srt@sync` moves an early or late subtitle file to the sound.

New: understand and translate
- `analyze` reads a video shot by shot, and makes a brief in its style. `media find` searches your own videos by what
  was said and seen. `clips --by signals` finds highlights with no speech.
- `translate` and `dub --to`. Speaker labels on your own computer (`setup speakers`), and a dub with a voice for each
  speaker.

New: check and export
- The loudness check reads the true peak. New checks for text over a face and for captions too fast to read.
- `export`: the smallest file that keeps a picture score (`--format av1@93`), a GIF of one part, chapters, one zip,
  and timelines for editors. The CapCut draft was checked by its format only, not opened in CapCut.

Safer
- Output paths and copied files do not follow links. Downloads stay on public hosts. MCP tools stay in the folders that
  you allow. The zip and SQLite libraries were updated for published security faults.

Limits
- Rows that make video or music on your own GPU need a server that you run. `scriptvox providers` shows for each row
  if it was proven on your computer.
- Posting to YouTube was not run with a real account. The programs are not signed. macOS is a preview.

## 0.1.0 (first public release)

Added after the private build of 10 Nov
- macOS preview for Apple silicon and Intel: the install script takes macOS, and FFmpeg and uv come from Homebrew.
- Local speech to text in Arabic: `scriptvox setup speech-local --arabic` downloads an Arabic Whisper model
  (Apache-2.0), used when the language is `ar`.
- Five more languages on the free voice: Spanish, French, German, Portuguese and Indonesian, with caption rules.
  IPA in `say`, delivery cues, and an SSML break as a pause.
- Reels: a video with no words, a pause at the end, beat cuts with music from an address, and any song as music
  with one short notice.
- `research` and `write`: facts from key-less sources, cards built from the facts, a Sources card, and Arabic.
- More cards (table, number line, diagram, steps, gauge, progress), several cards in one scene, `card_style` paper
  for light pages, and five more transitions.
- Twelve starter briefs (`scriptvox recipes`), two of them in Arabic.
- `edit`: remove bars, hold, loop, deinterlace and tilt. Brief sizes from 720 to 2160.
- Long videos render in groups of scenes, so memory does not grow with the number of scenes.
- Captions: one page on screen at a time, and the words of a scene end with its sound.


Renamed
- The project is now ScriptVox (it was Rawivox). The binary is `scriptvox`, variables are `SCRIPTVOX_*`, error codes
  start with `SVX_`, result schemas are `scriptvox.result/v1`, and the folders are `~/.config/scriptvox`,
  `~/.local/share/scriptvox`, `.scriptvox/` in a project and `scriptvox-out/`. Nothing was published under the old
  name, so there is no alias: move the two folders, and set the keys again if you do not.

Fixed in the last checks
- `--stock auto` with no key no longer fails the run when the free sources have nothing for a pair of words.
- `make --detach`, and so the MCP tool, stops at once on a paid plan with no approval.

Made and checked
- Scenes in the brief with their own visual (own clip, photo, stock or a generated clip), cards (title, stat,
  lower third, list, bar chart), hook, outro with logo, brand accent, transitions, `pop` captions.
- `look` colour grades, scene `camera` moves, smooth 24/25 fps clips, short clips slow down instead of freezing.
- Generated clips, images, music, speech, transcripts, upscale and cut-outs through one job runner with resume and
  no double submit; free open models on our own GPUs, paid rows only with approval.
- Sound: generated music beds, `sfx`, scene `ambience` (testing only), dubs that keep the original background
  (`base_sound`), -14 LUFS everywhere.
- Arabic first: right-to-left captions with numbers, Arabic-Indic digits in stats, an open Arabic voice for drafts.
- The same person across scenes (`character`, `characters`, `who`) from one reference picture, stills (`generate.still`), the right file for each line of a folder (`media_match`, `media_from`).
- Key words in the captions (`emphasis`), `reveal` captions, a colour for the second speaker, no-voice videos (`tts: none`), a scene `voice`, picture in picture (`inset`), plain `background`s, brand `font`, `.cube` LUTs in `look`, more cards (formula, plot, code, quote, compare, donut, timeline), 12 transitions, 8 frame shapes.
- `make --draft` and `resume --final`: a fast look first, with the same layout.

Existing video
- `analyze` (cuts, pace, loudness, transcript with sentences), `edit` (cut pauses, `--keep` by transcript,
  `--from/--to`, reframe with subject tracking, captions, logo, -14 LUFS), re-voice and translate over `base_video`.
- `clips` (a long talk into ranked shorts with hooks), `join` (clips of any size), `edit --music`, `--speed`, `--hook`, `--cut-fillers`, `analyze --like` (a starter brief in the style of a video).

Checks and hand-over
- Gates on every frame plus `words` (the voice is heard against the script), `judge` (a vision model scores frames
  against the brief), `export` (a publish folder with `commercial_ok`).

Agents
- Every command prints one JSON envelope; skills for brief, Arabic, prompts, providers, review, edit, sound and
  motion; `scriptvox mcp` for MCP clients.


## 0.0.1 (not released)

- skeleton with result envelope, exit table and push block (RVX-000)
- local licence and quality gates (RVX-001)
- spike: answer the 9 v0.1 risk questions (RVX-002)
- agent-mode guard and key redaction (RVX-003)
- filtergraph path escaping, fontconfig and static fonts (RVX-006)
- caption engine with measured line breaks (RVX-007)
- FFmpeg engine and zero-key demo video (RVX-004)
- RVX-RPC host and embedded Python worker (RVX-009)
- Edge TTS, voice policy and the first make --script (RVX-010)
- pause tags with exact silence, Arabic keywords and digits (RVX-011)
- duration fitter with TTS-rate retry and pre-TTS check (RVX-012)
- encoder probe, BT.709, atomic output, aspects and templates (RVX-005)
- own media as the shot list, media add, path-root check (RVX-013)
- run store with state.db placement, events and status (RVX-015)
- content-addressed cache with verify-on-read, TTS reuse (RVX-014)
- detach, wait, cancel and status for runs (RVX-016)
- chunked render with watchdog, resume and stream-copy stitch (RVX-017)
- pinned toolchain provisioner, setup and download limits (RVX-018)
- doctor with fix_safe checks, mode_ready, redact; uninstall (RVX-019)
- provider keys from env or a user-only keys.toml, keys set --stdin (RVX-020)
- stock video rows (Pexels, Pixabay) with fallback, cache and credits (RVX-021)
- providers and tools self-discovery with snapshots (RVX-022)
- synthesized music beds, ducking and two-pass loudness master (RVX-023)
- quality gates over every frame, check and snapshot (RVX-024)
- briefs, schema command, schema freshness and compat gates, 6 recipes (RVX-025)
- plans with plan_id, approval above zero cost, ledger spend cap, idempotency (RVX-026; its `--commercial` flag was removed on 5 Nov 2026)
- ElevenLabs paid TTS through ledger.reserve, keys only by env (RVX-028)
- resume --brief child runs, plan alias, exact exit replay; §4 session test (RVX-027)
- embedded recipe, receipt, explain, replay (cache only) and remake (RVX-030)
- generated Claude skill, plugin and marketplace, init --agents, README, AGENTS, CREDITS (RVX-032)
- plan-time text lint for font coverage and broken Arabic (RVX-008)
- scriptvox licenses with embedded cargo-about notices and components (RVX-031)
- bench command, release-check gate, launch scripts (RVX-033, partial)
