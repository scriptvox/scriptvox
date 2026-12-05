"""Video and image engines for scriptvox-gen (diffusers). Each worker thread keeps one model on the GPU; asking for
another frees it. A diffusers pipeline keeps the state of a run (scheduler timesteps, step index) on itself, so two
threads must never share one: with WORKERS=2 each worker loads its own copy."""

import os
import re
import threading
from pathlib import Path

from media_in import MAX_LONG_CLIP_PIXELS, URI, check_clip, check_uri, save_uri

MODELS = Path(os.environ.get("MODELS_DIR", "/models"))
AUDIO_URI = re.compile(r"^data:audio/[a-z0-9.+-]+;base64,(.+)$", re.DOTALL)
STEPS = int(os.environ.get("STEPS", "40"))
FPS = 24
# (width, height) per aspect; Wan 2.2 TI2V 5B is trained at 1280x704 (both sides divisible by 32).
WAN_SIZES = {"9:16": (704, 1280), "16:9": (1280, 704), "1:1": (960, 960)}
IMAGE_SIZES = {"9:16": (768, 1344), "16:9": (1344, 768), "1:1": (1024, 1024)}
NEGATIVE = (
    "blurry, low quality, distorted faces, extra limbs, warped hands, text, watermark, logo, subtitles, "
    "flicker, jitter, static frame, overexposed"
)

_local = threading.local()
# One load at a time: loaders may patch process-wide state while they run, and two loads at once double the host
# memory peak. Runs stay parallel.
_load_lock = threading.Lock()


def _loaded() -> dict:
    """The pipelines of the calling worker thread."""
    if not hasattr(_local, "d"):
        _local.d = {}
    return _local.d


def resident(name: str, load):
    """Keeps one pipeline on the GPU per worker thread."""
    held = _loaded()
    if name not in held:
        import torch

        held.clear()
        torch.cuda.empty_cache()
        with _load_lock:
            held[name] = load()
    return held[name]


def check_prompt(inp: dict, sizes: dict) -> str | None:
    if not isinstance(inp.get("prompt"), str) or not inp["prompt"].strip() or len(inp["prompt"]) > 4000:
        return "prompt must be text of 1 to 4000 characters"
    if inp.get("aspect_ratio", "9:16") not in sizes:
        return f"aspect_ratio must be one of {sorted(sizes)}"
    return None


class WanT2V:
    """Wan 2.2 TI2V 5B, text to video (Apache-2.0)."""

    folder = "wan22-ti2v-5b"

    def pipe(self):
        def load():
            import torch
            from diffusers import AutoencoderKLWan, WanPipeline

            path = MODELS / self.folder
            vae = AutoencoderKLWan.from_pretrained(path, subfolder="vae", torch_dtype=torch.float32)
            return WanPipeline.from_pretrained(path, vae=vae, torch_dtype=torch.bfloat16).to("cuda")

        return resident(self.folder, load)

    def warm(self):
        self.pipe()

    def validate(self, inp: dict) -> str | None:
        bad = check_prompt(inp, WAN_SIZES)
        if bad:
            return bad
        try:
            if not 1 <= float(inp.get("duration", 5)) <= 10:
                return "duration must be 1 to 10 seconds"
        except (TypeError, ValueError):
            return "duration must be a number of seconds"
        return None

    def run(self, inp: dict, out_base: Path):
        from diffusers.utils import export_to_video

        w, h = WAN_SIZES[inp.get("aspect_ratio", "9:16")]
        frames = 4 * max(1, round(float(inp.get("duration", 5)) * FPS / 4)) + 1  # Wan wants 4k+1 frames
        out = self.pipe()(
            prompt=inp["prompt"],
            negative_prompt=inp.get("negative_prompt", NEGATIVE),
            width=w,
            height=h,
            num_frames=frames,
            guidance_scale=float(inp.get("guidance_scale", 5.0)),
            num_inference_steps=STEPS,
        ).frames[0]
        part = out_base.with_suffix(".part.mp4")
        export_to_video(out, str(part), fps=FPS)
        final = out_base.with_suffix(".mp4")
        part.replace(final)
        return final, {"width": w, "height": h, "steps": STEPS}


