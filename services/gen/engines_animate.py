# SPDX-FileCopyrightText: 2026 ScriptVox contributors
# SPDX-License-Identifier: Apache-2.0
"""DRAFT, never run. Wan2.2-Animate-14B for scriptvox-gen, two modes of one model (docs/specs/wan-animate-replace.md).

  wan22-animate-14b/replace : video_url (the source clip) + image_url (the character) -> mp4, the source sound carried.
      The person in the clip becomes the character; the background, the camera and the motion of the clip stay.
  wan22-animate-14b/animate : the same body -> mp4, the source sound carried. The character moves like the person in
      the clip, in the picture's own scene (no background or mask from the clip; pose retargeted to the character).

The model code is Wan-Video/Wan2.2 (Apache-2.0), fetched unchanged into the image at a pinned commit and run as two
child processes: its preprocess script (YOLOv10m and ViTPose-H in ONNX, SAM2 large) writes the pose, face, background
and mask videos, then its generate.py renders. Each job pays the model load again and leaves nothing on the card
(the same choice as ViggleSwap and SeedVR2Upscale).
# ponytail: reload per job; keep the model resident in a worker process if job volume makes the load matter.

Every line that names a flag, a time or a memory size comes from the Wan2.2 README and source at the pinned commit,
not from a run: UNVERIFIED until the proof Job of the spec.
"""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

from media_in import URI, probe, run_child, save_uri

MODELS = Path(os.environ.get("MODELS_DIR", "/models"))
CKPT = MODELS / "wan22-animate-14b"              # the Wan-AI/Wan2.2-Animate-14B folder, process_checkpoint/ inside
CODE = Path(os.environ.get("WAN22_CODE", "/opt/wan22"))
FPS = 30                                          # preprocess --fps default and animate_14B.sample_fps
# --resolution_area (width height) per short edge. 720 is the README value; 480 is the default here because a 5 s
# clip must render in under 10 minutes on one H100. UNVERIFIED: both times; 480 as a good class for this model.
AREAS = {480: (832, 480), 720: (1280, 720)}
STEPS = int(os.environ.get("ANIMATE_STEPS", "20"))  # animate_14B.sample_steps (config at the pinned commit)
MAX_S = 10.0


def argv(src: Path, ref: Path, work: Path, out: Path, short_edge: int, seed: int,
         replace: bool = True) -> tuple[list[str], list[str]]:
    """The two child command lines: README "Preprocessing" and "single-GPU inference" for the mode, unchanged but
    for paths, --sample_steps, --base_seed and --save_file. On one GPU generate.py sets offload_model True itself.
    Animate mode (replace False): the README preprocess flags are --retarget_flag --use_flux. --use_flux is left out
    because it loads process_checkpoint/FLUX.1-Kontext-dev, which is not in the weights list (preprocess_data.py at
    the pinned commit: use_flux needs retarget_flag; without it get_retarget_pose uses the plain poses). No SAM2 and
    no relighting LoRA in this mode (README animation command). UNVERIFIED: retarget without FLUX on real clips (the
    preprocess help recommends FLUX when the picture or the first frame is not a front pose)."""
    w, h = AREAS[short_edge]
    mode = ["--iterations", "3", "--k", "7", "--w_len", "1", "--h_len", "1", "--replace_flag"] if replace \
        else ["--retarget_flag"]
    pre = [sys.executable, str(CODE / "wan/modules/animate/preprocess/preprocess_data.py"),
           "--ckpt_path", str(CKPT / "process_checkpoint"), "--video_path", str(src), "--refer_path", str(ref),
           "--save_path", str(work), "--resolution_area", str(w), str(h), "--fps", str(FPS), *mode]
    gen = [sys.executable, str(CODE / "generate.py"), "--task", "animate-14B", "--ckpt_dir", str(CKPT),
           "--src_root_path", str(work), "--refert_num", "1",
           *(["--replace_flag", "--use_relighting_lora"] if replace else []),
           "--sample_steps", str(STEPS), "--base_seed", str(seed), "--save_file", str(out)]
    return pre, gen


