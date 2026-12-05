# SPDX-FileCopyrightText: 2026 ScriptVox contributors
# SPDX-License-Identifier: Apache-2.0
"""python3 services/gen/test_engines.py: the engine checks that need no GPU and no weights (guide format, adapter
folder and sha256, master inputs, the master FFmpeg graph on 4 test tones, and WORKERS of server.py with a fake
engine; the Wan-Animate replace stub). Plain asserts, stdlib only."""

import contextlib
import hashlib
import io
import os
import re
import time
import types
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import engines_animate as eanim
import engines_audio as ea
import engines_lipsync as el
import engines_video as ev
import media_in


def guide():
    assert ev.guide_format(b"RIFF\0\0\0\0WAVEfmt ") == "wav"
    assert ev.guide_format(b"fLaC\0") == "flac"
    assert ev.guide_format(b"ID3\3") == "mp3" and ev.guide_format(b"\xff\xfb\x90") == "mp3"
    assert ev.guide_format(b"<svg") is None and ev.guide_format(b"") is None


def adapters():
    with tempfile.TemporaryDirectory() as t:
        root = Path(t) / "ad"
        (root / "v4/out/final").mkdir(parents=True)
        (root / "v4/out/final/adapter_config.json").write_text("{}")
        (root / "v4/out/final/adapter_model.safetensors").write_bytes(b"w")
        (root / "empty").mkdir()
        sha = hashlib.sha256(b"w").hexdigest()
        assert ev.adapter_dir(root, "v4/out/final", sha) == (root / "v4/out/final").resolve()
        assert ev.adapter_dir(root, "v4/out/final", None).name == "final"
        (Path(t) / "out").mkdir()
        (Path(t) / "out/adapter_config.json").write_text("{}")
        os.symlink(Path(t) / "out", root / "link")
        for name, s in [("../out", None), ("/etc", None), ("V4", None), ("empty", None), ("link", None),
                        ("v4/out/final", "0" * 64), (None, None)]:
            try:
                ev.adapter_dir(root, name, s)
            except ValueError:
                continue
            raise AssertionError(f"adapter {name!r} {s} was taken")


def master():
    m, uri = ea.DemucsMaster(), "data:audio/wav;base64,UklGRgAAAABXQVZFZm10IA=="  # a WAV head
    assert m.validate({"audio_url": uri}) is None
    assert m.validate({"audio_url": uri, "vocal_db": 12, "other_db": -12}) is None
    for bad in [{"vocal_db": 13}, {"other_db": "x"}, {"vocal_db": float("nan")}, {"other_db": None}]:
        assert m.validate({"audio_url": uri, **bad}), bad
    assert m.validate({"audio_url": "file:///etc/passwd"})


def master_graph():
    """The graph runs: 4 tones in, one -14 LUFS stereo file out. Skipped with no FFmpeg."""
    ff = os.environ.get("SCRIPTVOX_FFMPEG") or shutil.which("ffmpeg")
    if not ff:
        print("master_graph: skipped, no ffmpeg")
        return
    with tempfile.TemporaryDirectory() as t:
        ins = []
        for f in (220, 80, 55, 330):
            ins += ["-f", "lavfi", "-i", f"sine=frequency={f}:duration=4,aformat=channel_layouts=stereo"]
        out = Path(t) / "m.wav"
        subprocess.run([ff, "-v", "error", "-y", *ins, "-filter_complex", ea.master_chain(3.0, 1.5), "-ar", "44100",
                        "-c:a", "pcm_s16le", str(out)], check=True, timeout=60)
        r = subprocess.run([ff, "-hide_banner", "-i", str(out), "-af", "ebur128", "-f", "null", "-"],
                           check=True, capture_output=True, text=True, timeout=60)
        lufs = float(r.stderr.rsplit("I:", 1)[1].split("LUFS")[0])
        assert -16 <= lufs <= -12, lufs


