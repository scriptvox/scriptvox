# services/gen: your own GPU service for the free `-self` rows

A small queue (`server.py`) that speaks the fal queue protocol, so `scriptvox` calls it like a hosted row. One job at a
time on one GPU by default (`WORKERS` below). Three images, each with its own engines:

| Image | Dockerfile | `ENGINES` | Rows it serves |
|---|---|---|---|
| video | `Dockerfile.video` | `video` | `wan22-ti2v-5b-self`, `fastwan22-self`, `flux2-klein-4b-self`, `acestep-xl-turbo-self`, `seedvr2-3b-self`, `birefnet-self`, `rife426-self` |
| audio | `Dockerfile.audio` | `audio` | `chatterbox-mtl-self` (voices `chatterbox-ar`, `chatterbox-en`), `whisper-large-v3-self`, `mmaudio-v2a-self`, `mmaudio-t2a-self`, `demucs-self` |
| lip sync | `Dockerfile.lipsync` | `lipsync` | `latentsync-16-self` |
| animate (built 20261204a, replace only; not run) | `Dockerfile.animate` | `animate` | `wan22-animate-14b-self` (kind `swap`) and `wan22-animate-14b-motion-self` (kind `motion`), `docs/specs/wan-animate-replace.md` |

## Card

Every image was run only on one NVIDIA H100 (94 GB). The peak card memory of each engine was not recorded, so a
smaller card is not known to work. Host memory given to each service: about 48 GB (video), 24 GB (audio and lip sync).
`/dev/shm` must be large: the deploy mounted a memory-backed volume; `--shm-size 16g` below is a starting value, not a measured one.

## Jobs at once (`WORKERS`)

`make` sends up to 4 clip jobs at once (G201; brief `parallel` sets 1 to 32), but the server runs one job at a time unless you opt in. `WORKERS=N`
(default 1) starts N worker threads that take jobs from the same queue. Only the `video` image allows it: a diffusers
pipeline keeps the state of a run (scheduler timesteps, step index) on itself, so two threads cannot share one, and each
worker loads its own copy of the model (and `PRELOAD` warms one copy per worker). The audio and lip sync engines share
one model between threads, so the server refuses `WORKERS` above 1 with them.

Card memory: N workers need N times the peak card memory of one job, plus the room for the engines that run in their
own process: SeedVR2 frees only its own worker's model while the other workers keep theirs, and the ACE-Step handler
frees none. Models load one at a time (a lock in `engines_video.resident`); the runs are parallel. The
server loads models lazily and cannot measure this at start, so you declare it: `WORKER_GB` is the peak of one job of
your largest model, as you measured it. At start, when a CUDA card is seen, the server checks
`WORKERS x WORKER_GB <= free card memory`; if it fails, or `WORKER_GB` is not set, it logs one line and exits 2:

```
2026-12-04T10:00:00.000Z refused: WORKERS=4: 4 x WORKER_GB 30 GB = 120 GB, the card has 93.1 GB free
```

Measured (a GPU cluster, one H100, 4 Dec 2026): one `fastwan22-ti2v-5b` job peaks at 57.4 GB of card memory (nvidia-smi, 1 s
samples, model load included). With `WORKER_GB=59`, `WORKERS=2` is refused (118 GB, 99.4 GB free), so on one H100 the
FastWan row runs one job at a time: 4 clips sent at once took 108 s, the first 32 s (with the load) and the next three
22 s each, one after the other. Clips at once need a second card with its own server: see "Two cards" below.

Two cards in one pod (a GPU cluster, HAMi `vgpu: 2`, 4 Dec 2026): `make` with `bases` sent 4 clips to two servers at the
same second, 2 to each, so the spread works. But both servers, started with `CUDA_VISIBLE_DEVICES=0` and `=1`, loaded on
card 0 (45 and 47 GB, then out of memory); card 1 stayed at 0 MiB in nvidia-smi, while a short torch probe with `=1` did
see card 1. Cause not found. Then one pod per card (two Jobs, `vgpu: 1` each, the same day): it works. Each server ran on its own card (two card
uuids), each made 2 of the 4 clips at the same time as the other, 57.4 GB on each card, and `make` took 67 s against
108 s on one card. The client reached the second pod through a loopback forward, because `SCRIPTVOX_FAL_BASE` takes
only loopback servers; a real setup gives each server its own `https://` base in `bases`.

