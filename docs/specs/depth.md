# Depth maps, depth layers and depth camera moves (3 Dec 2026)

Before: no depth. OpenArt rows "Depth map from image or video" and "Extract layers from one image" were missing, and
the `dolly_zoom` and `parallax` camera moves were flat two-layer splits (`motion-recipes.md`). Own design; no code of
another tool was read.

## What a user or an agent does

```
scriptvox setup depth --dry-run             # the model file, its size, revision and licence
scriptvox setup depth                       # about 100 MB of model and 300 MB of Python packages on disk, once
scriptvox depth photo.jpg --json            # scriptvox-out/depth/photo.depth.png, 16 bit, white is near
scriptvox depth photo.jpg --layers 3        # also photo.layer0.png to photo.layer2.png and photo.layers.json
scriptvox depth clip.mp4 --out d            # d/clip.depth.mp4, one gray frame per frame (clips up to 20 s)
```

In a brief, scene `camera: "dolly_zoom"`, `"parallax"` or `"dolly_in"` (a 3D push in, 5 Dec) on a photo uses depth layers when the part is set up. A focus
works as on the other moves: `dolly_zoom@0.45,0.55`.

MCP: the `scriptvox_depth` tool (fields `input`, `layers`, `out`), and `scriptvox_setup` with `what: depth` (a dry run
first, then `yes` after the user agreed to the size). Real call over `scriptvox mcp` on 3 Dec: `{"input":
"alpine-ridge.jpg", "layers": 2, "out": "mcp-out"}` gave the depth PNG, 2 layers and the JSON list.

With no part, `depth` stops with exit 10 (`needs_input`, kind `install`, "Run `scriptvox setup depth`"). `--layers`
takes 2 to 8, and only a picture (a clip is exit 2 with the way to take one frame).

## What is there

| Part | What |
|---|---|
| Model | Depth Anything V2 Small, Apache-2.0 (only the Small model; Base and Large are CC BY-NC 4.0). The ONNX export of `onnx-community/depth-anything-v2-small` at revision `4472b7362082ad9968fee890ca0f1e5aca36b93d`, `onnx/model.onnx` (fp32), 99,060,839 bytes, sha256 `afb6a5c28f3b6bf1618c6e43f02073ef9dfdc70e937502d51603e57b0a1df10c`: the pin `depth-anything-v2-small` in `toolchain.lock`, checked on download |
| Setup | `setup depth`: the model through `provision::install` (sha256 checked, a bad file deleted), a hard link into `<data>/plugins/depth/<version>-<hash>/models/`, the plugin files written and prepared once (`uv sync --frozen`). Measured on disk in a fresh data folder: model 95 MB, packages 292 MB, Python 3.12 107 MB (shared with the other parts), uv's cache 727 MB |
| Plugin | `plugins/depth` (Apache-2.0, own code): ONNX Runtime 1.32.0, OpenCV 4.14.0.94 (headless), NumPy 2.5.5, the same versions as the faces part. Its own process, CPU only (`CUDA_VISIBLE_DEVICES=""`, the CPU provider), 2 threads |
| Model steps | Short side to 518 px (a multiple of 14), ImageNet mean and std, the output back to the picture size. The model gives relative inverse depth: larger is nearer. No metres |
| Depth PNG | "Nearness": cut at the 1st and 99th percentile, 0 far to 65535 near, 16 bit gray |
| Depth clip | Frames go down to at most 960 px wide (the model reads 518 px). The range runs over the clip (the 1st to 99th percentile, eased 10 percent a frame), so a thing keeps its shade from frame to frame. 8 bit gray in an MP4 |
| Layers | The nearness is cut into N bands by a 1D k-means started at the quantiles; each border then moves to the emptiest nearness within 0.08 of it, so it cuts through as few things as it can. Layer 0 is the far band, opaque, filled behind every nearer band (OpenCV Telea inpainting at 512 px, scaled back and softened): a clean plate. Layers 1 to N-1 hold their band only, with a soft alpha. `<name>.layers.json`: per layer the file, `near_from`, `near_to` (0 to 1) and `share` of the picture |
| Moves | `make`: a photo scene with `dolly_zoom`, `parallax` or `dolly_in`, when the part is ready, becomes a clip of the move (`depth-<scene>.mp4` in the run folder) at the video's size and rate, as long as the shot with its transition. The plugin fits the photo to the frame as the renderer does, cuts 3 layers and moves them with sub-pixel warps. `dolly_zoom`: the near layer keeps its size, the far one grows 25 percent and the middle one half that, around the focus (default: the middle of the near band, kept inside 0.3 to 0.7). `parallax`: every layer at 108 percent, near and far slide 3 percent of the width opposite ways, the near one pushes in 4 percent. `dolly_in` (5 Dec, the depth push in): the camera walks in, every layer grows, the far one 5 percent, the near one 20 percent, the middle one between, around the focus; with no depth part, or on a clip, it is the flat `push_in` zoom (12 percent) with the `depth_move` note, and a plain `push_in` is never a depth move (a brief without the part gets no new finding). The layer sizes are checked with no model by `plugins/depth/check_depth.py`; the stub plugin test (`tests/depth.rs`) checks that `make` uses the depth clip for `dolly_in` and not for `push_in`, and the flat note without the part. Read by eye on the stand-in scene of `check_depth.py` (first and last frame): the near object grows clearly more than the ridge behind it. Not run with the real depth model. `explain` names each scene and what it used |
| Turn (4 Dec) | `--turn DEG` of the plugin, used by `edit-image --angle from_left` and `from_right` (`edit-image.md`). The camera walks up to DEG degrees around the subject (the median nearness of the middle half, at distance 1), a 55 degree lens, and steps down by 5 degrees while the gaps pass a fifth of the picture, never under 25 (5 Dec). The depth is relative, so its scale is set: at 25 degrees the largest parallax against the subject is 18 percent of the width (the 4 Dec shape); a larger turn moves near things farther. The picture is zoomed 1.12 to cut the new border. At a depth step (over 4 px of parallax within 9 px, most of the change within 25 px) each pixel takes the near or the far depth around it, so the soft edges of the model throw no dots into the gaps and a thin object stays one piece. Each pixel splats as 4, nearest wins. A pixel on the far side of a step (more than 3 px of parallax below its 5x5 maximum) is dropped. Gaps over 5 px are the mask, grown 15 px only over pixels at the far depth around them; kept pieces under 40 px or 1 to 2 px wide join it. The pre-fill takes each row of a gap from its far side, mirrored. Writes `<stem>.turn.png` and `<stem>.turn-mask.png`, and the JSON line has `degrees` (reached), `asked`, `parallax` (measured, a share of the width) and `holes`. Checked with no model by `plugins/depth/check_depth.py` (`edit-image.md`, 5 Dec) |
| Fallback | On a clip, a gradient, or with no depth part, the flat split of `media::camera` stays, and `explain` says "flat two-layer split" with the reason. The count of motion recipes does not change: the names are the same |