def workers():
    """server.py with a fake engine (0.3 s sleep, no model): WORKERS=1 runs 2 jobs one after another, WORKERS=2 runs
    them at once. Read from the server's own log times. Also the start check of WORKERS."""
    import importlib
    from datetime import datetime

    class Sleep:
        def validate(self, inp):
            return None

        def warm(self):
            pass

        def run(self, inp, out_base):
            time.sleep(0.3)
            out = out_base.with_suffix(".json")
            out.write_text("{}")
            return out, {}

    with tempfile.TemporaryDirectory() as t:
        (Path(t) / "key").write_text("k")
        os.environ.update(KEY_FILE=f"{t}/key", OUT_DIR=f"{t}/out", ENGINES="fake")
        os.environ.pop("PRELOAD", None)
        sys.modules["engines_fake"] = types.SimpleNamespace(ENGINES={"fake/sleep": Sleep()})
        srv = importlib.import_module("server")

        def spans(n):
            log = io.StringIO()
            with contextlib.redirect_stdout(log):
                threads = srv.start_workers(n)
                ids = [srv.submit("fake", "sleep", {}) for _ in range(2)]
                for _ in threads:
                    srv.work.put(None)
                for th in threads:
                    th.join(10)
            assert all(srv.jobs[j]["status"] == "COMPLETED" and not srv.jobs[j].get("error") for j in ids)
            at = {}
            for line in log.getvalue().splitlines():
                m = re.match(r"^(\S+) job ([0-9a-f]{32}) .*?(started|done)", line)
                if m:
                    at[(m.group(2), m.group(3))] = datetime.fromisoformat(m.group(1).replace("Z", "+00:00"))
            (s1, d1), (s2, d2) = sorted((at[(j, "started")], at[(j, "done")]) for j in ids)
            return s1, d1, s2, d2

        def overlap(n):
            s1, d1, s2, d2 = spans(n)
            return (min(d1, d2) - max(s1, s2)).total_seconds()  # below 0: the gap between the two jobs

        one, two = overlap(1), overlap(2)
        print(f"workers: overlap WORKERS=1 {one:.3f} s, WORKERS=2 {two:.3f} s")
        assert one <= 0, f"WORKERS=1: the jobs overlapped {one} s"
        assert two >= 0.1, f"WORKERS=2: overlap {two} s"

    r = srv.workers_refusal
    assert r(1, ["audio"], None, 80) is None and r(1, ["video"], None, None) is None
    assert r(2, ["video"], None, None) is None  # no CUDA card (this test): not checked
    assert r(2, ["video"], 30, 94) is None and r(3, ["video"], 30, 94) is None
    assert "WORKER_GB" in r(2, ["video"], None, 94)
    assert "card has" in r(4, ["video"], 30, 94)
    assert "share one model" in r(2, ["video", "audio"], 30, 94)
    assert "1 or more" in r(0, ["video"], None, None)


def resident_per_worker():
    """engines_video.resident: one copy per thread, kept between calls of one thread, loads one at a time."""
    import threading

    real = sys.modules.get("torch")
    sys.modules["torch"] = types.SimpleNamespace(cuda=types.SimpleNamespace(empty_cache=lambda: None))
    try:
        busy, clash, got = [0], [], {}

        def load():
            busy[0] += 1
            clash.append(busy[0] > 1)
            time.sleep(0.05)
            busy[0] -= 1
            return object()

        def work(i):
            got[i] = (ev.resident("x", load), ev.resident("x", load))

        threads = [threading.Thread(target=work, args=(i,)) for i in range(3)]
        for t in threads:
            t.start()
        for t in threads:
            t.join(10)
        assert all(a is b for a, b in got.values()), "a thread got a new copy on its second call"
        assert len({id(a) for a, _ in got.values()}) == 3, "two threads shared one copy"
        assert len(clash) == 3 and not any(clash), "two loads ran at once"
    finally:
        if real is None:
            sys.modules.pop("torch")
        else:
            sys.modules["torch"] = real


