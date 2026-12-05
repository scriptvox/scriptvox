# Replace a person in a video with a character, or move a character like a person (Wan2.2-Animate-14B)

Two modes of one model, one image, one weights artifact: replace (kind `swap`, row `wan22-animate-14b-self`) and
animate (kind `motion`, row `wan22-animate-14b-motion-self`, section "Animate mode" below).

4 Dec 2026. DRAFT: nothing here was run (image `20261204a` is built, replace only). Every time, memory and size
not marked "read" is an estimate and UNVERIFIED until the proof Job below.

Gap: famous.py rows "Replace a person in a video with a character" and "Motion control from a reference clip" (both
P). The Viggle swap engine (`engines_h3.py`) needs about 124 GB of weights, 87.4 GiB of card and up to 256 GB of host
RAM, and wants frames of the clip repainted by hand. The goal here: one H100 (94 GB), at most about 100 GB of host
RAM, under 10 minutes for a 5 s clip, one picture of the character in.

## Candidates (public pages, read 4 Dec 2026)

| Engine | Replace in place (keeps background) | Inputs | Weights | Card | Speed | Licence (data) | Runs with |
|---|---|---|---|---|---|---|---|
| **Wan2.2-Animate-14B** | yes, `--replace_flag`, plus a relighting LoRA so the character takes the scene light | clip + 1 picture; pose, face, background and mask videos made by its own preprocess (YOLOv10m, ViTPose-H, SAM2) | about 58 GB of the 71 GB or more repo (list below) | not stated; README says 80 GB for single-GPU Wan 14B | not stated for Animate; 20 steps, no CFG, 77-frame segments at 30 fps | Apache-2.0 (code and weights); YOLOv10 weights AGPL-3.0; ViTPose, SAM2 Apache-2.0 | its own `preprocess_data.py` and `generate.py` (single-GPU command in README); diffusers `WanAnimatePipeline` since 13 Nov 2025 (82 GB fp32 folder, preprocess still outside, no documented LoRA load) |
| Wan2.1-VACE-14B | partly: "Swap-Anything" through masked video plus reference picture | clip + mask video + picture; masks from its annotators | 75 GB | not stated | not stated | Apache-2.0 | own scripts; the page credits community diffusers support (pipeline name not read) |
| MoCha | yes, end to end, no pose | clip + mask of the first frame + 1 or 2 pictures | 28.6 GB checkpoint plus Wan2.1-T2V-14B | not stated | not stated | weights tag AGPL-3.0; code licence not stated | own `inference_mocha.py` |
| UniAnimate-DiT | no: animates the picture with the pose of the clip; the page does not say the clip's background is kept | picture + clip (pose by DWPose) | Wan2.1-I2V-14B-720P plus LoRA | 23 GB at 480p, 36 GB at 720p | about 3 min for 5 s at 480p, 13 min at 720p (A800, TeaCache) | not stated on the page | own scripts |
| MimicMotion | no: pose-guided animation of the picture | picture + pose clip | SVD 1.1 plus its U-Net | 16 GB | about 20 min for 35 s (4090) | not stated on the page; SVD base | own `inference.py` |

UniAnimate-DiT and MimicMotion fail the first column. VACE swaps by mask only (no pose or face drive), so motion and
expression likely follow the source less well (judgement, not tested). MoCha is close in task but its speed and card are not stated and its
weights are larger in total (Wan 14B base plus 28.6 GB).

## Choice: Wan2.2-Animate-14B, replace mode, through its own scripts

- The only candidate built for this exact task, with one picture in, a public single-GPU command and a relighting LoRA.
- Through its own scripts, not diffusers: the diffusers route still needs the original preprocess, has no documented
  LoRA load, and its transformer folder is 69 GB of fp32 (82 GB total) against 34.5 GB of bf16 shards.
- The code is Apache-2.0, but it is not a package and pins old `transformers` (<= 4.51.3), so it runs as two child
  processes in its own image (`Dockerfile.animate`), fetched unchanged at commit `1ea34ff` with sha256. No line of it
  is copied into this repo. YOLOv10 (AGPL-3.0) runs only inside that separate part.

## What was written

- `services/gen/engines_animate.py`: engine `wan22-animate-14b/replace`. In: `video_url`, `image_url`, optional
  `short_edge` (480 default, or 720), `duration` (1 to 10 s; the row sends none, so the whole clip, cut at 10 s), `seed`. Runs
  `preprocess_data.py --replace_flag` (README values `--iterations 3 --k 7 --w_len 1 --h_len 1`), then
  `generate.py --task animate-14B --replace_flag --use_relighting_lora --refert_num 1 --sample_steps 20`, then puts
  the source sound back (`-shortest`). Reuses `save_uri`, `probe`, `run_child` of `engines_h3.py`.
- `services/gen/Dockerfile.animate`: torch 2.8 devel base (SAM2 at the pinned commit always builds `sam2._C`, and the replace preprocess calls it), prebuilt flash-attn 2.8.3 wheel by sha256 (`model_animate.py`
  calls `flash_attention`, which asserts and has no fallback), `onnxruntime-gpu` (`pose2d.py` asks for the CUDA
  provider; `LD_LIBRARY_PATH=/opt/conda/lib` as in `Dockerfile.lipsync`), SAM2 built in place for sm_90 and put on
  `PYTHONPATH`, import checks at build.
