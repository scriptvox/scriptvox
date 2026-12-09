# Caption looks (`caption_look.rs`): learned from Tscaps, our own looks in Rust, no code or values copied

Licence backlog row 12 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 9 Dec 2026: Tscaps, https://github.com/francozanardi/tscaps, commit `6c4023fb4ce3b53f3a496ae3cfcc0f8abd6f02a1`, AGPL-3.0: `presets/templates/*/template.json` (the shape of a template) and `packages/engine/src/modules/bidi/` (how it decides a line's direction).

What we learned: caption looks kept as data, each a small set of colours, a weight, a size, a line limit and a place, with colour variants; a line's direction from the count of its strong characters.

What is ours: ten looks of our own names and colours over options ScriptVox already has; a look fills only what the document does not set and is expanded per document; no position in a look; the right-to-left order and shaping are libass's, which ScriptVox already uses. No name, colour value, line, comment or test of Tscaps was copied; the code was written from `docs/specs/caption-looks.md`.
