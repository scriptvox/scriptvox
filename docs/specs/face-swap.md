# Face swap (MILESTONE-PARITY P11.1 and P11.5, 19 Nov 2026)

`scriptvox face swap <video|picture> --face <picture>` puts the face of one picture on the largest face of a video
(up to 60 s) or a picture. It runs on this machine's CPU, in a separate plugin process. It is an opt-in part:
`scriptvox setup faces` (about 730 MB, once).

## Models, and why these

No face swap model that we found has weights that are free for business use. Every swapper takes its identity vector from
an InsightFace ArcFace model, and InsightFace releases its models "for non-commercial research purposes only"
(InsightFace README). Checked 18 Nov from the licence files and model cards:

| Part | Model | Weights licence | Size |
|---|---|---|---|
| Find the face and 5 points | YuNet 2023mar (OpenCV model zoo) | MIT | 0.2 MB |
| Identity | ArcFace w600k_r50 (InsightFace) | non-commercial research | 174 MB |
| Swap | inswapper_128 (InsightFace) | non-commercial research | 555 MB |

- **Not used:**
  - SimSwap (CC BY-NC 4.0) and BlendSwap (CC BY-NC-SA 4.0) are non-commercial.
  - UniFace has no licence.
  - HyperSwap is "ResearchRAIL", also non-commercial.
  - GHOST's generator is Apache-2.0, but it needs an InsightFace identity.
- **Code not copied:** roop, Deep-Live-Cam and ReSwapper are AGPL. DeepFaceLive and parts of FaceFusion are GPL. The
  plugin is our own code, following the published method of the models.
- **Weight files:** all three are ONNX. No pickle file is loaded.
- **Pins:** each file is pinned by revision and sha256 in `toolchain.lock`. ArcFace and inswapper come from FaceFusion's
  Hugging Face mirror at one revision.
- **YuNet source:** FaceFusion's own export of YuNet does not load in OpenCV, so YuNet comes from `opencv/face_detection_yunet`.
- **OpenCV version:** OpenCV 5.1 fails on YuNet (`cls_8` not found), so the plugin pins OpenCV 4.14.

## Safeguards, in code, with no flag to remove them

1. **Consent kind, before any work.** One of the three is required. With none, the answer is exit 10, `needs_input`
   kind `consent`, and nothing is read past the two file checks.
   - `--generated`: the face picture must be byte for byte a file beside a `<name>.job.json` in `.scriptvox/runs/*/`,
     that is, a picture that a model row made in this project. Any other picture is refused (exit 2).
   - `--own`: the user states that the face is their own.
   - `--consent <file>`: another person, with their consent. The file is kept as its sha256 only.
2. **Label.** A video result has the MP4 `description` tag "Face changed with ScriptVox (consent: <kind>). AI-altered:
   the face is not the face that was filmed." The tag is separate from the `comment` tag, which keeps the recipe. Every
   result also has `<out>.face.json`, which holds:
   - the consent kind and the hashes;
   - the input and output sha256;
   - the three models with their sha256 and licence;
   - `commercial_ok: false`.
3. **Check.** `scriptvox check <video>` gives the finding `face_changed` (warn) with the label text.
4. **Licence.** `setup faces` prints the licence before the download. Each result has `commercial_ok: false`.
5. **No live input.** The command takes a file only. There is no camera, stream or call input. This is a decision of
   the plan, not a missing feature.

## How it runs

The frames never touch the disk, and at most two FFmpeg processes run:

1. The first FFmpeg decodes the input to raw BGR frames.
2. The plugin (`plugins/faces`, onnxruntime and OpenCV on the CPU) changes each frame.
3. The second FFmpeg encodes H.264 with the input's sound.

In each frame, the largest face takes the identity of the largest face in `--face`. A frame with no face is left as it
was, and the result gives a `face_found` warning with the count. The result is written to `<out>.part.mp4` first, and
a failed run leaves no file.

## Measured, 19 Nov 2026 (this workstation, CPU, nice 19)

| Input | Frames | Time |
|---|---|---|
| A still, 768x1344 | 1 | 4 s, with model load |
| A generated clip, 5 s, 24 fps | 121 | 78.5 s (0.65 s a frame) |

- The swap was checked by eye on a still, with an invented face from a generated character picture. The identity
  changes, and the edge blends in.
- The face is softer than the frame around it, because inswapper works at 128 px. Face restore is P11.2.

## Not yet (P11.2 to P11.4)

- Face restore: done 3 Dec 2026 as `face restore` (GFPGAN 1.4, `face-restore.md`).
- Retouch, age and reshape.
- A scene field `face` in `make`. When that lands, `export` puts "face changed" in the credits of the run. A face swap
  result is not a run today, so its record and tag are the label.
- `make` and `edit` re-encode, and they do not keep the `description` tag of an input today. The `.face.json` record
  stays beside the swap result.
