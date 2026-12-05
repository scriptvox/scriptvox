# Face restore: `scriptvox face restore` (3 Dec 2026)

Gap: OpenMontage row "Upscale, background, face restore, LUT, denoise" was partial, "all but face restore" (also
MILESTONE-PARITY P11.2). Own design and own code; no code of GFPGAN, facexlib or FaceFusion was copied.

## What a user or an agent does

```
scriptvox setup face-restore --dry-run        # 2 files: YuNet (0.2 MB, MIT) and GFPGAN 1.4 (340 MB, Apache-2.0)
scriptvox setup face-restore                  # once; the Python packages of the faces plugin come on top (about 120 MB)
scriptvox face restore photo.jpg --json       # scriptvox-out/photo-restored.png
scriptvox face restore clip.mp4 --strength 0.6 --out sharp.mp4
```

MCP: the `scriptvox_face` tool, `{"subcommand": "restore", "args": ["photo.jpg", "--strength", "0.5"]}`. The same
tool refuses `face swap` ("ask the person to run `scriptvox face swap` in a terminal"): whose face goes in (`--own`,
`--consent`) is the person's statement, and an agent could say it by itself. Local only: no network, not paid.

## How it works

| Part | What |
|---|---|
| Part | `setup face-restore`: the pins `faces-yunet` and `faces-gfpgan` into the faces plugin folder. It needs none of the swap models, and `setup faces` does not need it. Editing the plugin moved its folder hash, so a machine with the swap part runs `setup faces` once more |
| Plugin | `plugins/faces`, mode `--restore`, its own process, CPU only (`CUDA_VISIBLE_DEVICES=""`, the CPU provider), 2 threads (`SCRIPTVOX_FACES_THREADS`). Raw bgr24 frames in on stdin, the same frames out; FFmpeg decodes and encodes, no frame on disk |
| Steps | YuNet finds the faces and 5 points. Each face (the 8 largest a frame) is put on the FFHQ 512 px five-point layout of the GFPGAN paper by a similarity transform, goes through the model (RGB, -1 to 1), and goes back with a soft mask (the square less its edge, eroded and blurred by the face size), the same paste as `face swap` |
| Too large | A face whose eyes are further apart than in the 512 px layout would come back softer: it stays as it was and counts in `faces_too_large`. When no face is restored, exit 3 (`SVX_GATE_FAILED`) and no file is left |
| Strength | `--strength 0` to `1` (default 1): the model face mixed with the input face before the paste. Lower keeps more of the input |
| Limits | Clip up to 300 frames (about 10 minutes at 2 s a frame). Over that, exit 2 before any work with the frame count, the minutes and the fix (cut first). The envelope has `estimate_s` and `seconds` |
| Label | A clip gets the MP4 `description` tag "Faces restored with ScriptVox (GFPGAN 1.4). AI-altered: face detail is made by a model." The envelope has `ai_altered`, the two models with file, sha256 and licence, and always a warn finding `identity` |

## Pins and licences (data, never a gate)

| What | Where | sha256 | Licence |
|---|---|---|---|
| `gfpgan_1.4.onnx` (340,299,087 bytes) | huggingface.co/facefusion/models-3.0.0 at revision `728b9659bd9691bf32cbf7f61af478d94b7ba81e` | `accc4757b26bdb89b32b4d3500d4f79c9dff97c1dd7c7104bf9dcb95e3311385` | Apache-2.0 (TencentARC/GFPGAN LICENSE, read 3 Dec 2026; it lists StyleGAN2 code under the NVIDIA licence and DFDNet code under CC BY-NC-SA 4.0). The ONNX export is FaceFusion's; that repository names no licence |
| `face_detection_yunet_2023mar.onnx` | the existing `faces-yunet` pin | `8f2383e4...` | MIT |

Paper: X. Wang, Y. Li, H. Zhang, Y. Shan, "Towards Real-World Blind Face Restoration with Generative Facial Prior",
CVPR 2021. The ONNX file is the plain graph (one input, one output, 1x3x512x512), so no pickle is loaded. Other
models looked at, same mirror: CodeFormer (377 MB, S-Lab licence, non-commercial), GPEN-BFR 256 and 512 (76 and 284
MB, the GPEN repository says academic and non-commercial use), RestoreFormer++ (294 MB). GFPGAN 1.4 was taken for
its fit and common use; the licence rule is not why.

## Real runs, 3 Dec 2026, on a face that the tool made