def decode_image(uri: str):
    """A client picture, read only as PNG, JPEG or WebP after its first bytes say it is one."""
    import base64
    import io

    bad = check_uri(uri, "image")
    if bad:
        raise ValueError(f"image_url: {bad}")
    from PIL import Image

    raw = base64.b64decode(URI["image"].match(uri).group(2))
    return Image.open(io.BytesIO(raw), formats=("PNG", "JPEG", "WEBP")).convert("RGB")


def cover(img, w: int, h: int):
    """Scale to cover w x h and centre crop, so the first frame fills the clip with no bars."""
    s = max(w / img.width, h / img.height)
    img = img.resize((round(img.width * s), round(img.height * s)))
    left, top = (img.width - w) // 2, (img.height - h) // 2
    return img.crop((left, top, left + w, top + h))


class WanI2V(WanT2V):
    """Wan 2.2 TI2V 5B, image to video: the same weights, the image is the first frame (diffusers
    WanImageToVideoPipeline; the 5B checkpoint needs no CLIP image encoder)."""

    def pipe(self):
        def load():
            import torch
            from diffusers import AutoencoderKLWan, WanImageToVideoPipeline

            path = MODELS / self.folder
            vae = AutoencoderKLWan.from_pretrained(path, subfolder="vae", torch_dtype=torch.float32)
            return WanImageToVideoPipeline.from_pretrained(path, vae=vae, torch_dtype=torch.bfloat16).to("cuda")

        return resident(self.folder + "-i2v", load)

    def validate(self, inp: dict) -> str | None:
        bad = check_uri(inp.get("image_url"), "image")
        if bad:
            return f"image_url (the first frame): {bad}"
        return super().validate(inp)

    def run(self, inp: dict, out_base: Path):
        from diffusers.utils import export_to_video

        w, h = WAN_SIZES[inp.get("aspect_ratio", "9:16")]
        frames = 4 * max(1, round(float(inp.get("duration", 5)) * FPS / 4)) + 1
        out = self.pipe()(
            image=cover(decode_image(inp["image_url"]), w, h),
            prompt=inp["prompt"],
            negative_prompt=inp.get("negative_prompt", NEGATIVE),
            width=w,
            height=h,
            num_frames=frames,
            guidance_scale=float(inp.get("guidance_scale", 5.0)),
            num_inference_steps=STEPS,
        ).frames[0]
        part = out_base.with_suffix(".part.mp4")
        export_to_video(out, str(part), fps=FPS)
        final = out_base.with_suffix(".mp4")
        part.replace(final)
        return final, {"width": w, "height": h, "steps": STEPS}


def dmd_scheduler(base, steps=(1000, 757, 522)):
    """FastWan was distilled with DMD: at each of its few timesteps it predicts the clean latents, and the next step
    starts from those latents noised again to the next timestep (not an Euler step). Same interface as the flow
    matching scheduler the Wan pipelines call."""
    import torch
    from diffusers import FlowMatchEulerDiscreteScheduler

    class DMD(FlowMatchEulerDiscreteScheduler):
        def set_timesteps(self, num_inference_steps=None, device=None, **kw):
            self.timesteps = torch.tensor(steps, dtype=torch.float32, device=device)
            self.sigmas = torch.tensor([*(t / 1000 for t in steps), 0.0], dtype=torch.float32, device=device)
            self.num_inference_steps = len(steps)
            self._step_index = None
            self._begin_index = None

        def step(self, model_output, timestep, sample, return_dict=True, generator=None, **kw):
            t = float(timestep.flatten()[0]) if hasattr(timestep, "flatten") else float(timestep)
            i = min(range(len(steps)), key=lambda k: abs(steps[k] - t))
            x0 = sample.float() - (t / 1000) * model_output.float()
            nxt = steps[i + 1] / 1000 if i + 1 < len(steps) else 0.0
            if nxt > 0:
                noise = torch.randn(x0.shape, generator=generator, device=x0.device, dtype=x0.dtype)
                x0 = (1 - nxt) * x0 + nxt * noise
            out = x0.to(sample.dtype)
            return (out,) if not return_dict else type("Out", (), {"prev_sample": out})()

    return DMD.from_config(base.config)


