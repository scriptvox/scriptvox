# Smart cut (`smartcut.rs`): learned from LosslessCut, rewritten in Rust, no code copied

Licence backlog row 9 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026: read the source, understand the logic, write our own in Rust.

Read on 9 Dec 2026: LosslessCut, https://github.com/mifi/lossless-cut, commit `2612072bef68403d308be75b9941d4cada5edaab`, GPL-2.0: `src/renderer/src/smartcut.ts` and the segment flow in `src/renderer/src/hooks/useFfmpegOperations.ts`.

What we learned: cut the part from the next keyframe on with a stream copy; encode only the frames from the asked start to that keyframe, with the source's codec; join the two; a part inside one keyframe interval is encoded whole.

What is ours: the end of each part is also cut at the last keyframe and encoded (theirs copies to the end); the plan is a pure function over every frame's packet time, so a variable frame rate counts right; the encoded pieces match the source's profile, level, pixel format, time base and colour tags; the sound is cut once on the picture's own frame times and encoded as one piece; the joined file is checked (clean decode, exact frame count, the frames on both sides of every seam against the source) and any doubt falls back to the normal encode with the reason in the answer; an exact seek on the keyframe for the copy (a later seek moved the packets below zero and the MP4 edit list dropped a frame). No line, name, constant, comment or test of LosslessCut was copied; the code was written from `docs/specs/smart-cut.md`.