Owner rule (`MILESTONE-RIVALS.md`): face rows are tested only with a face that the tool made, never a picture of a
real person. A first proof on a public domain portrait of a real person and a real talking clip was taken out and
done again here. Worktree build, a scratch data folder, the system FFmpeg 9.0.1 (`--use-system`), `nice -n 19`,
2 CPU threads, CPU only, a busy machine.

- `setup face-restore`: 35 s in a new data folder.
- The face: `scriptvox generate --kind image --model flux2-klein-4b-local --aspect 1:1 --seed 7` (FLUX.2 klein 4B on
  the CPU, 512x512 through `SCRIPTVOX_SD_ARGS="-W 512 -H 512 -t 4 --vae-tiling"`, 560 s), a made-up woman, head and
  shoulders, frontal (prompt in `PROVENANCE.tsv`). Clean copy `fixtures/photos/made-face-clean.jpg`.
- Picture (`fixtures/photos/made-face-degraded.jpg`, 512x512: the face with `gblur` 1.2, 4 times smaller with
  `area`, bicubic back, JPEG q 12): 5.3 s with the model load, 1 face. At `--strength 0.6`: 3.9 s.
- Clip: a slow push-in of the same face (zoom 1 to 1.25 over 90 frames, 512x512, 30 fps), each frame made soft the
  same way, H.264. 90 of 90 frames with a face, none too large (`frames_with_face`, `faces_too_large`), 257 s and 189 s on
  two runs (2.9 and 2.1 s a frame on the busy machine); the `description` tag is there.
- The face at 1152x1152 (sharp, large): exit 3, "every face is larger than the model's 512 px crop".
- MCP: `tools/call scriptvox_face` restore with `--strength 0.5` wrote the picture; `tools/call` swap was refused with
  the text above.

### By eye, against the input and a plain sharpen

Face crops side by side at 2x (the clean face, the input, FFmpeg `unsharp=7:7:1.5` on the input, restore at 1,
restore at 0.6), and for the clip frames 0, 45 and 89 (clean push-in, soft input, restore).

| Input | Seen |
|---|---|
| Picture | Restore is clearly sharper: the iris and catch light of each eye, single brow hairs, the nose edge, the line of the lips, hair at the temples. The sharpen only makes the JPEG blocks stand out. **Identity: the same woman, but changed in detail:** the mole on her left cheek is gone (it is faint in the input), the skin is smoother and younger, the eyes look larger with a darker lash line, as if made up. At 0.6 it is softer and nearer the input. PSNR of the face to the clean face: input 32.5 dB, sharpen 27.7, restore 28.2, restore at 0.6 29.0: the model lowers fidelity to the clean face; the gain is to the eye only |
| Clip, frames 0, 45, 89 | Each restored frame is sharp and reads as the same woman through the push-in; the mole is gone in all of them, as on the still. The mean change from frame to frame in the face box is 1.16 (clean push-in 1.56, soft input 0.87): no flicker added beyond the motion. PSNR of the face to the clean push-in: input 32.5 dB, restore 32.6 |

So: use it on small or soft faces, not on a sharp one; check a frame against the input, because small marks (a
mole, freckles) can go and the face can look retouched; lower `--strength` keeps more of the input face.

## Tests

- `tests/faces.rs` `face_restore_needs_its_part_checks_its_input_and_names_the_model` (stub plugin, no model): no part
  is exit 10 with an `install` item; the dry run lists `gfpgan_1.4.onnx`, its size and Apache-2.0 and no swap model;
  `--strength 1.5` is exit 2; a picture gives `method`, the model licence, the file and the `identity` finding; a clip
  over 300 frames is exit 2 with the minutes and writes nothing.
- `faces::tests` (the pins), `mcp::tests::face_restore_is_a_tool_and_face_swap_is_refused`, the tools list size test.

## Not done

- No temporal smoothing: each frame is restored alone. No flicker was seen on a 3 s push-in of a still face. A
  talking face (mouth and eyes moving), a turning head or a face that comes and goes was not tried on a made face:
  that needs a made talking clip (for example a free clip row from the made face).
- Faces far from frontal: YuNet and the 5 point layout are for faces that look near the camera.
- No GPU path and no faster model; 2 s a frame limits a call to 300 frames.
- `make` does not use it; it is a command of its own. `check` does not read the `description` tag of a restore.
- Not run on macOS or Windows. Nobody but the agent looked at the crops. One made face only, a woman with a plain
  background; a made face is already smooth, so drift of fine identity marks is easy to see but not measured (no
  face similarity score).
