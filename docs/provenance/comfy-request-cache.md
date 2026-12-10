# The ComfyUI request cache (`Generator::base`): learned from ComfyUI, our own code

Licence backlog row 18 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 10 Dec 2026: ComfyUI, https://github.com/comfyanonymous/ComfyUI, commit `fdeffc249c0d2758f3c10c9f999294f40a6e20dc`, GPL-3.0: `comfy_execution/caching.py` (`CacheKeySetInputSignature`: the node signature from its class, its sorted inputs and its ordered ancestors; `IS_CHANGED` and `NOT_IDEMPOTENT`).

What we learned: a result is the same only if everything that made it is the same, the graph included; some inputs live outside the graph and need their own check.

What is ours: one hash of the whole graph file in the request, so the existing plan id, run folder and store keys change with the graph; the limit for state outside the graph is written in `connect.md`. No line, name or comment of ComfyUI was copied.