class FastWanT2V(WanT2V):
    """FastWan 2.2 TI2V 5B (FastVideo, Apache-2.0): Wan 2.2 TI2V 5B distilled to 3 steps with DMD. Only the
    transformer differs; the text encoder and VAE come from the base model folder."""

    fast = "fastwan22-ti2v-5b"
    pipeline = "WanPipeline"

    def pipe(self):
        def load():
            import diffusers
            import torch
            from diffusers import AutoencoderKLWan, WanTransformer3DModel

            path = MODELS / self.folder
            vae = AutoencoderKLWan.from_pretrained(path, subfolder="vae", torch_dtype=torch.float32)
            tr = WanTransformer3DModel.from_pretrained(MODELS / self.fast, subfolder="transformer",
                                                       torch_dtype=torch.bfloat16)
            p = getattr(diffusers, self.pipeline).from_pretrained(path, vae=vae, transformer=tr,
                                                                  torch_dtype=torch.bfloat16)
            p.scheduler = dmd_scheduler(p.scheduler)
            return p.to("cuda")

        return resident(f"{self.fast}-{self.pipeline}", load)

    def run(self, inp: dict, out_base: Path):
        from diffusers.utils import export_to_video

        w, h = WAN_SIZES[inp.get("aspect_ratio", "9:16")]
        frames = 4 * max(1, round(float(inp.get("duration", 5)) * FPS / 4)) + 1
        args = {"prompt": inp["prompt"], "width": w, "height": h, "num_frames": frames,
                "guidance_scale": 1.0, "num_inference_steps": 3}
        if inp.get("image_url"):
            args["image"] = cover(decode_image(inp["image_url"]), w, h)
        out = self.pipe()(**args).frames[0]
        part = out_base.with_suffix(".part.mp4")
        export_to_video(out, str(part), fps=FPS)
        final = out_base.with_suffix(".mp4")
        part.replace(final)
        return final, {"width": w, "height": h, "steps": 3}


class FastWanI2V(FastWanT2V):
    """FastWan, image to video: the image is the first frame."""

    pipeline = "WanImageToVideoPipeline"

    def validate(self, inp: dict) -> str | None:
        bad = check_uri(inp.get("image_url"), "image")
        if bad:
            return f"image_url (the first frame): {bad}"
        return super().validate(inp)


class FluxKlein:
    """FLUX.2 klein 4B (Apache-2.0), text to image, 4 steps (model card settings)."""

    folder = "flux2-klein-4b"

    def pipe(self):
        def load():
            import torch
            from diffusers import Flux2KleinPipeline

            return Flux2KleinPipeline.from_pretrained(MODELS / self.folder, torch_dtype=torch.bfloat16).to("cuda")

        return resident(self.folder, load)

    def warm(self):
        self.pipe()

    def validate(self, inp: dict) -> str | None:
        refs = inp.get("image_urls", [])
        if not isinstance(refs, list) or len(refs) > 4 or any(check_uri(u, "image") for u in refs):
            return "image_urls must be at most 4 data:image/png, jpeg or webp URIs (reference pictures)"
        return check_prompt(inp, IMAGE_SIZES)

    def run(self, inp: dict, out_base: Path):
        w, h = IMAGE_SIZES[inp.get("aspect_ratio", "9:16")]
        refs = [decode_image(u) for u in inp.get("image_urls", [])]
        img = self.pipe()(
            prompt=inp["prompt"],
            image=refs or None,
            width=w,
            height=h,
            num_inference_steps=4,
            guidance_scale=1.0,
        ).images[0]
        out = out_base.with_suffix(".png")
        img.save(out)
        return out, {"width": w, "height": h, "steps": 4}