`GET /healthz` shows `workers`. Each job log line says which worker ran it (`started on worker-1`).

Not measured: two copies on one card share its compute, so the gain is only the time one job leaves the card idle
(text encode, VAE decode, MP4 write) and is not known; measure the wall time of the same jobs with `WORKERS=1` and `2`
before you keep it. For more than one card, run one server per card (next part).

## Two cards

Run one video server per card, each with its own path, then give the row both (`bases`). `make` sends the clip jobs
(and the takes) at once and spreads them over the servers, round robin; a server that does not answer is skipped with a finding. Each
job keeps the URLs of its own server, so no proxy is needed (job records are kept per server).

```sh
for n in 0 1; do
  docker run -d --gpus "\"device=$n\"" --shm-size 16g -p 808$n:8080 \
    -v /srv/scriptvox/key:/key/value:ro -v /srv/scriptvox/models:/models -v /srv/scriptvox/out-gpu$n:/out \
    -e KEY_FILE=/key/value -e MODELS_DIR=/models -e OUT_DIR=/out \
    -e PREFIX=/gpu$n -e PUBLIC_BASE=https://gen.your.host/gpu$n scriptvox-gen-video
done
```

Route `/gpu0` to port 8080 and `/gpu1` to 8081 in your proxy. In `<config>/generators.toml`:

```toml
[[generator]]
name = "fastwan22-self"
bases = ["https://gen.your.host/gpu0", "https://gen.your.host/gpu1"]
hosts = ["gen.your.host"]
```

The same key goes to both servers. The plan line says `jobs at once spread over 2 servers`, and each entry of
`metrics.generate` names its `server` and `base`. The skip check is one TCP connect per host and port: behind one
proxy both paths answer while the proxy does, so a dead container there fails its job. Not measured on two real cards yet.

## Weights

The images hold no weights and run with `HF_HUB_OFFLINE=1`. Each engine reads `MODELS_DIR/<folder>`. Download each
folder once on a machine with internet. The deploy took the repo's main branch on the day in the table, with no
pinned revision: pin a commit (`revision=` in `snapshot_download`) when you download, and keep the hash.

Default files from a Hugging Face repo: `*.json`, `*.safetensors`, `*.model`, `tokenizer/*`.

| Folder | Source | Files | Licence (read on) |
|---|---|---|---|
| `wan22-ti2v-5b` | HF `Wan-AI/Wan2.2-TI2V-5B-Diffusers` | default | Apache-2.0 (2 Nov 2026) |
| `fastwan22-ti2v-5b` | HF `FastVideo/FastWan2.2-TI2V-5B-FullAttn-Diffusers` | default | Apache-2.0 (3 Nov 2026) |
| `flux2-klein-4b` | HF `black-forest-labs/FLUX.2-klein-4B` | default | Apache-2.0 (2 Nov 2026) |
| `acestep-xl-turbo` | HF `ACE-Step/acestep-v15-xl-turbo-diffusers` | default | MIT (2 Nov 2026) |
| `seedvr2-3b` | HF `numz/SeedVR2_comfyUI` (base model `ByteDance-Seed/SeedVR2-3B`) | `seedvr2_ema_3b_fp16.safetensors` and the VAE | Apache-2.0 (3 Nov 2026) |
| `birefnet` | HF `ZhengPeng7/BiRefNet` | all files (the model code comes with the weights) | MIT (3 Nov 2026) |
| (in the image) | `hzwer/Practical-RIFE` commit `bbfd2ea`, HF `hzwer/RIFE` `RIFEv4.26_0921.zip` | pinned by sha256 in `Dockerfile.video` | MIT (4 Nov 2026) |
| `chatterbox` | HF `ResembleAI/chatterbox` | all files | MIT (2 Nov 2026); output has an inaudible watermark |
| `faster-whisper-large-v3` | HF `Systran/faster-whisper-large-v3` | all files | MIT |
| `mmaudio` | HF `hkchengrex/MMAudio` plus its release files | `weights/mmaudio_large_44k_v2.pth`, `ext_weights/` (VAE, Synchformer), `hf/` (a Hugging Face cache with the CLIP DFN5B and BigVGAN v2 repos) | code MIT, **weights CC BY-NC 4.0** (3 Nov 2026) |
| `demucs` | `facebookresearch/demucs` release | `htdemucs.yaml`, `955717e8-8726e21a.th` | MIT (3 Nov 2026) |
| `latentsync-16` | HF `ByteDance/LatentSync-1.6` | all checkpoints | code Apache-2.0, weights OpenRAIL++ with use limits, InsightFace `buffalo_l` non-commercial research only (5 Nov 2026) |
| `wan22-animate-14b` | HF `Wan-AI/Wan2.2-Animate-14B` (DRAFT, not downloaded) | the list in `docs/specs/wan-animate-replace.md` | Apache-2.0; its preprocess YOLOv10m AGPL-3.0, ViTPose-H and SAM2 Apache-2.0 (4 Dec 2026) |

