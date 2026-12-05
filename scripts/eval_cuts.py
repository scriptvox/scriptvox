#!/usr/bin/env python3
"""Shot cut accuracy of `scriptvox analyze` on a labelled set made here (docs/specs/analyze-cut-eval.md).

python3 -I scripts/eval_cuts.py <scriptvox binary> <ffmpeg> <work folder> [threshold]

The set is our own: 12 shots drawn by FFmpeg's test sources (moving patterns, noise, gradients, a pan over a still),
joined by hard cuts and by fades and dissolves. All are shot boundaries, as in shot-boundary benchmarks: a hard cut is
found when a cut is within 0.25 s of it, a fade or a dissolve when a cut falls inside its span (0.3 s of slack). A
found cut near no boundary is extra. Prints one JSON line.
Nothing is downloaded; the same arguments give the same numbers.
"""

import json
import subprocess
import sys
from pathlib import Path

# (source, joined to the next one by): cut, fade (through black) or dissolve. Each shot is 3 s at 30 fps, 640x360.
SHOTS = [
    ("testsrc2=s=640x360:r=30", "cut"),
    ("mandelbrot=s=640x360:r=30", "cut"),
    ("cellauto=s=640x360:r=30:rule=110", "dissolve"),
    ("gradients=s=640x360:r=30:speed=0.02", "cut"),
    ("smptehdbars=s=640x360:r=30", "cut"),
    ("life=s=640x360:r=30:mold=10:ratio=0.2", "fade"),
    ("rgbtestsrc=s=640x360:r=30", "cut"),
    ("testsrc=s=640x360:r=30", "dissolve"),
    ("gradients=s=640x360:r=30:speed=0.05:c0=red:c1=blue", "cut"),
    ("color=c=#335577:s=640x360:r=30,noise=alls=40:allf=t", "cut"),
    ("mandelbrot=s=640x360:r=30:start_scale=0.5", "fade"),
    ("testsrc2=s=1280x720:r=30,crop=640:360:'t*100':'t*40'", "end"),
]
LEN = 3.0
XF = 0.6


def run(cmd):
    subprocess.run(cmd, check=True, capture_output=True)


def main() -> None:
    svx, ff, work = sys.argv[1], sys.argv[2], Path(sys.argv[3])
    threshold = sys.argv[4] if len(sys.argv) > 4 else None
    work.mkdir(parents=True, exist_ok=True)
    parts = []
    for i, (src, _) in enumerate(SHOTS):
        p = work / f"s{i:02d}.mp4"
        if not p.is_file():
            run([ff, "-v", "error", "-y", "-f", "lavfi", "-i", f"{src}", "-t", str(LEN), "-vf", "format=yuv420p,setsar=1",
                 "-c:v", "libx264", "-preset", "veryfast", str(p)])
        parts.append(p)
    # One graph joins them: a hard cut is a plain concat; a fade or a dissolve is an xfade of XF seconds.
    inputs, graph, label, t, cuts, soft = [], [], "[n0]", LEN, [], []
    for i, p in enumerate(parts):
        inputs += ["-i", str(p)]
        # One time base, rate and format for every shot: xfade needs them equal.
        graph.append(f"[{i}:v]fps=30,format=yuv420p,setsar=1,settb=1/30[n{i}]")
    for i, (_, join) in enumerate(SHOTS[:-1]):
        nxt = f"[n{i + 1}]"
        out = f"[j{i}]"
        if join == "cut":
            graph.append(f"{label}{nxt}concat=n=2:v=1:a=0,settb=1/30{out}")
            cuts.append(t)
            t += LEN
        else:
            kind = "fadeblack" if join == "fade" else "dissolve"
            graph.append(f"{label}{nxt}xfade=transition={kind}:duration={XF}:offset={t - XF:.3f}{out}")
            soft.append(t - XF / 2)
            t += LEN - XF
        label = out
    video = work / "set.mp4"
    run([ff, "-v", "error", "-y", *inputs, "-filter_complex", ";".join(graph), "-map", label,
         "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", str(video)])
    args = [svx, "analyze", str(video), "--json"] + (["--threshold", threshold] if threshold else [])
    v = json.loads(subprocess.run(args, capture_output=True, text=True, check=True).stdout)
    found = [s["start"] for s in v["shot_list"][1:]]
    near = [(c, 0.25) for c in cuts] + [(s, XF / 2 + 0.3) for s in soft]
    hit = [b for b in near if any(abs(f - b[0]) <= b[1] for f in found)]
    good = [f for f in found if any(abs(f - b[0]) <= b[1] for b in near)]
    print(json.dumps({
        "boundaries": len(near), "hard_cuts": len(cuts), "soft_joins": len(soft), "found": len(found),
        "recall": round(len(hit) / len(near), 3), "precision": round(len(good) / max(1, len(found)), 3),
        "threshold": threshold or "default",
        "missed": [round(b[0], 2) for b in near if b not in hit],
        "extra": [round(f, 2) for f in found if f not in good],
    }))


if __name__ == "__main__":
    main()
