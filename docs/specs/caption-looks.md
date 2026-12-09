# Caption looks: `"captions": "punch"`

Licence backlog row 12, gap G061. An agent asked for "captions like the viral clips" had to set six options by hand.

- A look is a name for a set of caption options ScriptVox already has: the animation (`karaoke`, `pop`, `reveal`), `caption_size`, `caption_outline`, `caption_box`, `caption_colour`, the highlight (`accent`) and `caption_case`. Ten looks, in `caption_look.rs`:

| Look | Animation | Size | Outline | Box | Text | Highlight | Case |
|---|---|---|---|---|---|---|---|
| clean | karaoke | normal | 3 | 0 | #FFFFFF | #FFD43B | mixed |
| panel | karaoke | normal | 0 | 0.75 | #FFFFFF | #FFD43B | mixed |
| punch | pop | large | 5 | 0 | #FFFFFF | #FF4D6D | upper |
| quiet | karaoke | small | 2 | 0.35 | #F2F2F2 | #9AD1FF | mixed |
| news | karaoke | normal | 0 | 0.9 | #FFFFFF | #FF5A4E | mixed |
| neon | pop | large | 3 | 0 | #E8FFFB | #39FF14 | upper |
| type | reveal | normal | 3 | 0 | #FFFFFF | #7CC4FF | mixed |
| bold | karaoke | large | 6 | 0 | #FFFFFF | #FFB703 | upper |
| soft | reveal | normal | 2 | 0 | #FFF8F0 | #F4A6C0 | mixed |
| contrast | karaoke | large | 0 | 1 | #FFEB3B | #FFFFFF | mixed |

- Where: `"captions": "<look>"` in a brief, an inline brief, a brand kit and a `resume --patch`; `--captions <look>` in `edit` and `clips`.
- Order: what the document sets itself wins, then the brand kit, then the look. A look is expanded in each document, so a patch to another look brings all of that look's values and replaces the old look's (test: `resume --patch {"captions": "punch"}` patches all seven fields).
- `accent` is the highlight; in `make` it also colours the cards and bars, as a brief `accent` does. `edit` has no case option and `clips` no highlight option: those parts of a look do not apply there.
- A look never sets a position, so a brief with a hook or cards stays valid with any look.
- An unknown name is refused (exit 2) with the list of looks.
- Arabic: libass shapes and orders the words; every look was rendered in English and Arabic and checked by eye (10 Dec 2026: all 20 frames read, the Arabic joined and right to left).
- Not built: `snapshot --captions` (a sheet of the looks on a frame of your video).

Tests: `caption_look::tests` (names do not clash with the animations, text and highlight differ, `reveal` has no box, an outline or a box carries the text, the highlight reads on black; a look fills only what is not set), the look patch in `tests/resume.rs`, and `edit_caption_look_and_unknown_name` (`tests/edit.rs`).

Provenance: `docs/provenance/caption-looks.md`.