def input_gate():
    """A playlist or a concat list sent as video or sound is refused by validate, and by save_uri and the audio
    decoder before FFmpeg runs; a real head passes. The frame cap refuses a long clip before it is decoded."""
    import base64

    lists = [b"#EXTM3U\n#EXT-X-TARGETDURATION:1\nseg.ts\n", b"ffconcat version 1.0\nfile seg.mp4\n"]
    vid = "data:video/mp4;base64," + base64.b64encode(b"\0\0\0\x18ftypisom" + bytes(8)).decode()
    wav = "data:audio/wav;base64," + base64.b64encode(b"RIFF\0\0\0\0WAVEfmt " + bytes(4)).decode()
    png = "data:image/png;base64," + base64.b64encode(b"\x89PNG\r\n\x1a\n" + bytes(8)).decode()
    video = [(el.ENGINES["latentsync-16/lipsync"], {"audio_url": wav}), (ev.ENGINES["seedvr2-3b/upscale"], {}),
             (ev.ENGINES["birefnet/matte"], {}), (ev.ENGINES["rife426/interpolate"], {}),
             (ea.ENGINES["mmaudio-large-44k/v2a"], {})]
    audio = [(el.ENGINES["latentsync-16/lipsync"], "audio_url", {"video_url": vid}),
             (ea.ENGINES["whisper-large-v3/stt"], "audio_url", {}), (ea.ENGINES["demucs-htdemucs/stems"], "audio_url", {}),
             (ea.ENGINES["chatterbox-mtl/tts"], "reference_audio_url", {"text": "hi"})]
    for e, rest in video:
        assert e.validate({"video_url": vid, **rest}) is None, e
    for e, key, rest in audio:
        assert e.validate({key: wav, **rest}) is None, e
    assert ev.ENGINES["wan22-ti2v-5b/i2v"].validate({"prompt": "p", "image_url": png}) is None
    real = media_in.subprocess.run, ea.subprocess.run

    def no_ffmpeg(*a, **k):
        raise AssertionError("FFmpeg ran on a refused input")

    media_in.subprocess.run = ea.subprocess.run = no_ffmpeg
    try:
        for text in lists:
            b64 = base64.b64encode(text).decode()
            for e, rest in video:
                assert e.validate({"video_url": "data:video/mp4;base64," + b64, **rest}), e
            for e, key, rest in audio:
                assert e.validate({key: "data:audio/wav;base64," + b64, **rest}), e
            assert ev.ENGINES["wan22-ti2v-5b/i2v"].validate({"prompt": "p", "image_url": "data:image/png;base64," + b64})
            with tempfile.TemporaryDirectory() as t:
                for kind in ("video", "audio"):
                    uri = f"data:{'video/mp4' if kind == 'video' else 'audio/wav'};base64,{b64}"
                    try:
                        media_in.save_uri(uri, kind, Path(t) / "in")
                    except ValueError:
                        pass
                    else:
                        raise AssertionError(f"save_uri took a list as {kind}")
                try:
                    ea.decode_audio("data:audio/wav;base64," + b64, t)
                except ValueError:
                    pass
                else:
                    raise AssertionError("decode_audio took a list")
                try:
                    ev.decode_image("data:image/png;base64," + b64)
                except ValueError:
                    pass
                else:
                    raise AssertionError("decode_image took a list")
    finally:
        media_in.subprocess.run, ea.subprocess.run = real

    assert media_in.clip_refusal(241, 1280, 704) is None and media_in.clip_refusal(600, 1920, 1080) is None
    assert media_in.clip_refusal(601, 1920, 1080) and media_in.clip_refusal(100_000, 64, 64) is None
    assert media_in.clip_refusal(1_000_000, 640, 360)
    real_size = media_in.clip_size
    media_in.clip_size = lambda p: (36_000, 1920, 1080)  # 10 min of 1080p at 60 fps from a few MB
    try:
        media_in.check_clip(Path("x.mp4"))
    except ValueError:
        pass
    else:
        raise AssertionError("the frame cap took an oversize clip")
    finally:
        media_in.clip_size = real_size
    if not shutil.which("ffmpeg"):
        print("input_gate: clean copy skipped, no ffmpeg")
        return
    with tempfile.TemporaryDirectory() as t:
        # A clip whose tags claim another size: the clean copy carries no client tags, and the probe reads the stream.
        c, fake = Path(t) / "c.mp4", "Video: h264, 16x16, frame= 1"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=320x240:rate=24:duration=1",
                        "-metadata", f"title={fake}", "-metadata:s:v:0", f"comment={fake}", "-c:v", "libx264",
                        "-pix_fmt", "yuv420p", str(c)], check=True, timeout=60)
        clean = media_in.save_uri("data:video/mp4;base64," + base64.b64encode(c.read_bytes()).decode(), "video",
                                  Path(t) / "in")
        log = subprocess.run(["ffmpeg", "-hide_banner", "-i", str(clean)], capture_output=True, text=True).stderr
        assert "16x16" not in log and "320x240" in log, log
        try:
            import av  # noqa: F401
        except ImportError:
            print("input_gate: clip_size skipped, no PyAV")
            return
        assert media_in.clip_size(clean) == (24, 320, 240), media_in.clip_size(clean)
        assert media_in.check_clip(clean) == 24


