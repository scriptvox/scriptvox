# Captions off the face: `edit --captions --caption-size large@auto`

Licence backlog row 11 (G091). Captions at the bottom covered the speaker's face in a vertical talk where the face sits low, and an agent could only pick one place for the whole video.

- `--caption-size large@auto` (or `@auto` with the normal size): each caption page stays at the bottom unless, in its own time, it covers a fifth or more of a face; then it goes to the top or the middle, whichever covers least. With `--hook` or `--captions-second` the top is not used.
- Faces: the face finder of `setup face-restore` (YuNet), every half second of the input, each box grown by 15 percent on every side for the head. Without it: refused (exit 2) with the setup command as the fix.
- The input as it is: not with a cut, `--speed`, `--duration`, `--reframe`, `--fit`, `--track` or `--lipsync` (refused: cut or reframe first, then caption the result). `--from/--to` may stay.
- Answer: `captions.placement`: `pages`, `bottom`, `top`, `middle`, `samples_with_faces`.
- Brief `caption_at: auto` for `make` is not built yet.

Tests: `caption_place::tests` (a low face sends the page up, no top with a hook, a face in the middle keeps the bottom, each page moved in order) and `caption_auto_is_refused_where_it_cannot_work` (`tests/edit.rs`). Real run (9 Dec 2026): a 6 s 1080x1920 clip from `fixtures/photos/made-face-clean.jpg`, the face low for 3 s and high for 3 s, two SRT pages: page 1 at the top, page 2 at the bottom, checked by eye.

Provenance: `docs/provenance/caption-auto.md`.

## A `make` video (9 Dec 2026)

`make` draws the captions in the same pass as the picture, so it cannot find the faces first. A brief or a patch with `caption_at: auto` is refused (exit 2) with the two calls that do it:

1. `make` the video with `"captions": "none"` (the run still writes `words.json`, `captions.srt` and `captions.vtt`).
2. `scriptvox edit <video> --captions-file <run>/words.json --caption-size large@auto`.

Real run: a 9:16 scene on the tool-made face photo, 2 pages, the finder saw the face in 10 samples, both pages stayed at the bottom under the chin (checked by eye). The cost is one more encode of the picture.
