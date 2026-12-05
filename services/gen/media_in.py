"""Shared input helpers of the gen engines: a client's data URI becomes a clean local copy that this process wrote."""

import base64
import re
import subprocess
from pathlib import Path

URI = {
    "video": re.compile(r"^data:video/mp4;base64,(.+)$", re.DOTALL),
    "image": re.compile(r"^data:image/(png|jpeg|jpg|webp);base64,(.+)$", re.DOTALL),
    "audio": re.compile(r"^data:audio/(wav|x-wav|mpeg|mp3|mp4|aac|flac);base64,(.+)$", re.DOTALL),
}
# The most frames times pixels of a clip that BiRefNet or RIFE reads whole into memory: 10 s, the longest clip the
# video engines make, at 60 fps in 1920x1080 (600 frames of 1080p, 150 of 2160p). About 3.7 GB as 8-bit RGB.
MAX_CLIP_PIXELS = 10 * 60 * 1920 * 1080
# SeedVR2 and LatentSync take user footage of any length and also hold the whole clip in memory: 60 s at 30 fps in 1080p.
MAX_LONG_CLIP_PIXELS = 60 * 30 * 1920 * 1080


def sniff(kind: str, head: bytes) -> str | None:
    """The FFmpeg demuxer for a plain file of this kind, from its first bytes; None for anything else. A client's file
    is never opened by format guess: a playlist (ffconcat, m3u8) named as media would make FFmpeg open other files."""
    mov = head[4:8] == b"ftyp"
    if kind == "video":
        return "mov" if mov else "matroska" if head[:4] == b"\x1aE\xdf\xa3" else None
    if kind == "audio":
        if head[:4] == b"RIFF" and head[8:12] == b"WAVE":
            return "wav"
        if head[:3] == b"ID3" or (len(head) > 1 and head[0] == 0xFF and head[1] & 0xE0 == 0xE0):
            return "mp3"
        return "flac" if head[:4] == b"fLaC" else "ogg" if head[:4] == b"OggS" else "mov" if mov else None
    if head[:8] == b"\x89PNG\r\n\x1a\n" or head[:3] == b"\xff\xd8\xff" or (head[:4] == b"RIFF" and head[8:12] == b"WEBP"):
        return "image"
    return None


def check_uri(uri, kind: str) -> str | None:
    """For validate(): None when `uri` is a data URI of `kind` whose first bytes name an accepted plain file, else the
    reason. Only the head is decoded; no reader sees the bytes."""
    m = URI[kind].match(uri) if isinstance(uri, str) else None
    if not m:
        return f"expected a data:{kind}/...;base64 URI"
    try:
        head = base64.b64decode(m.groups()[-1][:24])
    except ValueError:
        head = b""
    if sniff(kind, head) is None:
        return f"the {kind} is not a plain file of an accepted kind (video: mp4, mov, mkv, webm; " \
               "sound: wav, mp3, flac, ogg, m4a; picture: png, jpeg, webp)"
    return None


def save_uri(uri: str, kind: str, path: Path) -> Path:
    """Decode a data URI and keep only a clean copy that this process wrote: a picture is decoded by Pillow and saved
    as PNG; a video or a sound is read by FFmpeg with the demuxer its first bytes name and the `file` protocol only,
    and encoded again. The sampler and the pipelines get that copy, never the client's bytes."""
    m = URI[kind].match(uri or "")
    if not m:
        raise ValueError(f"expected a data:{kind}/...;base64 URI")
    raw = base64.b64decode(m.groups()[-1])
    fmt = sniff(kind, raw[:16])
    if fmt is None:
        raise ValueError(f"the {kind} is not a plain file of an accepted kind (video: mp4, mov, mkv, webm; "
                         "sound: wav, mp3, flac, ogg, m4a; picture: png, jpeg, webp)")
    if kind == "image":
        import io

        from PIL import Image

        path = path.with_suffix(".png")
        Image.open(io.BytesIO(raw)).convert("RGB").save(path)
        return path
    src = path.with_name(path.name + ".in")
    src.write_bytes(raw)
    path = path.with_suffix(".mp4" if kind == "video" else ".wav")
    # libx264 with yuv420p needs an even width and height: an odd size loses one pixel row or column.
    enc = ["-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2", "-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "256k"] if kind == "video" \
        else ["-vn", "-ar", "32000", "-ac", "2", "-c:a", "pcm_s16le"]
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-y", "-protocol_whitelist", "file", "-f", fmt, "-i", str(src),
                    "-map_metadata", "-1", *enc, str(path)], check=True, timeout=600)
    src.unlink()
    return path


def probe(path: Path) -> tuple[float, bool]:
    """(seconds of video or audio, has an audio stream) of a file that `save_uri` wrote, read with PyAV."""
    import av

    with av.open(str(path), format="mp4" if path.suffix == ".mp4" else "wav", options={"protocol_whitelist": "file"}) as c:
        return float(c.duration or 0) / 1_000_000, bool(c.streams.audio)


def clip_size(path: Path) -> tuple[int, int, int]:
    """(frames, width, height) of an mp4 that `save_uri` wrote, from the stream fields PyAV reads (never from FFmpeg's
    log text). No frame is decoded: the count comes from the container, else from counting packets."""
    import av

    with av.open(str(path), format="mp4", options={"protocol_whitelist": "file"}) as c:
        if not c.streams.video:
            raise ValueError("the video has no video stream")
        s = c.streams.video[0]
        frames = s.frames or sum(1 for p in c.demux(s) if p.size)
        return int(frames), int(s.codec_context.width), int(s.codec_context.height)


def clip_refusal(frames: int, width: int, height: int, limit: int = MAX_CLIP_PIXELS) -> str | None:
    if frames * width * height > limit:
        what = "60 s at 30 fps" if limit == MAX_LONG_CLIP_PIXELS else "10 s at 60 fps"
        return (f"the clip is too large: {frames} frames of {width}x{height}; at most {limit} frames times "
                f"pixels ({what} in 1920x1080)")
    return None


def check_clip(path: Path, limit: int = MAX_CLIP_PIXELS) -> int:
    """Refuses a clip over `limit` frames times pixels before an engine decodes it; returns its frame count."""
    frames, w, h = clip_size(path)
    bad = clip_refusal(frames, w, h, limit)
    if bad:
        raise ValueError(bad)
    return frames


def run_child(cmd: list[str], part: Path, timeout: int) -> None:
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, check=False)
    print(r.stdout[-2000:], r.stderr[-2000:], flush=True)  # the samplers print load time, render time and peak memory
    if r.returncode or not part.is_file():
        raise RuntimeError(f"exit {r.returncode}: {(r.stderr or r.stdout)[-400:]}")
