# Picture upscale and format export: `scriptvox upscale` (3 Dec 2026)

Gap: OpenArt row "Image upscale and format export". ScriptVox could make a clip larger (`edit --enhance`, SeedVR2 on a GPU row, `upscale.md`) but had no command for one picture. Own design; no code of another tool was read.

## What a user or an agent does

```
scriptvox upscale photo.jpg                                  # 4x, png, scriptvox-out/photo-x4.png
scriptvox upscale photo.jpg --scale 2 --format webp --quality 85
scriptvox upscale card.png --scale 1 --out card.jpg          # only the format
scriptvox upscale photo.jpg --lanczos                        # FFmpeg Lanczos even with the model installed
scriptvox setup upscale-image                                # the model part, once (--dry-run lists the file)
```

MCP: the tool `scriptvox_upscale` with the same fields (`image`, `scale`, `format`, `quality`, `out`, `lanczos`). Local only: not paid, no network, may replace `--out`.

## How it works

| Part | What |
|---|---|
| Method | With the part installed and `--scale` 2 or 4: Real-ESRGAN x4plus on the CPU. Else FFmpeg `scale` with `lanczos+accurate_rnd+full_chroma_int`. `--scale 1`: no scaling, only the format. The result has `method`: `real-esrgan-x4plus`, `lanczos` or `none` |
| No part | Lanczos, exit 0, with a `warn` finding `upscale_model` and the fix `scriptvox setup upscale-image`; `next` has the dry run. An agent sees which method ran and can install the part |
| 2x | The model gives 4x; FFmpeg scales that to 2x with Lanczos (one pin, not two models). A `pass` finding says so |
| Formats | png (`rgb24`, or `rgba` with alpha), jpg (`mjpeg`, `yuvj444p`, quality 100 is `-q:v 2`, 1 is 31), webp (`libwebp -quality`, `yuva420p` with alpha). Default: the `--out` extension, else png. An `--out` extension that differs from `--format` is exit 2 |
| Alpha | The model sees RGB only. The source alpha is scaled with Lanczos beside it and merged again (`alphamerge`). jpg has no alpha: `alpha` says `dropped (jpg has none)` |
| Limits | Exit 2 before any work: not a picture (a clip is pointed to `edit --enhance`), `--scale` not 1, 2 or 4, `--quality` not 1 to 100, `--out` is the input, an `--out` that cannot be written (its folder is made and an empty `<out>.part` is made and deleted first, 4 Dec 2026), a result side over 16384, and with the model an input over 1 megapixel (about 6 minutes on 2 threads; the fix says crop first or `--lanczos`) |
| Plugin | `plugins/upscale` (Apache-2.0), its own process, `CUDA_VISIBLE_DEVICES=""`, half the cores (`SCRIPTVOX_UPSCALE_THREADS` to change). rgb24 in on stdin, 4x rgb24 out on stdout, the last stderr line JSON (`tiles`, `seconds`). Tiles of 256 px with a 16 px margin that is cut off again, so memory stays bounded and no seam shows. torch 2.9.1 CPU wheels and numpy 2.5.5, about 780 MB on disk once |
| Network | RRDBNet as the ESRGAN paper describes it (Wang et al. 2018: 23 blocks of 3 dense blocks, residual scale 0.2, two nearest 2x steps), written by us with the layer names of the published weights, loaded with `strict=True` |
| Half files | The result is written to `<out>.part` and renamed; a failure deletes the part |
| Output path | FFmpeg gets the output as `file:<absolute path>`, so never an address or an option; the inputs go through `media_gate` (file protocol only). An `--out` with a scheme (`http://`, `tcp:`, `pipe:`) or a leading `-` is exit 2 before any work (a one letter drive such as `C:` is allowed) |

## Pins