## Real runs (3 Dec 2026, CPU, `nice -n 19`, scratch data folder)

- `setup depth --dry-run`, then `setup depth`: 99 MB, sha256 good, 27 s.
- `depth --layers 3` on two public domain photos (`fixtures/photos/`, rows in PROVENANCE.tsv):
  - forest trail (960x640): 2.9 s. Bands 0 to 0.36 (59 percent), 0.36 to 0.65 (20 percent), 0.65 to 1 (21 percent).
    Read by eye: the near tree trunk and ferns are white, the hikers mid gray, the far forest dark. The near layer
    holds the right trunk and the front ferns, the middle the left bank, the plate has the hikers and the far trees
    with a soft fill where the near parts were.
  - alpine ridge (960x640): 2.6 s. Bands 0 to 0.30 (67 percent), 0.30 to 0.51 (10 percent), 0.51 to 1 (23
    percent). The sky and far mountains are black, the slope goes from gray to white toward the camera; the layers
    are the near grass, a strip of the middle slope, and the plate.
- `depth` of a 4 s public domain clip (Little Applegate River, BLM, Wikimedia Commons, 854x480, 30 fps): 120 of 120
  frames in 196 s (about 1.6 s a frame at low priority). Frames 0, 60 and 119 read by eye: the rocks and water near
  the camera are white, the trees dark, the shade of the moss rock steady across the clip.
- `make --local-only`, `tts: none`, 1280x720: scene 1 the forest with `dolly_zoom`, scene 2 the ridge with
  `parallax`, 4 s each, `fade`. 17 s, all 6 gates pass, `explain` says "3 depth layers" for both. `snapshot --sheet
  9` and frames at the ends of each move read by eye: in the dolly zoom the right trunk keeps its size while the path
  and the hikers grow behind it; in the parallax the near grass and the far mountains slide opposite ways.
  Seen and fixed in the first run: a border at nearness 0.32 cut through the hikers, who then grew in two parts with
  a soft double; the border search (above) moved it to 0.36 and the hikers stay whole. The first parallax moved 4
  percent and showed a broad soft stripe of the plate on the slope; it is 3 percent now and the stripe is thinner.
- MCP: the call above. The tools list is about 71,100 bytes with the new tool, under its 72,000 cap.

Tests with no network (`tests/depth.rs`, a stub plugin): no part gives exit 10 with an `install` item; `--layers 9`
and `--layers` on a clip give exit 2; a picture gives the depth and layers in the envelope with the model's
licence; `make` with `dolly_zoom` on a photo uses `depth-1.mp4` when the part is there, and keeps the flat split
with the note when not. A unit test checks the pin and that only `dolly_zoom` and `parallax` have a depth form.

## Not done

- Depth moves on a clip (each frame would need its own layers and fill); a clip keeps the flat split.
- The plate is filled by inpainting: where a near layer moves off a smooth surface (a slope), a soft stripe can show.
  A model that fills the background would do better.
- `depth` takes no matte: the matte row of `edit --matte` (BiRefNet) could cut a subject layer more sharply than a
  depth band. Not needed for the two moves.
- Metric depth (metres) and normal maps: not in this model.
