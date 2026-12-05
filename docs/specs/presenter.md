# Presenter: a talking head from one picture (3 Dec 2026)

Gap: G051 (presenter from a photo) and the famous rows "Avatar and lip sync" and "no talking-head pipeline", and the
OpenArt rows "Lip sync from image and audio" and "Avatar video from photo or prompt". Before, ScriptVox had a lip
sync row that takes a video (LatentSync, a GPU service), and nothing that makes a person speak from one picture. Own
wrapper; the model's code runs unchanged in its own process.

## What a user or an agent does

```
scriptvox setup presenter --dry-run                  # the 5 files, sizes, revisions and licences
scriptvox setup presenter                            # about 1.2 GB of models and about 1 GB of packages, once
scriptvox presenter face.jpg --audio voice.wav --own --json         # scriptvox-out/face-presenter.mp4
scriptvox presenter face.jpg --audio voice.wav --consent ok.txt --out talk.mp4 --still
```

In a brief, a scene field: `"presenter": {"picture": "face.jpg", "consent": "own"}` (or `generated`, or the path of a
consent file). The face speaks the scene's own words in the video's voice, and the clip is the scene's picture. A
recipe uses it: `scriptvox recipes show talking-head`.

MCP: the tool `scriptvox_presenter` (fields `picture`, `audio`, `out`, `still`, `own`, `generated`, `consent`), and
`scriptvox_setup` with `what: presenter`. Local only: no network, no money flags.

## Whose face

The same rule as `face swap` (`face-swap.md`), in the same code (`faces::consent_of`): one of `--own`, `--generated`
(a picture of a run of this project) or `--consent <file>` (kept as its sha256), before any work. With none: exit 10,
`needs_input` kind `consent`. The tool does not judge the proof. Every result has the MP4 `description` tag "Talking
head made with ScriptVox from one picture. AI-made: the person did not say these words on camera." The envelope has
the consent record.

## What is there

| Part | What |
|---|---|
| Model | SadTalker (Zhang et al., CVPR 2023): from one picture and the audio, 3D face motion (expression, head pose, blinks), then a face renderer at 256 px, pasted back into the whole picture (`full` mode). 25 fps |
| Code | `OpenTalker/SadTalker` at commit `cd4c046`, the GitHub archive (70,561,077 bytes, sha256 `9c1aae35...`), unpacked by `setup` and run unchanged. Licence: Apache-2.0 (the LICENSE says "except for the third-party components listed below", but lists none; GitHub shows "Other") |
| Weights | `SadTalker_V0.0.2_256.safetensors` (725 MB, sha256 `c211f5d6...`) and `mapping_00109-model.pth.tar` (156 MB, `84a86424...`) from `vinthony/SadTalker-V002rc` at revision `df6f230` (card: MIT). Face finder `detection_Resnet50_Final.pth` (109 MB, `6d1de9c2...`, RetinaFace from Pytorch_Retinaface, MIT) and landmarks `alignment_WFLW_4HG.pth` (194 MB, `bbfd1373...`, AdaptiveWingLoss, Apache-2.0) from facexlib's release v0.1.0. All 5 are pins in `toolchain.lock`, checked by sha256 on download |
| Pickles | The mapping net and the two face files are pickles. SadTalker and facexlib call `torch.load` with no `weights_only`, and torch 2.9 then takes `weights_only=True`, which refuses code in a file: all three load that way (seen in the real runs). They are also the pinned files, checked by sha256. The main model is a safetensors file |
| Plugin | `plugins/presenter` (Apache-2.0, own code, about 60 lines): its own process, `CUDA_VISIBLE_DEVICES=""`, half the cores and at most 4 threads (`SCRIPTVOX_PRESENTER_THREADS` to change). Two shims, both in the wrapper: an empty `gfpgan` module (the optional face enhancer is never used, so its package is not installed), and the face fit's shift made a plain vector (NumPy 1.24 and later refuse the ragged array the code builds) |
| Paths | SadTalker puts the picture, voice and result paths into shell commands (`os.system` in `src/utils/videoio.py`). The wrapper never gives it a path of the user: FFmpeg (no shell) writes `face.png` and `voice.wav` into a new folder whose path has only letters, digits and `/ . _ -` (under the plugin folder, else the temp folder, else it stops), and the result comes back from there. Every plugin starts in its own folder with `PYTHONSAFEPATH=1`, so a `json.py` in the user's folder never loads (`provision::worker_command`, all plugins) |
| Packages | Python 3.12, torch 2.9.1 and torchvision 0.24.1 CPU wheels, NumPy 1.26.4, librosa 0.10.2, kornia 0.7.3, scikit-image 0.24.0, facexlib 0.3.0 and others: `plugins/presenter/uv.lock`, licences in `licenses/python-packages.tsv` (group `presenter`; soxr, a librosa part, is LGPL-2.1) |
| No hidden download | The face weights sit where facexlib looks (`gfpgan/weights` under the model folder), so nothing is fetched at run time |
| Limits | Exit 2 before any work: no consent kind given wrong, not a picture, over 2 megapixels, audio over 30 s, an `--out` with a scheme or a leading `-`, or not `.mp4`. No face found: exit 1 with the plugin's line |
| Time | Measured: about 4.3 to 4.8 s a frame on 4 threads at `nice 19` on a busy 12-core machine, and about 40 s to load. `metrics.estimate_s` and a line on stderr give the time before the work; `plan` gives it per scene |
| Output | H.264 at the picture's size (even), 25 fps, the audio as AAC (the command) or no sound (a `make` scene, whose voice is in the master) |

