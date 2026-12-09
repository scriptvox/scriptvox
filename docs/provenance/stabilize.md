# Stabilise (`stabilize.rs`): learned from Concat, our own measure in Rust, no code copied

Licence backlog row 21 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 9 Dec 2026: Concat, https://github.com/jub0t/Concat, commit `ef21b1520bb72fd49f6db26191f80784f0ab491f`, AGPL-3.0: the module docs and outline of `src/crates/concat-host/src/stabilize.rs` and `src/crates/concat-vision/src/stabilize/store.rs`. Drift (GPL-3.0) was looked at for where it offers stabilising; its engine was not read.

What we learned: measure the camera's movement on small grey frames, each frame against the one before; a frame with too little texture counts as no movement; the correction is the measured path less a smoothed path.

What is ours: the correction is FFmpeg's vidstab (in the pinned FFmpeg, run as it is, a separate component), two passes with the least zoom that hides the edges; the shake measure is our own Rust (a shift search on 160x90 grey frames, the path less a centred moving average that narrows at the ends, in percent of the width), run before and after so the answer says how much steadier the result is; one frame in memory at a time. No line, name, constant, comment or test of Concat or Drift was copied; the code was written from `docs/specs/edit-stabilize.md`.
