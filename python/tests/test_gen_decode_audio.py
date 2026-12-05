"""The GPU service decodes every audio input to WAV first, so an m4a (accepted by `generate --audio`) works on every
engine. Before 19 Nov 2026 Demucs failed on m4a with "Format not recognised"."""

import base64
import importlib.util
import os
import shutil
import subprocess
import wave
from pathlib import Path

import pytest

ENGINES = Path(__file__).parents[2] / "services/gen/engines_audio.py"


def ffmpeg():
    return os.environ.get("SCRIPTVOX_FFMPEG") or shutil.which("ffmpeg")


@pytest.mark.skipif(not ffmpeg(), reason="needs FFmpeg")
def test_an_m4a_input_becomes_a_wav(tmp_path, monkeypatch):
    m4a = tmp_path / "a.m4a"
    subprocess.run([ffmpeg(), "-v", "error", "-f", "lavfi", "-i", "sine=f=440:d=1", "-c:a", "aac", str(m4a)], check=True)
    bindir = tmp_path / "bin"
    bindir.mkdir()
    (bindir / "ffmpeg").symlink_to(ffmpeg())
    monkeypatch.setenv("PATH", f"{bindir}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.syspath_prepend(str(Path(ENGINES).parent))  # the engine imports media_in from its own folder
    spec = importlib.util.spec_from_file_location("engines_audio", ENGINES)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    uri = "data:audio/mp4;base64," + base64.b64encode(m4a.read_bytes()).decode()
    work = tmp_path / "w"
    work.mkdir()
    out = mod.decode_audio(uri, str(work))
    with wave.open(out) as w:
        assert w.getnframes() > 0.9 * w.getframerate()
    with pytest.raises(ValueError):
        mod.decode_audio("data:audio/mp4;base64," + base64.b64encode(b"not audio").decode(), str(work))
