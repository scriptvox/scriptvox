from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import types
from pathlib import Path

# SadTalker puts the picture, voice and result paths into shell commands (`os.system`), so it only ever sees paths
# made of these characters.
PLAIN = re.compile(r"[A-Za-z0-9/._-]+\Z")


def stage(picture: Path, audio: Path, bases: list[Path]) -> tuple[Path, Path, Path]:
    """A new folder with a plain path, holding `face.png` and `voice.wav` made from the inputs (no shell)."""
    base = next((b for b in bases if PLAIN.match(str(b))), None)
    if base is None:
        raise ValueError("no folder with a plain path (letters, digits, / . _ -) for the work files; set TMPDIR to one")
    base.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="p", dir=base))
    face, voice = work / "face.png", work / "voice.wav"
    for args in (["-i", str(picture), "-frames:v", "1", str(face)], ["-i", str(audio), "-ac", "1", "-ar", "16000", str(voice)]):
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", *args], check=True)
    return work, face, voice


def main() -> int:
    ap = argparse.ArgumentParser(prog="scriptvox_presenter")
    ap.add_argument("--sadtalker", required=True, type=Path)
    ap.add_argument("--checkpoints", required=True, type=Path)
    ap.add_argument("--picture", required=True, type=Path)
    ap.add_argument("--audio", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--still", action="store_true", help="keep the head still: only the face moves")
    a = ap.parse_args()

    n = str(max(1, a.threads))
    for k in ("OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS", "NUMBA_NUM_THREADS"):
        os.environ[k] = n
    os.environ["CUDA_VISIBLE_DEVICES"] = ""
    import numpy as np
    import torch

    torch.set_num_threads(int(n))
    # The face enhancer is never asked for; its module is only imported.
    gfpgan = types.ModuleType("gfpgan")
    gfpgan.GFPGANer = None
    sys.modules["gfpgan"] = gfpgan
    if not hasattr(np, "float"):
        np.float = float  # ponytail: one alias the landmark step still uses; gone in NumPy 1.24

    started = time.time()
    picture, audio, out = a.picture.resolve(), a.audio.resolve(), a.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    work, face, voice = stage(picture, audio, [Path(__file__).resolve().parent.parent / "work", Path(tempfile.gettempdir())])
    try:
        # The face finder looks for its weights in ./gfpgan/weights: the checkpoints folder holds them there.
        os.chdir(a.checkpoints)
        sys.path.insert(0, str(a.sadtalker))
        sys.argv = [str(a.sadtalker / "inference.py"), "--driven_audio", str(voice), "--source_image", str(face),
                    "--checkpoint_dir", str(a.checkpoints), "--result_dir", str(work / "out"), "--preprocess", "full",
                    "--size", "256", "--batch_size", "2", "--cpu"]
        if a.still:
            sys.argv.append("--still")
        # NumPy 1.24 and later refuse a ragged array: the face fit gives its shift as two 1-element arrays.
        import src.face3d.util.preprocess as fit

        pos = fit.POS

        def flat_pos(xp, x):
            t, s = pos(xp, x)
            return t.reshape(2), s

        fit.POS = flat_pos
        import runpy

        runpy.run_path(str(a.sadtalker / "inference.py"), run_name="__main__")
        made = sorted((work / "out").glob("*.mp4"))
        if not made:
            print(json.dumps({"error": "no face was found in the picture, or the model made no video"}), file=sys.stderr)
            return 3
        dest = out / "presenter.mp4"
        shutil.move(str(made[0]), dest)
        import cv2

        cap = cv2.VideoCapture(str(dest))
        frames = int(cap.get(cv2.CAP_PROP_FRAME_COUNT))
        cap.release()
        print(json.dumps({"video": str(dest), "frames": frames, "fps": 25,
                          "seconds": round(time.time() - started, 1), "threads": int(n)}), file=sys.stderr)
        return 0
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