| What | Where | sha256 | Licence |
|---|---|---|---|
| `RealESRGAN_x4plus.pth` (67,040,989 bytes) | github.com/xinntao/Real-ESRGAN, release v0.1.0 (tag commit `4c05b20`) | `4fa0d38905f75ac06eb49a7951b426670021be3018265fd191d2125df9d682f1` | BSD-3-Clause (the repository's LICENSE, read 3 Dec 2026) |

Row `upscale-realesrgan-x4plus` in `toolchain.lock`, installed by `provision::install` (sha256 checked, a bad file deleted). The file is a pickle: the plugin reads it with `torch.load(..., weights_only=True)`, which refuses code in it. Packages: `plugins/upscale/uv.lock`, licences in `licenses/python-packages.tsv` (group `upscale`).

## Real runs, 3 Dec 2026

Worktree build, an empty data folder (`SCRIPTVOX_DATA` in a scratch folder), the pinned FFmpeg, 2 CPU threads, `nice 19`.

- No part: `upscale` on both small pictures, `method: lanczos`, the `upscale_model` warning, 0.1 s each.
- `setup upscale-image --dry-run`: one row, the address, 67,040,989 bytes, BSD-3-Clause. `setup upscale-image`: 30 s (67 MB, and the packages from the uv cache).
- Model, 4x: a 160x160 photo to 640x640 in 9.1 s (1 tile, with the model load); a 135x240 card to 540x960 in 8.9 s; a 120x90 fractal to 480x360. Earlier, the plugin alone: 256x256 in 19.2 s, 512x512 (4 tiles) in 92.4 s.
- Model, other formats: 2x webp quality 85 (320x320, 7.3 s, the 2x finding), jpg quality 80 (540x960, mjpeg). A 96x96 png with alpha 255, 128 and 0 rings: 384x384, `alpha: kept`, the same three alpha values at the same places.
- Two tiles: a 300x200 photo crop to 1200x800 in 26.0 s, `model.tiles` 2. A crop across the tile edge (output x = 1024, suit edge and soil) read at 3x: no seam, no step in tone.
- 1 megapixel limit: a 1100x1000 picture with the model installed is exit 2, "Crop the part you need first, or give --lanczos"; the same with `--lanczos --scale 2 --format jpg` gives 2200x2000 in 0.1 s.
- MCP: `tools/list` has `scriptvox_upscale` (44 tools, 71,513 bytes, under the 72,000 cap); `tools/call` with `{"image": "small-card.png", "scale": 2, "format": "webp", "out": "mcp/card-x2.webp"}` gave `real-esrgan-x4plus`, 270x480.

### Model against Lanczos, by eye

The inputs are real pictures made 4 times smaller with `area` scaling, so the original is the reference. Crops were read side by side (original, Lanczos, model) at 2x zoom.

| Picture | Source | Seen | PSNR to the original, Lanczos / model |
|---|---|---|---|
| Photo, 160x160 | "Aldrin Apollo 11 original.jpg", NASA, public domain (Wikimedia Commons, 1280x1288, sha256 `097b7683...`, not kept in the repo), a 640x640 crop | Model clearly sharper on the subject: suit edges, gloves, boots, the red valve and the flag are crisp where Lanczos is soft. It does not bring back lost detail: the camera reticle crosses and the small screws are gone, and the soil and pebbles become a smooth, painted surface | 25.2 / 24.2 dB |
| Card, 135x240 | `fixtures/golden/cards/quote-en.png` (ours), 4x smaller | Model worse for small text: edges crisp, but letters change ("Plans are" reads "Plons orc", "A saying" becomes marks). Lanczos is soft and still readable | 26.9 / 27.8 dB |
| Fractal, 120x90 | `fixtures/media/02-fractal.jpg` (FFmpeg mandelbrot, CC0), 4x smaller | Mixed: crisp shapes, but light rims along the edges and invented patterns where the original has fine detail | 23.4 / 21.7 dB |

So: on a photo the model is clearly better to the eye; on small text it is worse (it invents letter shapes); on a drawn picture it is sharper but not more faithful. PSNR does not favour it anywhere but the card, as expected of a GAN model. An agent that upscales text, a logo or a chart should give `--lanczos` or render the card again at the size it needs.

## Tests

- `upscale_image::tests::formats_and_quality_map_to_encoder_flags` (the jpg and webp quality flags, the alpha pixel formats, the pin row).
- `tests/upscale_image.rs`, no model and no network: Lanczos at 4x (png, 256x192 from 64x48, the warning), 2x jpg (128x96, mjpeg), 1x webp (`method: none`, no warning), alpha kept in png (`rgba`) and webp, dropped in jpg; 6 usage errors are exit 2 with a fix and write nothing; `--out http://127.0.0.1:1/x.png` and `--out -y` are exit 2 and make no file or folder; a clip is exit 2 and points to `--enhance`; the dry run of `setup upscale-image` lists the address, the size and BSD-3-Clause and fetches nothing.
- `python/tests/test_upscale_plugin.py`: the tiles cover every pixel once, with margins inside the picture.
- `mcp::tests` with the new tool (size cap), `licenses::tests::every_locked_python_package_has_a_licence_row` with the plugin's lock.

## Not done

- No smaller or faster model (for example the compact Real-ESRGAN models) and no anime or text model: one pin.
- No face restore (a separate OpenArt row).
- Over 1 megapixel in, the model refuses; there is no "Lanczos then model" or a GPU path.
- Not run on macOS or Windows; only Linux x86-64.
- `make` does not use it for still pictures in a video; it is a command of its own.
- Nobody but the agent looked at the crops.