class AceStepMusic:
    """ACE-Step v1.5 XL Turbo (MIT), text to music, 8 steps (guidance-distilled), stereo 48 kHz. Empty lyrics give
    an instrumental bed, which is what scriptvox puts under a voice."""

    folder = "acestep-xl-turbo"

    def pipe(self):
        def load():
            import torch
            from diffusers import AceStepPipeline

            return AceStepPipeline.from_pretrained(MODELS / self.folder, torch_dtype=torch.bfloat16).to("cuda")

        return resident(self.folder, load)

    def warm(self):
        self.pipe()

    def validate(self, inp: dict) -> str | None:
        p = inp.get("prompt")
        if not isinstance(p, str) or not p.strip() or len(p) > 1000:
            return "prompt must be text of 1 to 1000 characters (style, instruments, mood, tempo)"
        try:
            if not 5 <= float(inp.get("duration", 30)) <= 240:
                return "duration must be 5 to 240 seconds"
        except (TypeError, ValueError):
            return "duration must be a number of seconds"
        return None

    def run(self, inp: dict, out_base: Path):
        import wave

        import numpy as np

        pipe = self.pipe()
        audio = pipe(
            prompt=inp["prompt"],
            lyrics=inp.get("lyrics", ""),
            audio_duration=float(inp.get("duration", 30)),
            num_inference_steps=8,
        ).audios[0]
        pcm = (np.clip(audio.float().cpu().numpy(), -1.0, 1.0) * 32767).astype("<i2")  # (channels, samples)
        out = out_base.with_suffix(".wav")
        with wave.open(str(out), "wb") as w:
            w.setnchannels(pcm.shape[0])
            w.setsampwidth(2)
            w.setframerate(pipe.sample_rate)
            w.writeframes(pcm.T.tobytes())
        return out, {"sample_rate": pipe.sample_rate, "seconds": round(pcm.shape[1] / pipe.sample_rate, 2)}


def guide_format(data: bytes) -> str | None:
    """The FFmpeg demuxer of a guide tune from its first bytes: wav, mp3 or flac. None for anything else."""
    if data[:4] == b"RIFF" and data[8:12] == b"WAVE":
        return "wav"
    if data[:4] == b"fLaC":
        return "flac"
    if data[:3] == b"ID3" or (len(data) > 1 and data[0] == 0xFF and data[1] & 0xE0 == 0xE0):
        return "mp3"
    return None


class AceStepSftCover:
    """ACE-Step v1.5 XL SFT (MIT, diffusers copy `acestep-v15-xl-sft-diffusers`), melody first: the model sings the
    lyrics on a guide tune (`src_audio`, `task_type="cover"`). Measured 21 Nov 2026 through the original ACE-Step 1.5
    code, not yet through this diffusers port: SFT follows the guide's phrasing (notes per sung vowel 2.45 to 2.76,
    real Emirati 2.6); the turbo model ignores the guide. 40 steps, guidance 5.
    With no guide it is plain text to music on SFT."""

    folder = "acestep-xl-sft"

    def pipe(self):
        def load():
            import torch
            from diffusers import AceStepPipeline

            return AceStepPipeline.from_pretrained(MODELS / self.folder, torch_dtype=torch.bfloat16).to("cuda")

        return resident(self.folder, load)

    def warm(self):
        self.pipe()

    def validate(self, inp: dict) -> str | None:
        err = AceStepMusic.validate(self, inp)
        if err:
            return err
        if inp.get("guide_url") is not None and not AUDIO_URI.match(str(inp["guide_url"])):
            return "guide_url must be a data:audio/...;base64 URI (wav, mp3 or flac)"
        try:
            if not 0.1 <= float(inp.get("strength", 0.5)) <= 1.0:
                return "strength must be 0.1 to 1.0 (0.4 to 0.6 kept the guide's tune best)"
            if inp.get("bpm") is not None and not 40 <= int(inp["bpm"]) <= 220:
                return "bpm must be 40 to 220"
        except (TypeError, ValueError):
            return "strength and bpm must be numbers"
        return None

    def run(self, inp: dict, out_base: Path):
        import base64
        import subprocess
        import tempfile
        import wave

        import numpy as np
        import torch

        pipe = self.pipe()
        args = {
            "prompt": inp["prompt"],
            "lyrics": inp.get("lyrics", ""),
            "audio_duration": float(inp.get("duration", 30)),
            "vocal_language": inp.get("lang", "ar"),
            "num_inference_steps": 40,
            "guidance_scale": 5.0,
        }
        if inp.get("bpm") is not None:
            args["bpm"] = int(inp["bpm"])
        if inp.get("seed") is not None:
            args["generator"] = torch.Generator("cuda").manual_seed(int(inp["seed"]))
        if inp.get("guide_url"):
            # FFmpeg decodes the guide to stereo at the model's rate (no torchaudio in this image). The demuxer comes
            # from the first bytes, never from FFmpeg's guess, and only local files are read: a playlist or a concat
            # list in the upload cannot make FFmpeg open another file or an address.
            data = base64.b64decode(AUDIO_URI.match(inp["guide_url"]).group(1))
            fmt = guide_format(data)
            if fmt is None:
                raise ValueError("guide_url must be WAV, MP3 or FLAC")
            with tempfile.TemporaryDirectory() as tmp:
                g = Path(tmp) / f"guide.{fmt}"
                g.write_bytes(data)
                raw = subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-protocol_whitelist", "file", "-f", fmt,
                                      "-i", str(g), "-t", "240", "-f", "f32le", "-ac", "2", "-ar",
                                      str(pipe.sample_rate), "-"], capture_output=True, check=True, timeout=120).stdout
            wav = torch.from_numpy(np.frombuffer(raw, dtype="<f4").reshape(-1, 2).T.copy())
            args.update(task_type="cover", src_audio=wav,  # [channels, samples]; the pipeline moves it to the VAE
                        audio_cover_strength=float(inp.get("strength", 0.5)))
        audio = pipe(**args).audios[0]
        pcm = (np.clip(audio.float().cpu().numpy(), -1.0, 1.0) * 32767).astype("<i2")
        out = out_base.with_suffix(".wav")
        with wave.open(str(out), "wb") as w:
            w.setnchannels(pcm.shape[0])
            w.setsampwidth(2)
            w.setframerate(pipe.sample_rate)
            w.writeframes(pcm.T.tobytes())
        return out, {"sample_rate": pipe.sample_rate, "seconds": round(pcm.shape[1] / pipe.sample_rate, 2),
                     "task": args.get("task_type", "text2music"), "strength": args.get("audio_cover_strength")}