class WanAnimate:
    """Wan2.2-Animate-14B (Wan-AI, Apache-2.0). One picture of the character, one clip of 1 to 10 s with one visible
    person. replace=True (with the relighting LoRA): the clip at 30 fps with that person replaced. replace=False: the
    character of the picture, in the picture's scene, moving like that person."""

    def __init__(self, replace: bool):
        self.replace = replace

    def warm(self):
        pass

    def validate(self, inp: dict) -> str | None:
        if not URI["video"].match(str(inp.get("video_url", ""))):
            return "video_url must be a data:video/mp4;base64 URI (the clip with the person to replace or follow)"
        if not URI["image"].match(str(inp.get("image_url", ""))):
            return "image_url must be a data:image URI (png, jpeg or webp): the character, one picture"
        if inp.get("short_edge", 480) not in AREAS:
            return f"short_edge must be one of {sorted(AREAS)}"
        try:
            if not 1 <= float(inp.get("duration", MAX_S)) <= MAX_S:
                return f"duration must be 1 to {MAX_S:g} seconds"
        except (TypeError, ValueError):
            return "duration must be a number of seconds"
        if not isinstance(inp.get("seed", 42), int):
            return "seed must be an integer"
        return None

    def run(self, inp: dict, out_base: Path):
        short_edge, seed = inp.get("short_edge", 480), inp.get("seed", 42)
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            src = save_uri(inp["video_url"], "video", tmp / "source.mp4")
            ref = save_uri(inp["image_url"], "image", tmp / "character.png")
            seconds, has_audio = probe(src)
            keep = min(seconds, float(inp.get("duration", MAX_S)))  # the row sends none: the whole clip, at most 10 s
            if seconds > keep + 0.05:
                cut = tmp / "source_cut.mp4"
                subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-protocol_whitelist", "file", "-f", "mp4",
                                "-i", str(src), "-t", f"{keep:.3f}", "-c:v", "libx264", "-crf", "12",
                                "-pix_fmt", "yuv420p", "-c:a", "aac", str(cut)], check=True, timeout=600)
                src = cut
            work, silent = tmp / "process_results", tmp / "silent.mp4"
            pre, gen = argv(src, ref, work, silent, short_edge, seed, self.replace)
            run_child(pre, work / ("src_mask.mp4" if self.replace else "src_pose.mp4"), 1800)
            # generate.py reads work/src_ref.png with cv2.imread, and in that process OpenCV's libpng fails ("libpng
            # error: bad parameters to zlib", 5 Dec run on the card: another library loads a different zlib first).
            # cv2.imread picks the decoder from the bytes, not the name, so the picture goes there as a JPEG (q 97).
            from PIL import Image

            Image.open(ref).convert("RGB").save(work / "src_ref.png", format="JPEG", quality=97)
            need = ["src_pose.mp4", "src_face.mp4"] + (["src_bg.mp4", "src_mask.mp4"] if self.replace else [])
            if missing := [n for n in need if not (work / n).is_file()]:
                raise RuntimeError(f"preprocess wrote no {missing}; it wrote {sorted(p.name for p in work.iterdir())}")
            run_child(gen, silent, 3600)
            part = out_base.with_suffix(".part.mp4")
            # The model writes no sound: the source's soundtrack goes back on, cut to the shorter of the two.
            # UNVERIFIED: that the render has the source's length (77-frame segments may pad the tail).
            mux = ["-i", str(src), "-map", "0:v", "-map", "1:a", "-c:a", "aac", "-shortest"] if has_audio else []
            subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-protocol_whitelist", "file",
                            "-i", str(silent), *mux, "-c:v", "copy", str(part)], check=True, timeout=600)
        final = out_base.with_suffix(".mp4")
        part.replace(final)
        return final, {"short_edge": short_edge, "fps": FPS, "steps": STEPS, "seconds": round(keep, 3), "seed": seed}


ENGINES = {"wan22-animate-14b/replace": WanAnimate(replace=True),
           "wan22-animate-14b/animate": WanAnimate(replace=False)}
