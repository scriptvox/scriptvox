# Chain: one shot of 15 to 30 s from a row of 5 to 10 s clips (4 Dec 2026)

Most video rows give 5 to 10 s. A longer shot is made as a chain: segment 1 from the prompt, then each next segment
by image to video from the last frame of the one before, then one clip of the asked length. Our own design; hosted
tools call it "extend".

## When

- Brief: scene `generate.seconds` above the row's longest clip. Only a `seconds` the brief names: a long narration
  with no `seconds` still gets one clip, as before (no new cost, same plan id).
- CLI: `scriptvox generate --seconds N` above the row's longest clip.
- At most 30 s (`CHAIN_MAX_S`): drift grows with each segment.
- Only a `video.gen` row with image to video (`i2v`, `takes_start_picture` in `providers`). Exit 2 with the fix:
  a row with no image to video, more than 30 s, a row with no known price, or a last frame (`last_frame`,
  `--last-image`) on a chain.
- With no `model`, `make` picks only rows that can make the length (one clip or a chain). The ranking prices one clip.

## How

- Segments: `n = ceil(asked / longest)`, each the row's shortest length that covers `asked / n`. 20 s on a 5 s row:
  4 segments of 5 s. 12 s: 3 of 5 s.
- Segment 1: the scene's own request (its `image` or `first_frame` too). Segments 2 to n: the same row, the same
  prompt plus "The same shot continues from this frame.", the same seed, and the last frame of the segment before as
  the start picture.
- The last frame: FFmpeg reads the last second and keeps its last frame (`<shot>_seg<k>_last.png` in the run folder).
- The join: a cut on the shared frame. Each later segment drops its first frame (the last frame of the one before),
  then the whole is cut to the asked length. The sound of the parts is dropped.
- Jobs: `<shot>_seg1` to `<shot>_segN` (`clip_seg1` for `generate`, `scene2_seg1` for `make`), one after another,
  never at once: a segment needs the one before. Time is n x one clip. A rerun resumes each job and pays nothing again.
- FFmpeg and an H.264 encoder are checked before the first job, so a chain that cannot be joined is not paid for.
- The clip check runs on the joined clip, against the asked length.

## Plan and result

- Plan: one `generate` stage for segment 1 and one `chain` stage for each later segment, each at the price of one
  clip. The plan id and the store key carry `chain` (segments, seconds); a single clip keeps its old id.
- `generate` plan and result: `chain` with `segments`, `seconds_each`, `seconds`, `jobs`, `at_once: false`, `time`.
  `make`: `chains`, the same per scene with `scene`.
- A `chain` finding (warn) on every chain: drift (face, colour, detail) grows with each segment.
- Paid rows: each job reserves one clip's price against the cap.

## Measured, 4 Dec 2026 (stub queue, no GPU)

| Check | Result |
|---|---|
| `generate --model fastwan22-self --seconds 20 --plan` | 4 segments of 5 s; stages generate, chain, chain, chain; drift finding |
| Same, run | 4 submits in order: 1 to `t2v`, 3 to `i2v`, each with the PNG of the last frame of the segment before; output about 20 s; rerun: no new submit |
| `seedance-2-fal --seconds 20`, `fastwan22-self --seconds 31` | exit 2 |
| `make`, scene `seconds: 12` on `fastwan22-self` | 3 segments, joined `scene1.mp4` about 12 s |

Tests: `tests/generate.rs` (`a_long_shot_on_a_short_row_...`, `a_brief_scene_longer_than_its_row_...`),
`genjob.rs` `chain_tests`.

## Not done

- No real GPU run yet: how far a face or a colour drifts over 4 segments is not measured. The OpenArt row "Clips of
  15 to 30 s" stays partial until one proves it.
- No cross-fade: a cut on the shared frame only.
- Takes (`takes`) and the parallel clip jobs leave a chained scene out: it is one shot of its own.
- A row that gives another size on image to video than on text to video fails the join.