# An adapter is a folder under ACESTEP_ADAPTERS, named by its relative path (for example `v4/out/final`).
ADAPTER_NAME = re.compile(r"^[a-z0-9][a-z0-9_-]{0,31}(/[a-z0-9][a-z0-9_-]{0,31}){0,4}$")
_adapter_ok: set[tuple[str, str]] = set()


def adapter_dir(root: Path, name: str, sha256: str | None) -> Path:
    """The adapter folder for `name`, inside `root` only, and its weights checked against `sha256` (once a process)."""
    import hashlib

    if not (isinstance(name, str) and ADAPTER_NAME.match(name)):
        raise ValueError("adapter must be a relative folder name of lower-case letters, digits, - and _")
    d = (root / name).resolve()
    if not d.is_relative_to(root.resolve()) or not (d / "adapter_config.json").is_file():
        raise ValueError(f"adapter {name} is not a PEFT folder under the adapters folder")
    if sha256 and (name, sha256) not in _adapter_ok:
        h = hashlib.sha256()
        with open(d / "adapter_model.safetensors", "rb") as f:
            for chunk in iter(lambda: f.read(1 << 22), b""):
                h.update(chunk)
        if h.hexdigest() != sha256:
            raise ValueError(f"adapter {name} does not match its sha256")
        _adapter_ok.add((name, sha256))
    return d


