# Gate `face_text`: text over a face (MILESTONE-RIVALS M5, 2 Dec 2026)

Why: HyperFrames added a lint for text over a face in November 2026 (idea only).

- `check <run>` adds gate `face_text` when the faces part is set up (`scriptvox setup faces`): the run's video is
  sampled every half second at 640 wide, YuNet (MIT, the face finder of the faces part, on the CPU; no swap model is
  loaded) finds the faces, and every caption and card box of the run (measured as gate `text_bounds` measures it,
  with its times) is laid over them. A box on screen at that moment that covers a fifth of a face or more is a
  warning, with the time and the first words. Without the faces part, or on a plain file with no text layer, there is
  no gate.
- The faces plugin has a new mode, `--detect`: raw frames in, one JSON line of boxes per frame out.

Measured, 2 Dec 2026: a 14 s run, 28 samples, 1.7 s on 2 cores; no face in the picture and the gate passes. Unit
test `face_text_warns_only_when_text_and_face_meet` (`src/gates.rs`): a caption over a face at the same time warns, the
same face after the caption is gone passes, a face clear of the text passes.

Not done: a real run with a face. The owner rule is to test faces only with a face that the tool made, and no
generated face is on this machine (an image row needs a GPU Job or the 5 GB local model).

## Real run, 2 Dec 2026 (this machine, CPU)

A still of a made-up woman (from the FLUX run of `character.md`), one scene, `tts: none`, large captions, then
`check <run>`:

| Picture and captions | Faces found | Result | By eye |
|---|---|---|---|
| Medium shot, captions `middle` | 15 of 15 samples | pass | the captions sit on the scarf, below the face |
| Medium shot, captions `top` | 15 of 15 | pass | the captions cover the hair, not the face |
| Close-up, captions `middle` | 15 of 15 | warn: at 3.5 s one caption page covers the face | the captions sit over the mouth and chin |

The first page of the close-up covers only the chin (under a fifth of the face box), so it does not count.