def animate_replace():
    """Wan2.2-Animate replace (stub, no run): the body the `swap` row sends is valid, bad bodies are refused, and the
    two command lines keep the README flags for replacement."""
    e = eanim.ENGINES["wan22-animate-14b/replace"]
    body = {"video_url": "data:video/mp4;base64,AA", "image_url": "data:image/png;base64,BB"}  # = generators.rs test
    assert e.validate(body) is None
    assert e.validate({**body, "prompt": "ignored", "short_edge": 720, "duration": 10, "seed": 7}) is None
    for bad in [{"video_url": "file:///etc/passwd"}, {"image_url": None}, {"short_edge": 1080}, {"duration": 11},
                {"duration": "x"}, {"seed": "1"}]:
        assert e.validate({**body, **bad}), bad
    pre, gen = eanim.argv(Path("s.mp4"), Path("r.png"), Path("w"), Path("o.mp4"), 480, 3)
    assert pre[1].endswith("preprocess/preprocess_data.py") and "--replace_flag" in pre
    assert pre[pre.index("--resolution_area") + 1:][:2] == ["832", "480"]
    assert pre[pre.index("--ckpt_path") + 1].endswith("wan22-animate-14b/process_checkpoint")
    assert gen[1].endswith("generate.py") and gen[gen.index("--task") + 1] == "animate-14B"
    for flag in ("--replace_flag", "--use_relighting_lora"):
        assert flag in gen, flag
    assert gen[gen.index("--refert_num") + 1] == "1" and gen[gen.index("--sample_steps") + 1] == "20"


def animate_motion():
    """Wan2.2-Animate animate mode (stub, no run): the `motion` row sends the same body, and the command lines keep the
    README animation flags but --use_flux (no FLUX weights), with no replace, mask or relighting flag."""
    e = eanim.ENGINES["wan22-animate-14b/animate"]
    body = {"video_url": "data:video/mp4;base64,AA", "image_url": "data:image/png;base64,BB"}  # = generators.rs test
    assert e.validate(body) is None and e.validate({**body, "image_url": None})
    assert not e.replace and eanim.ENGINES["wan22-animate-14b/replace"].replace
    pre, gen = eanim.argv(Path("s.mp4"), Path("r.png"), Path("w"), Path("o.mp4"), 480, 3, replace=False)
    assert "--retarget_flag" in pre
    for flag in ("--replace_flag", "--use_flux", "--iterations"):
        assert flag not in pre, flag
    for flag in ("--replace_flag", "--use_relighting_lora"):
        assert flag not in gen, flag
    assert gen[gen.index("--task") + 1] == "animate-14B" and gen[gen.index("--refert_num") + 1] == "1"


if __name__ == "__main__":
    for f in (guide, adapters, master, master_graph, workers, resident_per_worker, input_gate, animate_replace,
              animate_motion):
        f()
    print("services/gen engines: ok")