class AceStepHandlerSong:
    """ACE-Step v1.5 XL SFT through the original ACE-Step 1.5 handler (MIT), the code path the guide measurements and
    the adapters were made on. Each take runs `acestep_run.py` in its own process with the handler's Python, so one
    adapter per process and the card is free after it. Input: prompt (the caption), lyrics, duration, guide_url,
    strength, bpm, seed, lang, adapter (a name under ACESTEP_ADAPTERS, set by the row)."""

    python = os.environ.get("ACESTEP_PYTHON", "/data/acestep-train/venv/bin/python")
    adapters = Path(os.environ.get("ACESTEP_ADAPTERS", "/data/emirati-train"))
    runner = Path(__file__).with_name("acestep_run.py")

    def warm(self):
        pass

    def validate(self, inp: dict) -> str | None:
        err = AceStepSftCover.validate(self, inp)
        if err:
            return err
        if inp.get("adapter") is not None:
            try:
                adapter_dir(self.adapters, inp["adapter"], inp.get("adapter_sha256"))
            except (ValueError, OSError) as e:
                return str(e)
        return None

    def run(self, inp: dict, out_base: Path):
        import base64
        import json
        import subprocess
        import tempfile

        out = out_base.with_suffix(".wav")
        with tempfile.TemporaryDirectory() as tmp:
            job = {"caption": inp["prompt"], "lyrics": inp.get("lyrics", ""), "duration": float(inp.get("duration", 30)),
                   "out": str(out), "tmp": tmp, "lang": inp.get("lang", "ar")}
            for k in ("strength", "bpm", "seed"):
                if inp.get(k) is not None:
                    job[k] = inp[k]
            if inp.get("adapter"):
                job["adapter"] = str(adapter_dir(self.adapters, inp["adapter"], inp.get("adapter_sha256")))
            if inp.get("guide_url"):
                data = base64.b64decode(AUDIO_URI.match(inp["guide_url"]).group(1))
                fmt = guide_format(data)
                if fmt is None:
                    raise ValueError("guide_url must be WAV, MP3 or FLAC")
                raw = Path(tmp) / f"upload.{fmt}"
                raw.write_bytes(data)
                # The handler reads only a plain WAV made here: fixed demuxer, local files only, at most 240 s.
                job["guide"] = str(Path(tmp) / "guide.wav")
                subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-protocol_whitelist", "file", "-f", fmt,
                                "-i", str(raw), "-t", "240", "-ac", "2", "-ar", "48000", "-c:a", "pcm_s16le",
                                job["guide"]], capture_output=True, check=True, timeout=120)
            (Path(tmp) / "job.json").write_text(json.dumps(job))
            r = subprocess.run([self.python, str(self.runner), str(Path(tmp) / "job.json")],
                               capture_output=True, text=True, timeout=1800, check=False)
            if r.returncode != 0 or not out.is_file():
                raise RuntimeError(f"acestep exit {r.returncode}: {(r.stderr or r.stdout)[-400:]}")
        return out, {"task": "cover" if inp.get("guide_url") else "text2music", "adapter": inp.get("adapter")}

def free_gpu():
    """Frees the resident pipeline of this worker, for an engine that runs in its own process. Other workers keep
    theirs, so with WORKERS above 1 WORKER_GB must cover that process too."""
    import torch

    _loaded().clear()
    torch.cuda.empty_cache()


class SeedVR2Upscale:
    """SeedVR2 3B video restoration and upscale (ByteDance-Seed, Apache-2.0), one step per frame batch, through the
    inference CLI of numz/ComfyUI-SeedVR2_VideoUpscaler v2.5.23 (Apache-2.0) in its own process, so its memory
    goes back when it ends."""

    folder = "seedvr2-3b"
    dit = "seedvr2_ema_3b_fp16.safetensors"
    cli = Path(os.environ.get("SEEDVR2_CLI", "/opt/seedvr2/inference_cli.py"))

    def warm(self):
        pass

    def validate(self, inp: dict) -> str | None:
        bad = check_uri(inp.get("video_url"), "video")
        if bad:
            return f"video_url: {bad}"
        if int(inp.get("resolution", 1080)) not in (720, 1080, 1440, 2160):
            return "resolution (the short side) must be 720, 1080, 1440 or 2160"
        if (int(inp.get("batch_size", 41)) - 1) % 4:
            return "batch_size must be 4n+1 (5, 9, 13, ... 41, ...)"
        return None

    def run(self, inp: dict, out_base: Path):
        import subprocess
        import tempfile

        free_gpu()
        with tempfile.TemporaryDirectory() as tmp:
            src = save_uri(inp["video_url"], "video", Path(tmp) / "in")
            check_clip(src, MAX_LONG_CLIP_PIXELS)
            part = out_base.with_suffix(".part.mp4")
            cmd = [
                "python", str(self.cli), str(src), "--output", str(part), "--video_backend", "ffmpeg",
                "--model_dir", str(MODELS / self.folder), "--dit_model", self.dit,
                "--resolution", str(int(inp.get("resolution", 1080))),
                "--batch_size", str(int(inp.get("batch_size", 41))),
                "--temporal_overlap", "4", "--color_correction", "lab", "--seed", str(int(inp.get("seed", 42))),
                # Tiled VAE: on an H100 a 121-frame 1080p decode took 153 s whole and 52 s in tiles (PSNR 37 dB apart).
                "--vae_encode_tiled", "--vae_decode_tiled",
            ]
            r = subprocess.run(cmd, cwd=self.cli.parent, capture_output=True, text=True, timeout=3600, check=False)
            if r.returncode or not part.is_file():
                raise RuntimeError(f"seedvr2 exit {r.returncode}: {(r.stderr or r.stdout)[-400:]}")
        final = out_base.with_suffix(".mp4")
        part.replace(final)
        return final, {"resolution": int(inp.get("resolution", 1080)), "batch_size": int(inp.get("batch_size", 41))}