## In `make`

Before any voice is made: a presenter scene with `media`, `stock`, `open_image` or `generate` is exit 2; one with no
script, `tts: none` or `narration` is exit 2; the consent check; the picture check; with no part, exit 10 with an
`install` item (`plan` lists the step with its time and "needs `scriptvox setup presenter` first" instead).

After the voice: the scene's part of the voice (its cut, from the scene start to the next scene start) goes to the
model, padded with silence to the end of the shot's transition, so the mouth closes before the next scene. The clip
replaces the scene's picture; a `camera` move on the scene still applies. `explain` names each scene.

## Real runs (3 Dec 2026)

This machine: WSL, CPU only, 4 threads at `nice 19`, other agents' builds running (load 12 to 21). The face is one
the tool made, never a real person's (owner rule, `MILESTONE-RIVALS.md`): `generate --model flux2-klein-4b-local
--kind image --seed 7` (512x896, prompt "Head and shoulders portrait photo of a friendly middle-aged woman presenter
looking straight at the camera, neutral expression, mouth closed, soft studio light, plain blue-grey background,
sharp focus"), sha256 `0af1b4ed...`. It is in no commit; the tests use a fixture photo with a stub plugin.

| Run | Result |
|---|---|
| `setup presenter` | 5 pins, sha256 good, about 1.25 GB of models; the env from the uv cache in about 2 min on a rerun |
| `make --local-only` of `talking-head` (scenes 1 and 3 presenter, `consent: generated`; kokoro-rust af_heart) | ok, $0, 12.6 s, 3 shots, all 11 gates pass, render 1078 s. Scene 1: 132 frames (5.3 s), scene 3: 76 frames |
| Lip sync, by eye | Mouth crops of scene 1 at the voice's pauses (0.1, 3.0, 4.8 s, from `silencedetect` on the scene's cut) are closed; at words (0.9, 1.3, 3.9 s) open with teeth. `snapshot --sheet 9`: the head turns a little and blinks; the face is softer than the picture (256 px). Mouth shapes are generic: no clear m, b, p closure. Nobody listened with the picture |
| `presenter 'a$(touch pwned).png' --audio 'v`touch pwned2`;.wav' --out 'o$(touch pwned3).mp4' --generated`, with `json.py`, `numpy.py`, `torch.py` planted in the folder | ok, 40 frames in 273 s (estimate 220). No `pwned` file anywhere, no planted module ran, no work folder left |
| MCP `tools/call scriptvox_presenter` (`generated: true`) | ok, 40 frames in 183 s, the same envelope |

## Tests

- `presenter::tests` (the 5 pins, the model paths, the estimate).
- `tests/presenter.rs`, a stub plugin, no model, no network: no consent is exit 10 `consent`; `--own` with no part is
  exit 10 `install`; audio over 30 s, a clip as the picture, and an `--out` address are exit 2; a stub run gives the
  envelope with the frames, the estimate and the consent, an MP4 with video and audio and the label, and no work
  folder left; `make` refuses `presenter` with `media`, a missing consent file, and asks for the part. A picture named
  `a$(touch pwned).png` and a voice named ``v`touch pwned2`;.wav`` go through the wrapper's staging and SadTalker's
  own mux command: a clip, and no `pwned` file (the same command on the raw names does make one, so the test bites).
- `tests/recipes.rs` with the 14th recipe; `mcp::tests` (the tool list under its cap); the licence rows.

## Not done

- One model, 256 px faces: the face is softer than the picture around it. The 512 px model of the same repo and a
  face restore step (GFPGAN) are not wired.
- No GPU path: every run is on the CPU.
- No `check` finding for the label (face swap has `face_changed`); the label is in the MP4 tag of `presenter` only,
  and `make` does not carry it to the final video.
- Talking head from a prompt (no picture): first make the picture with an image row, then `--generated`.
- A person only, facing the camera: a profile, a cartoon with no human face, or two faces are not handled.
