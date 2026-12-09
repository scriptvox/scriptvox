# Captions off the face (`caption_place.rs`): learned from OpenChatCut, rewritten in Rust, no code copied

Licence backlog row 11 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026: read the source, understand the logic, write our own in Rust.

Read on 9 Dec 2026: OpenChatCut, https://github.com/0xsline/OpenChatCut, commit `1d555c2b0684fd765a97652e5ce59989cb8cfed2`, AGPL-3.0: `src/geometry/caption-collision.ts` and `headZoneOf` in `src/geometry/geometry-math.ts`.

What we learned: a caption placement is a band on the frame; when that band meets the faces of the shown material the caption likely covers the speaker; the head is more than a tight face box. Theirs warns before export, with one face area for the whole clip.

What is ours: each caption page is placed on its own, from the faces in its own time (the finder samples every half second); the bottom stays unless the page covers a fifth of a face, then the top or the middle, whichever covers least (the top is left out when a hook or second line holds it); each face box grows by 15 percent on every side for the head; the move is written into each page's own ASS event (its vertical margin, `\an8` for the top); the answer counts the pages per place. No line, name, constant, comment or test of OpenChatCut was copied; the code was written from `docs/specs/caption-auto.md`.