class BiRefNetMatte:
    """BiRefNet (ZhengPeng7, MIT): the main subject's mask on every frame of a clip, as a grey mp4 of the same size
    and frame count (white = subject). The model code ships with the weights (birefnet.py, MIT)."""

    folder = "birefnet"

    def model(self):
        def load():
            import importlib
            import sys

            import torch

            # birefnet.py imports its config relatively: load the weights folder as a namespace package.
            sys.path.insert(0, str(MODELS))
            mod = importlib.import_module(f"{self.folder}.birefnet")
            m = mod.BiRefNet.from_pretrained(str(MODELS / self.folder))
            return m.to("cuda", dtype=torch.float16).eval()

        return resident(self.folder, load)

    def warm(self):
        self.model()

    def validate(self, inp: dict) -> str | None:
        bad = check_uri(inp.get("video_url"), "video")
        if bad:
            return f"video_url: {bad}"
        return None

    def run(self, inp: dict, out_base: Path):
        import tempfile

        import imageio.v2 as iio
        import numpy as np
        import torch
        import torch.nn.functional as F

        model = self.model()
        mean = torch.tensor([0.485, 0.456, 0.406], device="cuda").view(1, 3, 1, 1)
        std = torch.tensor([0.229, 0.224, 0.225], device="cuda").view(1, 3, 1, 1)
        with tempfile.TemporaryDirectory() as tmp:
            # A clean copy, and its size checked before every frame is read into memory.
            src = save_uri(inp["video_url"], "video", Path(tmp) / "in")
            check_clip(src)
            reader = iio.get_reader(str(src))
            fps = reader.get_meta_data().get("fps", FPS)
            frames = [f for f in reader]
            reader.close()
        h, w = frames[0].shape[:2]
        part = out_base.with_suffix(".part.mp4")
        writer = iio.get_writer(str(part), fps=fps, codec="libx264", quality=None,
                                ffmpeg_params=["-crf", "12", "-pix_fmt", "yuv420p"], macro_block_size=1)
        with torch.no_grad():
            for i in range(0, len(frames), 8):
                x = torch.from_numpy(np.stack(frames[i:i + 8])).to("cuda").permute(0, 3, 1, 2).float() / 255
                x = F.interpolate(x, size=(1024, 1024), mode="bilinear", align_corners=False)
                x = ((x - mean) / std).half()
                m = model(x)[-1].sigmoid().float()
                m = F.interpolate(m, size=(h, w), mode="bilinear", align_corners=False)
                for g in (m[:, 0].clamp(0, 1) * 255).byte().cpu().numpy():
                    writer.append_data(np.repeat(g[:, :, None], 3, axis=2))
        writer.close()
        final = out_base.with_suffix(".mp4")
        part.replace(final)
        return final, {"frames": len(frames), "width": w, "height": h}


