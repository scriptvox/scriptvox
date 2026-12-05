"""Plugin process: the same RVX-RPC as the worker, with one tool, `tts.mms`.

One model a language, in `$SCRIPTVOX_MMS_MODELS/<voice id>` (put there by `scriptvox setup voice-mms --lang`).
MMS gives no word times: the audio length is spread over the words by their letter count (`timing: estimated`).
"""

from __future__ import annotations

import json
import os
import unicodedata
import wave
from pathlib import Path

from scriptvox_worker.rpc import ToolError, serve, tool


def spread_words(text: str, seconds: float) -> list[dict]:
    """Each word gets a share of the time by its letters; a word ends a little before the next one starts."""
    words = text.split()
    total = sum(len(w) for w in words) or 1
    t, out = 0.0, []
    for w in words:
        d = seconds * len(w) / total
        out.append({"text": w, "start": round(t, 3), "end": round(t + d * 0.9, 3)})
        t += d
    return out


def lettered(c: str) -> bool:
    return c.isalpha() or unicodedata.category(c).startswith("M")


def fit_to_vocab(text: str, vocab) -> tuple[str, int]:
    """A letter the model lacks is said as the nearest one it has: an apostrophe letter (ʼ ’) as `'`, a letter with a
    mark as its base letter (Tsonga `à` as `a`). Returns the text and how many letters changed."""
    out, changed = [], 0
    for c in text:
        lc = c.lower()
        if lc in vocab or not lettered(c):
            out.append(c)
            continue
        if lc in "ʼ’‘ʻ" and "'" in vocab:
            new = "'"
        else:
            new = "".join(p for p in unicodedata.normalize("NFD", lc) if p in vocab)
        changed += bool(new)
        out.append(new or c)
    return "".join(out), changed


def kept_letters(tokenizer, text: str) -> tuple[int, int]:
    """Letters and marks of `text` the model's vocabulary keeps, and all of them. The tokenizer drops the others
    silently (digits too: write numbers as words)."""
    vocab = tokenizer.get_vocab()
    norm = tokenizer.normalize_text(text) if getattr(tokenizer, "normalize", False) else text
    letters = [c for c in norm if lettered(c)]
    return sum(c in vocab for c in letters), len(letters)


def speak(folder: Path, text: str) -> tuple[list[float], int, tuple[int, int, int]]:
    import torch
    from transformers import VitsModel, VitsTokenizer

    torch.set_num_threads(int(os.environ.get("SCRIPTVOX_MMS_THREADS", "2")))
    tok = VitsTokenizer.from_pretrained(folder, local_files_only=True)
    model = VitsModel.from_pretrained(folder, local_files_only=True)
    if tok.is_uroman:
        import uroman

        text = uroman.Uroman().romanize_string(text, lcode=tok.language)
    text, changed = fit_to_vocab(text, tok.get_vocab())
    kept = (*kept_letters(tok, text), changed)
    torch.manual_seed(0)  # VITS samples its durations: one seed, the same audio for the same text.
    with torch.no_grad():
        wav = model(**tok(text, return_tensors="pt")).waveform[0]
    return wav.tolist(), model.config.sampling_rate, kept


@tool("tts.mms", network=False, cost="free", deterministic=True, timing="estimated",
      terms="local; Meta MMS-TTS weights CC BY-NC 4.0")
def synthesize(input: dict, ctx) -> dict:
    root = os.environ.get("SCRIPTVOX_MMS_MODELS", "")
    folder = Path(root) / input["voice"]
    if not (root and (folder / "model.safetensors").is_file()):
        raise ToolError(-32010, f"the MMS voice {input['voice']} is not installed: run `scriptvox setup voice-mms --lang <code>`")
    ctx.event("progress", done=0, total=1, explain=f"MMS {input['voice']} (local)")
    samples, rate, (kept, letters, changed) = speak(folder, input["text"])
    out = Path(input["out_dir"])
    audio, words_file = out / "voice.wav", out / "words.json"
    with wave.open(str(audio), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(b"".join(int(max(-1.0, min(1.0, s)) * 32767).to_bytes(2, "little", signed=True) for s in samples))
    words = spread_words(input["text"], len(samples) / rate)
    words_file.write_text(json.dumps(words, ensure_ascii=False), encoding="utf-8")
    return {"artifacts": {"audio": str(audio), "words": str(words_file)}, "timing": "estimated", "cost_usd": 0,
            "letters_kept": kept, "letters": letters, "letters_changed": changed}


if __name__ == "__main__":
    serve()
