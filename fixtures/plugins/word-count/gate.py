#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""A ScriptVox gate plugin: JSON in on stdin, one scriptvox.result/v1 envelope out on stdout.

Reads <run_dir>/captions.srt and warns when a caption page (one cue) has more than max_words words.
"""
import json
import os
import sys


def answer(ok, findings=(), error=None, **extra):
    out = {"schema": "scriptvox.result/v1", "ok": ok, "status": "ok" if ok else "error",
           "command": "word-count", "findings": list(findings), "error": error}
    out.update(extra)
    print(json.dumps(out))


def cues(text):
    """The text lines of each SRT cue."""
    for block in text.replace("\r\n", "\n").strip().split("\n\n"):
        lines = block.split("\n")
        if len(lines) >= 3 and "-->" in lines[1]:
            yield lines[0], " ".join(lines[2:])


def main():
    inp = json.load(sys.stdin)
    limit = int(inp.get("max_words", 8))
    srt = os.path.join(inp["run_dir"], "captions.srt")
    try:
        text = open(srt, encoding="utf-8").read()
    except OSError as e:
        answer(False, error={"code": "NO_CAPTIONS", "message": f"{srt}: {e.strerror}",
                             "fix": "Make the run with captions on.", "retryable": False, "retry_after_s": None})
        return
    pages = list(cues(text))
    long = [(n, len(t.split())) for n, t in pages if len(t.split()) > limit]
    if long:
        f = {"gate": "words_per_page", "status": "warn",
             "detail": f"{len(long)} of {len(pages)} caption pages have more than {limit} words "
                       f"(cue {', cue '.join(f'{n}: {w}' for n, w in long[:5])})",
             "fix": "Shorter sentences in the script, or split the cues with `scriptvox captions`."}
    else:
        f = {"gate": "words_per_page", "status": "pass",
             "detail": f"{len(pages)} caption pages, each at most {limit} words"}
    answer(True, [f], metrics={"pages": len(pages), "over": len(long)})


if __name__ == "__main__":
    main()