class RifeInterpolate:
    """RIFE 4.26 (hzwer, MIT): new frames between each pair of frames, so a 24 fps clip comes back at 48 fps with
    the same length. The network code and weights come from the author's release (Practical-RIFE commit bbfd2ea
    and hzwer/RIFE RIFEv4.26_0921.zip, both MIT), unpacked under /opt/rife at build time."""

    root = Path(os.environ.get("RIFE_DIR", "/opt/rife"))

    def model(self):
        def load():
            import sys

            import torch

            sys.path.insert(0, str(self.root))
            from train_log.IFNet_HDv3 import IFNet

            net = IFNet()
            state = torch.load(self.root / "train_log" / "flownet.pkl", map_location="cpu")
            state = {k.removeprefix("module."): v for k, v in state.items()}
            missing, _ = net.load_state_dict(state, strict=False)
            if missing:
                raise RuntimeError(f"rife weights miss {len(missing)} tensors, first {missing[0]}")
            # float32 weights, fp16 math under autocast: the warp grid is float32, so a .half() net fails there.
            return net.to("cuda").eval()

        return resident("rife", load)

    def warm(self):
        self.model()

    def validate(self, inp: dict) -> str | None:
        bad = check_uri(inp.get("video_url"), "video")
        if bad:
            return f"video_url: {bad}"
        if int(inp.get("multi", 2)) not in (2, 4):
            return "multi must be 2 or 4 (frames out per frame in)"
        return None

    def run(self, inp: dict, out_base: Path):
        import tempfile

        import imageio.v2 as iio
        import numpy as np
        import torch
        import torch.nn.functional as F

        net = self.model()
        multi = int(inp.get("multi", 2))
        with tempfile.TemporaryDirectory() as tmp:
            # A clean copy, and its size checked before every frame is read into memory.
            src = save_uri(inp["video_url"], "video", Path(tmp) / "in")
            check_clip(src)
            reader = iio.get_reader(str(src))
            fps = float(reader.get_meta_data().get("fps", FPS))
            frames = [f for f in reader]
            reader.close()
        if len(frames) < 2:
            raise ValueError("the clip needs at least 2 frames")
        h, w = frames[0].shape[:2]
        # The flow pyramid halves the picture 5 times: pad both sides up to a multiple of 64.
        ph, pw = -(-h // 64) * 64, -(-w // 64) * 64
        steps = [k / multi for k in range(1, multi)]
        part = out_base.with_suffix(".part.mp4")
        writer = iio.get_writer(str(part), fps=fps * multi, codec="libx264", quality=None,
                                ffmpeg_params=["-crf", "14", "-pix_fmt", "yuv420p"], macro_block_size=1)

        def tensor(batch):
            x = torch.from_numpy(np.stack(batch)).to("cuda").permute(0, 3, 1, 2).float() / 255
            return F.pad(x, (0, pw - w, 0, ph - h))

        with torch.no_grad(), torch.autocast("cuda", dtype=torch.float16):
            for i in range(0, len(frames) - 1, 8):
                a = tensor(frames[i:i + 8])
                b = tensor(frames[i + 1:i + 9])
                a = a[: b.shape[0]]
                mids = []
                for t in steps:
                    ts = torch.full((a.shape[0], 1, 1, 1), t, device="cuda", dtype=a.dtype)
                    _, _, merged = net(torch.cat((a, b), 1), ts, [16, 8, 4, 2, 1])
                    mids.append((merged[-1][:, :, :h, :w].float().clamp(0, 1) * 255).round().byte().permute(0, 2, 3, 1).cpu().numpy())
                for j in range(a.shape[0]):
                    writer.append_data(frames[i + j])
                    for m in mids:
                        writer.append_data(m[j])
            # The last source frame closes the clip; repeat it so the length stays frames / fps.
            for _ in range(multi):
                writer.append_data(frames[-1])
        writer.close()
        final = out_base.with_suffix(".mp4")
        part.replace(final)
        return final, {"frames_in": len(frames), "frames_out": len(frames) * multi, "fps": fps * multi}


ENGINES = {
    "wan22-ti2v-5b/t2v": WanT2V(),
    "wan22-ti2v-5b/i2v": WanI2V(),
    "fastwan22-ti2v-5b/t2v": FastWanT2V(),
    "fastwan22-ti2v-5b/i2v": FastWanI2V(),
    "flux2-klein-4b/t2i": FluxKlein(),
    "acestep-xl-turbo/music": AceStepMusic(),
    "acestep-xl-sft/music": AceStepSftCover(),
    "acestep-sft/music": AceStepHandlerSong(),
    "seedvr2-3b/upscale": SeedVR2Upscale(),
    "birefnet/matte": BiRefNetMatte(),
    "rife426/interpolate": RifeInterpolate(),
}