Each licence stays with its owner. `scriptvox providers` shows the terms of each row, and you decide.

## Run

Build each image on a machine with the room for it (the images are large):

```sh
docker build -f services/gen/Dockerfile.video -t scriptvox-gen-video services/gen
```

Put a random key in a file (the same value goes into `scriptvox keys set selfhost`), then run one image per GPU.
`PUBLIC_BASE` is the address `scriptvox` reaches, with the path prefix; `PREFIX` is that path.

```sh
docker run -d --gpus '"device=0"' --shm-size 16g -p 8080:8080 \
  -v /srv/scriptvox/key:/key/value:ro -v /srv/scriptvox/models:/models -v /srv/scriptvox/out:/out \
  -e KEY_FILE=/key/value -e MODELS_DIR=/models -e OUT_DIR=/out \
  -e PREFIX=/scriptvox-gen -e PUBLIC_BASE=https://gen.your.host/scriptvox-gen scriptvox-gen-video
docker run -d --gpus '"device=1"' --shm-size 16g -p 8081:8080 \
  -v /srv/scriptvox/key:/key/value:ro -v /srv/scriptvox/models:/models -v /srv/scriptvox/out-audio:/out \
  -e KEY_FILE=/key/value -e MODELS_DIR=/models -e OUT_DIR=/out \
  -e PREFIX=/scriptvox-audio -e PUBLIC_BASE=https://gen.your.host/scriptvox-audio scriptvox-gen-audio
docker run -d --gpus '"device=2"' --shm-size 16g -p 8082:8080 \
  -v /srv/scriptvox/key:/key/value:ro -v /srv/scriptvox/models:/models -v /srv/scriptvox/out-lipsync:/out \
  -e KEY_FILE=/key/value -e MODELS_DIR=/models -e OUT_DIR=/out \
  -e PREFIX=/scriptvox-lipsync -e PUBLIC_BASE=https://gen.your.host/scriptvox-lipsync scriptvox-gen-lipsync
```

Put HTTPS in front (a reverse proxy). `GET <PUBLIC_BASE>/healthz` lists the engines that loaded.

## Point scriptvox at it

The built-in rows use the placeholder host `gen.example.invalid`, and a run stops there with the deploy step. Copy the
row from `registry/generators.toml` into `<config>/generators.toml` (next to `keys.toml`) with the same name, and set
`base` and `hosts` to your host; a row with a known name replaces the built-in one. Then `scriptvox keys set selfhost`. If your proxy uses a private CA, put it at
`<config>/ca/selfhost.pem`. `scriptvox providers test <row>` makes the smallest call.

Not done: a `setup video-local` that runs the open video models on the user's own machine without this service.
