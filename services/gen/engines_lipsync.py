"""Lip sync engine for scriptvox-gen: LatentSync 1.6 (ByteDance). A video and a new voice in, the same video with the
mouth moving to that voice out. Audio-driven, so any language. It runs in its own image, on its own GPU.

Licences stay with their owners: LatentSync code Apache-2.0, weights OpenRAIL++ (use limits), InsightFace buffalo_l
face models non-commercial research only. ScriptVox runs them as a separate part and records this on its row.
Weights: MODELS_DIR/latentsync-16 (relayed, no internet), seen by the code as /opt/latentsync/checkpoints.
"""

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from media_in import MAX_LONG_CLIP_PIXELS, check_clip, check_uri, save_uri

CODE = "/opt/latentsync"
_loaded: dict[str, object] = {}


class LatentSync:
    def model(self):
        if "pipe" not in _loaded:
            import torch
            from diffusers import AutoencoderKL, DDIMScheduler
            from latentsync.models.unet import UNet3DConditionModel
            from latentsync.pipelines.lipsync_pipeline import LipsyncPipeline
            from latentsync.whisper.audio2feature import Audio2Feature
            from omegaconf import OmegaConf

            os.chdir(CODE)  # the project reads its configs and mask by relative path
            config = OmegaConf.load("configs/unet/stage2_512.yaml")
            audio = Audio2Feature(
                model_path="checkpoints/whisper/tiny.pt",
                device="cuda",
                num_frames=config.data.num_frames,
                audio_feat_length=config.data.audio_feat_length,
            )
            vae = AutoencoderKL.from_pretrained("checkpoints/vae", torch_dtype=torch.float16)
            vae.config.scaling_factor = 0.18215
            vae.config.shift_factor = 0
            unet, _ = UNet3DConditionModel.from_pretrained(
                OmegaConf.to_container(config.model), "checkpoints/latentsync_unet.pt", device="cpu"
            )
            pipe = LipsyncPipeline(
                vae=vae,
                audio_encoder=audio,
                unet=unet.to(dtype=torch.float16),
                scheduler=DDIMScheduler.from_pretrained("configs"),
            ).to("cuda")
            _loaded.update(pipe=pipe, config=config)
        return _loaded["pipe"], _loaded["config"]

    def warm(self):
        self.model()

    def validate(self, inp: dict) -> str | None:
        for key, kind in (("video_url", "video"), ("audio_url", "audio")):
            bad = check_uri(inp.get(key), kind)
            if bad:
                return f"{key}: {bad}"
        return None

    def run(self, inp: dict, out_base: Path):
        import torch

        out = out_base.with_suffix(".mp4")
        with tempfile.TemporaryDirectory() as tmp:
            # Clean copies through the input gate of media_in.
            video = save_uri(inp["video_url"], "video", Path(tmp) / "src")
            check_clip(video, MAX_LONG_CLIP_PIXELS)
            voice = save_uri(inp["audio_url"], "audio", Path(tmp) / "voice")
            wav = Path(tmp) / "in.wav"
            subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-protocol_whitelist", "file", "-f", "wav",
                            "-i", str(voice), "-ac", "1", "-ar", "16000", str(wav)], check=True, timeout=600)
            pipe, config = self.model()
            work = Path(tmp) / "work"
            pipe(
                video_path=str(video),
                audio_path=str(wav),
                video_out_path=str(out),
                num_frames=config.data.num_frames,
                num_inference_steps=int(inp.get("steps", 20)),
                guidance_scale=float(inp.get("guidance", 1.5)),
                weight_dtype=torch.float16,
                width=config.data.resolution,
                height=config.data.resolution,
                mask_image_path=config.data.mask_image_path,
                temp_dir=str(work),
            )
            shutil.rmtree(work, ignore_errors=True)
        if not out.is_file():
            raise RuntimeError("the pipeline wrote no video")
        return out, {"steps": int(inp.get("steps", 20))}


ENGINES = {"latentsync-16/lipsync": LatentSync()}