- Row `wan22-animate-14b-self`, new kind `swap` (`generate --video <clip> --image <character>`), `unverified = true`.
  The kind sends `{video_url, image_url}`; Rust test `swap_and_motion_rows_send_the_clip_and_the_picture` and Python
  test `animate_replace` check the same body.
- Consent (agent first, the same rule as `presenter` and `face swap`, code `faces::consent_of`): a swap row needs
  `--generated` (the character picture is a file of a run of this project), `--own` (your face) or `--consent <file>`
  (another person; the file is kept as its sha256 only). Without one: exit 10 (`needs_input` field `consent`, the fix
  names the three flags), before any network or money, and in `--plan` too. The
  result and the plan carry `consent` (`kind`, `face_sha256`, and `proof_sha256` for a consent file). The MCP tool
  `scriptvox_generate` has the same three fields. `providers test` sends its own test pattern (no face) and records
  `consent.kind = test_pattern`. The consent is for the face of `--image` (the face that ends up in the clip), as in
  `face swap`; the person filmed in `--video` is not asked about (owner's call). Test:
  `a_swap_row_asks_whose_face_before_any_call_and_records_it` in `tests/generate.rs` (stub queue).
- A swap row now takes `--image` (before 4 Dec 2026 it was refused as "no image to video endpoint").

## Animate mode: motion control from a reference clip (4 Dec 2026, not run)

The same model without `--replace_flag`: the character of the picture moves like the person in the clip, in the
picture's own scene. Gap: famous.py row "Motion control from a reference clip" (P; not flipped here).

Read from Wan-Video/Wan2.2 at `1ea34ff` (README, `preprocess_data.py`, `process_pipepline.py`, `retarget_pose.py`,
`wan/animate.py`, `generate.py`), read only, no code copied:

- README animation command: preprocess with `--retarget_flag --use_flux`, then `generate.py --task animate-14B
  --refert_num 1` with no `--replace_flag` and no `--use_relighting_lora`.
- `--use_flux` loads `process_checkpoint/FLUX.1-Kontext-dev` onto the card. It is not in the weights list below, so
  ScriptVox runs `--retarget_flag` only. `preprocess_data.py` allows that (it asserts only that `use_flux` needs
  `retarget_flag`), and `get_retarget_pose` then uses the plain poses (no model load, no assertion). Its help
  recommends FLUX when the picture or the first frame of the clip is not a front pose. UNVERIFIED: the quality
  without FLUX.
- UNVERIFIED, a crash risk read in `retarget_pose.py`: it indexes keypoints with no check (a missing neck gives a
  TypeError, a zero body height a ZeroDivisionError, a short keypoint list an IndexError). So a character picture
  with no body the pose model finds (a cartoon, a face crop, a test pattern) may stop the preprocess with an engine
  error.
- No SAM2 load in this mode (`sam2_checkpoint_path` is None without `--replace_flag`). The preprocess writes
  `src_pose.mp4`, `src_face.mp4`, `src_ref.png` only; `wan/animate.py` reads only those three (background and mask
  stay zero).
- `FluxKontextPipeline` is imported at the top of `process_pipepline.py` in both modes, so the image needs nothing new.

What was written:

- `engines_animate.py`: one class `WanAnimate(replace)`, two engines: `wan22-animate-14b/replace` (unchanged command
  lines) and `wan22-animate-14b/animate`. Same inputs: `video_url` (the reference clip), `image_url` (the character),
  optional `short_edge` (480 or 720), `duration` (1 to 10 s), `seed`. The source sound goes back on, as in replace
  (UNVERIFIED: that the render has the clip's length). The output frame size: UNVERIFIED (the preprocess resizes by
  area; which shape, the clip's or the picture's, is not read).
- Row `wan22-animate-14b-motion-self`, kind `motion`, same `base` (one service runs both engines),
  `unverified = true`. CLI: `scriptvox generate --model wan22-animate-14b-motion-self --video <reference clip>
  --image <character> (--generated | --own | --consent <file>) --json`; MCP: `scriptvox_generate` with `model`,
  `video`, `image` and the same consent fields. `scriptvox providers --kind motion` lists it.
- The `swap` plumbing is shared through `Generator::takes_character()` (swap or motion): the same body
  `{video_url, image_url}`, the same need for `--video` and `--image` (exit 2 without), the same consent through
  `faces::consent_of` (exit 10, `needs_input` field `consent`, before any network and in `--plan`), the same
  `consent` in the plan and the result, the same test pattern in `providers test`. The consent is for the face of
  `--image`, which is the face in the result; the person filmed in `--video` gives only the motion and is not asked
  (owner's call, as for swap).
- Tests: Rust `swap_and_motion_rows_send_the_clip_and_the_picture` (generators.rs) and
  `a_motion_row_asks_whose_face_before_any_call_and_records_it` (tests/generate.rs, stub queue, same body as the
  swap test); Python `animate_motion` in `services/gen/test_engines.py` (the `motion` body is valid, the animate
  command lines have `--retarget_flag` and no `--replace_flag`, `--use_flux`, `--use_relighting_lora`).

Job plan for animate mode: the same weights artifact as step 1 below (SAM2 is not loaded but stays in the artifact
for replace). The same Dockerfile, no new package. The image `rawivox-gen-animate:20261204a` was built before the
animate engine existed, so its `/app/engines_animate.py` has only `/replace`: rebuild from the same Dockerfile with a
new tag (for example `build_image.sh animate 20261204b`; only the `COPY server.py engines_h3.py engines_animate.py`
layer changes). Then the same Job shape as step 3, one job per mode, and the same measures as step 4. Pass for
animate: the character of the picture (face, clothes, scene) in every frame, its body follows the clip's motion and
timing, read by eye; under 10 min for 5 s at 480. Also try: one clip whose first frame is not a front pose (is FLUX
needed?), and one picture with no full body (a face crop or a cartoon), to see if retarget crashes.
Option with no build, UNVERIFIED: the proof Job mounts the new `engines_animate.py` (a ConfigMap) over
`/app/engines_animate.py` and keeps `20261204a`.

## Run plan: one GPU Job on a GPU cluster (not done)

1. Weights relay on a lab server (internet), one artifact, about 58 GB (pose2d total not fully read):

   ```sh
   SIZE=70 NOWAIT=1 PATTERNS="['*.json','diffusion_pytorch_model-*.safetensors','Wan2.1_VAE.pth','models_t5_umt5-xxl-enc-bf16.pth','models_clip_open-clip-xlm-roberta-large-vit-huge-14.pth','relighting_lora.ckpt','google/umt5-xxl/*','xlm-roberta-large/*.model','xlm-roberta-large/tokenizer.json','process_checkpoint/det/*','process_checkpoint/pose2d/*','process_checkpoint/sam2/sam2_hiera_large.pt']" \
     services/gen/deploy/push_weights.sh Wan-AI/Wan2.2-Animate-14B wan22-animate-14b
   ```

   The default `PATTERNS` would skip the `.pth`, `.onnx`, `.pt`, `.ckpt` and `onnx__MatMul_*` files. Left out on
   purpose: the xlm-roberta-large model weights (9 GB, only its tokenizer is used), the second copy of the LoRA
   (`relighting_lora/`, 2.9 GB) and three unused SAM2 sizes. The revision seen on 4 Dec 2026 is `cb93a22`; `push_weights.sh` takes no revision, so record the hash of
   what it pulled (or add a revision argument first).
   UNVERIFIED: that the CLIP tokenizer loads from those files alone.
2. Image: `build_image.sh animate <tag>` on a lab server (kaniko) pushes `rawivox-gen-animate:<tag>`; its context also
   holds `engines_h3.py`. `20261204a` is built (replace only); the animate engine needs a new tag (section above).
3. Job (a k8s Job, one delete removes it): one H100, memory request 90Gi, limit 100Gi, `/dev/shm` 16 GB, init step
   pulls the artifact onto the node NVMe. Estimates to check: card 55 to 75 GB (34.5 GB DiT bf16, 11.4 GB T5, CLIP,
   VAE, activations at 832x480x77), host RAM 60 to 80 GB (`offload_model` is on for one GPU and moves the DiT to
   the CPU after sampling).
4. Measure, with `nvidia-smi` at 1 s and the job log: a 5 s clip at 480, then at 720; load, preprocess, render,
   peak card, peak host RAM. Also read which onnxruntime provider ran (a CPU fallback breaks the budget). Time estimate
   from a hosting guide's quote of Wan2.2 T2V-A14B on one H100 (5.4 min at 480p; its steps and CFG are not stated
   there, 40 steps with CFG assumed): two segments of 20 steps without CFG, about 3 min render, plus 1 to 2 min preprocess and 2 min
   load: about 6 to 7 min at 480; 720 likely over 10 min.
5. Pass: the person is the character in every frame read by eye, background and camera unchanged, sound kept,
   under 10 min. Then a private row in `deploy/private-rows.toml` and the famous.py rows (owner's call).

## Not done

- No weights, no run; every number above the "read" ones is an estimate.
- Consent for the filmed person in `--video` is not asked (see above). The consent is not in the plan id: a rerun with
  another flag resumes the same run and reports the new kind. On a row that is not a swap or motion row the three
  flags are ignored.
- No deploy yaml (`deploy/gpu-animate.yaml`), no `make` or brief step that uses either row, no MCP tool beyond
  `generate`.
- Animate mode: no FLUX retarget (weights not in the artifact; licence data of FLUX.1-Kontext-dev not read), no
  prompt (the animate-14B call in generate.py passes none), no image with the animate engine yet, no run.
- `providers test wan22-animate-14b-self` and `providers test wan22-animate-14b-motion-self` send a test pattern with
  no person: expect an engine error, not a clip.
- More than one person in the clip: the preprocess tracks one; not tested.
