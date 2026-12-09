# Quality target (`quality_target.rs`): learned from Av1an, our own search in Rust, no code copied

Licence backlog row 26 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 9 Dec 2026: Av1an, https://github.com/rust-av/Av1an, commit `e74c3e23f09a696107345876ba256edecd34ab23`, GPL-3.0: `andean-condor/src/core/sequence/target_quality.rs` (`next_probe_quantizer`, `untested_quantizer`, `quantizer_bounds`, `predict_quantizer`).

What we learned: probe a few quantizers, bracket the target between the scores above and below it, predict the next quantizer from the scores so far (else the middle of the bracket), and never probe one twice; stop at a probe limit.

What is ours: one whole video, not each scene; probes on three short parts spread over it, the worst part decides; a straight line between the two bracket points only (no higher-order fits); the highest CRF that met the target wins; the finished copy is scored again whole and the answer says if it met the target. VMAF is FFmpeg's libvmaf, run as it is. No line, name, constant, comment or test of Av1an was copied; the code was written from `docs/specs/export-quality.md`.
