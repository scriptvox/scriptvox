"""Depth maps, depth layers and depth camera moves, one process (docs/specs/depth.md):

    python -m scriptvox_depth --model F --image IN --out DIR [--layers N]
        writes DIR/<stem>.depth.png (16 bit) and, with --layers, DIR/<stem>.layer<k>.png and DIR/<stem>.layers.json;
        prints one JSON line
    python -m scriptvox_depth --model F --size WxH --clip  < bgr24 frames > gray frames (8 bit), the same count
    python -m scriptvox_depth --model F --image IN --size WxH --move NAME --seconds S --fps F [--layers N] [--focus X,Y]
        > bgr24 frames of the move
    python -m scriptvox_depth --model F --image IN --out DIR --turn DEG
        writes DIR/<stem>.turn.png and DIR/<stem>.turn-mask.png (the camera walked up to DEG degrees around the subject,
        > 0 to the left; white in the mask is what it newly sees); prints one JSON line

Depth is "nearness": the model gives relative inverse depth, so a larger value is nearer. Here 0 is the far end of
the picture and 1 (65535 in the PNG, 255 in a clip) the near end, after a cut at the 1st and 99th percentile.

Layers: the nearness is split into N bands by a 1D k-means (started at the quantiles). Layer 0 is the far band, filled
under every nearer band (cv2.inpaint), opaque, a clean plate. Layers 1 to N-1 are their band only, with a soft alpha.

Own code. The model steps follow the published preprocessing of Depth Anything V2 (DPT: short side to 518, a multiple
of 14, ImageNet mean and std).
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

MEAN = (0.485, 0.456, 0.406)
STD = (0.229, 0.224, 0.225)


class Depth:
    def __init__(self, model: Path):
        import onnxruntime as ort

        opts = ort.SessionOptions()
        opts.log_severity_level = 3
        opts.intra_op_num_threads = 2
        opts.inter_op_num_threads = 1
        self.s = ort.InferenceSession(str(model), opts, providers=["CPUExecutionProvider"])
        self.name = self.s.get_inputs()[0].name

    def raw(self, bgr):
        """Relative inverse depth at the picture's size (larger is nearer)."""
        import cv2
        import numpy as np

        h, w = bgr.shape[:2]
        k = 518 / min(h, w)
        th, tw = (max(14, round(h * k / 14) * 14), max(14, round(w * k / 14) * 14))
        x = cv2.resize(cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB), (tw, th), interpolation=cv2.INTER_CUBIC)
        x = (x.astype(np.float32) / 255.0 - np.array(MEAN, np.float32)) / np.array(STD, np.float32)
        out = self.s.run(None, {self.name: x.transpose(2, 0, 1)[None]})[0]
        return cv2.resize(out.reshape(out.shape[-2:]).astype(np.float32), (w, h), interpolation=cv2.INTER_CUBIC)


def nearness(d, lo=None, hi=None):
    """0 far to 1 near, cut at the 1st and 99th percentile (or the given range)."""
    import numpy as np

    if lo is None:
        lo, hi = np.percentile(d, [1, 99])
    return np.clip((d - lo) / max(hi - lo, 1e-6), 0, 1).astype(np.float32)


def thresholds(n, k: int):
    """The k-1 borders between k bands of nearness: a 1D k-means started at the quantiles, then each border moved to
    the emptiest nearness near it (at most 0.08 away), so that a border cuts through as few things as it can."""
    import numpy as np

    v = n[:: max(1, n.shape[0] // 256), :: max(1, n.shape[1] // 256)].ravel()
    c = np.quantile(v, (np.arange(k) + 0.5) / k)
    for _ in range(30):
        lab = np.argmin(np.abs(v[:, None] - c[None, :]), axis=1)
        new = np.array([v[lab == i].mean() if np.any(lab == i) else c[i] for i in range(k)])
        if np.allclose(new, c):
            break
        c = np.sort(new)
    hist = np.convolve(np.histogram(v, 200, (0, 1))[0], np.ones(9) / 9, "same")
    out = []
    for i in range(k - 1):
        m = (c[i] + c[i + 1]) / 2
        lo, hi = max(int((m - 0.08) * 200), int(c[i] * 200) + 1), min(int((m + 0.08) * 200), int(c[i + 1] * 200) - 1)
        out.append(float((lo + np.argmin(hist[lo : hi + 1]) + 0.5) / 200) if hi > lo else float(m))
    return out


def ramp(n, t, soft=0.03):
    import numpy as np

    return np.clip((n - t) / soft + 0.5, 0, 1)


def layers(bgr, n, k: int):
    """[(rgba uint8, near_from, near_to, share)], far first. Layer 0 is filled under the nearer bands, opaque."""
    import cv2
    import numpy as np

    ts = thresholds(n, k)
    edges = [0.0, *ts, 1.0]
    h, w = n.shape
    out = []
    # The far plate: the nearer bands (grown a little, so no edge colour stays) filled from around them, at most
    # 512 px wide for speed, then scaled back.
    near = (n >= ts[0]).astype(np.uint8) * 255
    grow = max(3, round(min(h, w) * 0.015)) | 1
    near = cv2.dilate(near, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (grow, grow)))
    f = min(1.0, 512 / max(h, w))
    small = cv2.resize(bgr, (max(1, round(w * f)), max(1, round(h * f))), interpolation=cv2.INTER_AREA)
    mask = cv2.resize(near, small.shape[1::-1], interpolation=cv2.INTER_NEAREST)
    fill = cv2.resize(cv2.inpaint(small, mask, 7, cv2.INPAINT_TELEA), (w, h), interpolation=cv2.INTER_CUBIC)
    fill = cv2.GaussianBlur(fill, (0, 0), 2 / f)
    m = cv2.GaussianBlur(near.astype(np.float32) / 255, (0, 0), 2)[..., None]
    plate = (bgr * (1 - m) + fill * m).astype(np.uint8)
    out.append((np.dstack([plate, np.full((h, w), 255, np.uint8)]), 0.0, edges[1], float(np.mean(n < ts[0]))))
    for i in range(1, k):
        a = ramp(n, edges[i]) * (1 - ramp(n, edges[i + 1]) if i + 1 < k else 1)
        a = cv2.GaussianBlur(a.astype(np.float32), (0, 0), 1)
        share = float(np.mean((n >= edges[i]) & (n < edges[i + 1] if i + 1 < k else True)))
        out.append((np.dstack([bgr, (a * 255).round().astype(np.uint8)]), edges[i], edges[i + 1], share))
    return out


def cover(bgr, w: int, h: int):
    """Scale to fill WxH and cut the middle, as the renderer does with a picture."""
    import cv2

    ih, iw = bgr.shape[:2]
    k = max(w / iw, h / ih)
    s = cv2.resize(bgr, (max(w, round(iw * k)), max(h, round(ih * k))), interpolation=cv2.INTER_AREA if k < 1 else cv2.INTER_CUBIC)
    y, x = (s.shape[0] - h) // 2, (s.shape[1] - w) // 2
    return s[y : y + h, x : x + w]


def smooth(t: float) -> float:
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


def place(name: str, z: float, e: float, w: int, h: int):
    """(scale, dx, dy) of a layer at nearness z (0 far, 1 near) at eased time e, for a move."""
    if name == "dolly_zoom":
        # The vertigo look: the near layer keeps its size, the far one grows 25 percent behind it.
        return 1 + 0.25 * (1 - z) * e, 0.0, 0.0
    if name == "dolly_in":
        # The camera walks in: everything grows, the near layer most (20 percent), the far one least (5 percent).
        return 1 + (0.05 + 0.15 * z) * e, 0.0, 0.0
    # parallax: the camera slides; near and far move opposite ways around the middle, near pushes in a little.
    return 1.08 * (1 + 0.04 * z * e), w * 0.03 * (z - 0.5) * 2 * (1 - 2 * e), 0.0


def move(depth: Depth, img, name, w, h, seconds, fps, k, focus):
    import cv2
    import numpy as np

    bgr = cover(img, w, h)
    n = nearness(depth.raw(bgr))
    ls = layers(bgr, n, k)
    if focus is None:
        # The middle of the nearest band, kept away from the edges.
        ys, xs = np.nonzero(n >= ls[-1][1])
        cx, cy = (xs.mean() / w, ys.mean() / h) if len(xs) else (0.5, 0.5)
        focus = (min(max(cx, 0.3), 0.7), min(max(cy, 0.3), 0.7))
    cx, cy = focus[0] * w, focus[1] * h
    frames = max(1, round(seconds * fps))
    span = max(1, frames - 1)
    pre = [(lay[..., :3].astype(np.float32), lay[..., 3:].astype(np.float32) / 255) for lay, *_ in ls]
    out = sys.stdout.buffer
    for f in range(frames):
        e = smooth(f / span)
        acc = None
        for i, (rgb, a) in enumerate(pre):
            s, dx, dy = place(name, i / (k - 1), e, w, h)
            m = np.float32([[s, 0, cx - s * cx + dx], [0, s, cy - s * cy + dy]])
            border = cv2.BORDER_REFLECT if i == 0 else cv2.BORDER_CONSTANT
            c = cv2.warpAffine(rgb, m, (w, h), flags=cv2.INTER_LINEAR, borderMode=border)
            if acc is None:
                acc = c
                continue
            al = cv2.warpAffine(a, m, (w, h), flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_CONSTANT)[..., None]
            acc = acc * (1 - al) + c * al
        out.write(np.clip(acc + 0.5, 0, 255).astype(np.uint8).tobytes())
    out.flush()
    print(json.dumps({"frames": frames, "layers": k, "focus": [round(focus[0], 3), round(focus[1], 3)]}), file=sys.stderr)


HOLES_CAP = 0.2  # the largest share of the picture the fill model may draw; the turn steps down until it fits
TURN_MIN = 25.0  # the floor, the turn of 4 Dec: a picture whose gaps pass the cap even here still turns this far


def snap_steps(disp, px):
    """At a depth step, give each pixel the near or the far value around it (25x25), whichever is closer. The model's
    soft edges give the pixels of a step depths in between, which the warp throws into the gap as dots and thin
    curtains (the dotted outline of the 4 Dec runs) and which split a thin object in two. A step is where the depth
    changes by more than 4 px of parallax within 9 px, and that change is most of the change within 25 px; a smooth
    slope (a floor, a road) changes as much again over the larger window, so it is kept. The tails of a soft step,
    4 px around it, are snapped too."""
    import cv2
    import numpy as np

    k9, k25 = np.ones((9, 9), np.uint8), np.ones((25, 25), np.uint8)
    r9 = cv2.dilate(disp, k9) - cv2.erode(disp, k9)
    hi, lo = cv2.dilate(disp, k25), cv2.erode(disp, k25)
    core = (r9 * px > 4) & (r9 > 0.6 * (hi - lo))
    step = cv2.dilate(core.astype(np.uint8), k9) > 0
    snapped = np.where(disp - lo > hi - disp, hi, lo)
    return np.where(step, snapped, disp).astype(np.float32)


def prefill(img, mask, tdisp, px):
    """Each row of a gap is filled from its far side, mirrored over the kept run beside it (the texture of what stands
    behind), never from the near object on its other side; then softened up and down, so rows do not show as stripes.
    A gap at the frame edge takes its one side."""
    import cv2
    import numpy as np

    def same(seg):
        """How many pixels from the gap stay at the depth of the first (a thin pole behind them is not mirrored in)."""
        off = np.abs(seg - seg[0]) * px > 2 if len(seg) else seg
        return max(int(np.argmax(off)) if off.any() else len(seg), 1)

    out = img.copy()
    w = mask.shape[1]
    for y in np.nonzero(mask.any(1))[0]:
        m = mask[y] > 0
        d = np.diff(np.concatenate(([0], m.view(np.int8), [0])))
        starts, ends = np.nonzero(d == 1)[0], np.nonzero(d == -1)[0]
        # The kept runs between the gaps: (start, end) of the one left of each gap and the one right of it.
        kept_l = np.concatenate(([0], ends))[: len(starts)]
        kept_r = np.concatenate((starts[1:], [w]))
        for x0, x1, kl, kr in zip(starts, ends, kept_l, kept_r):
            left = tdisp[y, x0 - 1] if x0 > 0 else np.inf
            right = tdisp[y, x1] if x1 < w else np.inf
            i = np.arange(x1 - x0)
            if left <= right:  # the left is farther: mirror the kept pixels left of the gap at its depth
                seg = tdisp[y, kl:x0][::-1]
                src = x0 - 1 - (i % same(seg))
            else:
                src = x1 + (i[::-1] % same(tdisp[y, x1:kr]))
            out[y, x0:x1] = img[y, np.clip(src, 0, w - 1)]
    soft = cv2.blur(out, (1, 9))
    return np.where(mask[..., None] > 0, soft, out)


def warp(bgr, n, deg: float, zoom: float):
    """One warp of `turn`: (picture, gap mask, gap share, parallax). Parallax: the 99th percentile of how far a kept
    pixel moved against the subject, as a share of the width (measured on the warp)."""
    import cv2
    import numpy as np

    h, w = bgr.shape[:2]
    f = 0.5 * w / np.tan(np.radians(55) / 2)  # a 55 degree lens
    t = np.radians(deg)
    # Disparity 1 at the subject (the median nearness of the middle half), the camera pivots around it at distance 1.
    # The depth is relative, so its scale is set: at 25 degrees the largest parallax against the subject is 18
    # percent of the width (the shape of the first turn, 4 Dec). A larger turn then moves near things farther.
    n_p = float(np.median(n[h // 4 : 3 * h // 4, w // 4 : 3 * w // 4]))
    k = 0.18 * w / (f * np.sin(np.radians(25)) * max(1 - n_p, n_p, 1e-3))
    px = f * abs(np.sin(t))  # pixels of parallax per unit of disparity
    disp = snap_steps(np.clip(1 + k * (n - n_p), 0.15, None).astype(np.float32), px)
    # Pixels on the far side of a step are a mix of near and far colours: drop them, the fill draws them again. The
    # near side keeps its own pixels, so a thin object (a lamp) stays whole.
    edge = (cv2.dilate(disp, np.ones((5, 5), np.uint8)) - disp) * px > 3
    c = np.array([-np.sin(t), 0, 1 - np.cos(t)])
    r = np.array([[np.cos(t), 0, np.sin(t)], [0, 1, 0], [-np.sin(t), 0, np.cos(t)]])  # columns: the new camera axes
    ss = 2  # each pixel splats as 4, against cracks
    big = cv2.resize(bgr, (w * ss, h * ss), interpolation=cv2.INTER_CUBIC)
    z = cv2.resize(1 / disp, (w * ss, h * ss), interpolation=cv2.INTER_NEAREST)
    eb = cv2.resize(edge.astype(np.uint8), (w * ss, h * ss), interpolation=cv2.INTER_NEAREST).astype(bool)
    v, u = np.mgrid[0 : h * ss, 0 : w * ss].astype(np.float32)
    u, v = (u + 0.5) / ss, (v + 0.5) / ss
    p = np.stack([(u - w / 2) / f * z, (v - h / 2) / f * z, z], -1).reshape(-1, 3)
    q = (p - c) @ r
    zq = np.maximum(q[:, 2], 1e-3)
    fu = zoom * f * q[:, 0] / zq + w / 2 - 0.5
    nu = np.round(fu).astype(np.int64)
    nv = np.round(zoom * f * q[:, 1] / zq + h / 2 - 0.5).astype(np.int64)
    ok = (q[:, 2] > 1e-3) & ~eb.ravel() & (nu >= 0) & (nu < w) & (nv >= 0) & (nv < h)
    idx = np.nonzero(ok)[0]
    idx = idx[np.argsort(q[idx, 2], kind="stable")]  # nearest first: it wins its pixel
    _, first = np.unique(nv[idx] * w + nu[idx], return_index=True)
    keep = idx[first]
    shift = fu[keep] - (zoom * (u.ravel()[keep] - w / 2) + w / 2 - 0.5)
    parallax = float(np.percentile(np.abs(shift - np.median(shift)), 99)) / w if len(keep) else 0.0
    img = np.zeros((h * w, 3), np.uint8)
    hole = np.full(h * w, 255, np.uint8)
    tdisp = np.full(h * w, 1e6, np.float32)
    img[nv[keep] * w + nu[keep]] = big.reshape(-1, 3)[keep]
    hole[nv[keep] * w + nu[keep]] = 0
    tdisp[nv[keep] * w + nu[keep]] = 1 / zq[keep]
    img, hole, tdisp = img.reshape(h, w, 3), hole.reshape(h, w), tdisp.reshape(h, w)
    # Pinholes (under 5 px) are closed here; the rest is the mask, grown so the image model draws it, but only over
    # pixels at the far depth around the hole: a near object next to a gap stays out of the mask.
    holes = cv2.morphologyEx(hole, cv2.MORPH_OPEN, np.ones((5, 5), np.uint8))
    pin = (hole > 0) & (holes == 0)
    img = cv2.inpaint(img, pin.astype(np.uint8) * 255, 3, cv2.INPAINT_TELEA)
    tdisp = np.where(pin, cv2.erode(tdisp, np.ones((3, 3), np.uint8)), tdisp)  # a pinhole takes its far neighbour
    far = cv2.erode(tdisp, np.ones((15, 15), np.uint8))  # the farthest disparity nearby (a hole counts as near)
    grown = cv2.dilate(holes, np.ones((15, 15), np.uint8)) > 0
    near = grown & (holes == 0) & ((tdisp - far) * px > 1.5)
    mask = ((grown & ~near) | (holes > 0)).astype(np.uint8) * 255
    # Kept pixels the warp threw into a gap (a soft edge, a speck, a line 1 or 2 px wide) are the dotted outline when
    # left in: they join the mask, by a 3x3 close and by size (pieces under 40 px). A thin object of the picture
    # (a pole, a lamp) is wider than that once its depth is snapped, and stays.
    mask = cv2.morphologyEx(mask, cv2.MORPH_CLOSE, np.ones((3, 3), np.uint8))
    _, lab, st, _ = cv2.connectedComponentsWithStats((mask == 0).astype(np.uint8), connectivity=4)
    mask[(st[lab, cv2.CC_STAT_AREA] < 40) & (mask == 0)] = 255
    img = prefill(img, mask, np.where(mask > 0, np.inf, tdisp), px)
    return img, mask, float((mask > 0).mean()), parallax


def turn(depth: Depth, path: Path, out: Path, deg: float, zoom: float = 1.12):
    """The picture seen from a camera that walked up to `deg` degrees around the subject (> 0: to the left, looking
    back right), by depth. The turn steps down by 5 degrees until the gaps it opens are at most HOLES_CAP of the
    picture, never under TURN_MIN (the 4 Dec turn): a scene with gentle depth turns farther than one with a large near object. Writes
    <stem>.turn.png (gaps pre-filled from their far side) and <stem>.turn-mask.png (white: the gaps, where the new
    camera sees what the old one did not), prints one JSON line with the turn reached."""
    import cv2

    bgr = cv2.imread(str(path), cv2.IMREAD_COLOR)
    if bgr is None:
        print(json.dumps({"error": f"cannot read {path}"}), file=sys.stderr)
        sys.exit(3)
    n = nearness(depth.raw(bgr))
    sign, d = (1.0 if deg >= 0 else -1.0), abs(deg)
    while True:
        img, mask, holes, parallax = warp(bgr, n, sign * d, zoom)
        if holes <= HOLES_CAP or d - 5 < TURN_MIN:
            break
        d -= 5
    out.mkdir(parents=True, exist_ok=True)
    wp, mp = out / f"{path.stem}.turn.png", out / f"{path.stem}.turn-mask.png"
    cv2.imwrite(str(wp), img)
    cv2.imwrite(str(mp), mask)
    print(json.dumps({"turn": str(wp), "mask": str(mp), "degrees": d, "asked": abs(deg),
                      "parallax": round(parallax, 4), "holes": round(holes, 4)}))


def picture(depth: Depth, path: Path, out: Path, k: int):
    import cv2
    import numpy as np

    bgr = cv2.imread(str(path), cv2.IMREAD_COLOR)
    if bgr is None:
        print(json.dumps({"error": f"cannot read {path}"}), file=sys.stderr)
        sys.exit(3)
    raw = depth.raw(bgr)
    n = nearness(raw)
    out.mkdir(parents=True, exist_ok=True)
    stem = path.stem
    dp = out / f"{stem}.depth.png"
    cv2.imwrite(str(dp), (n * 65535).round().astype(np.uint16))
    res = {"depth": str(dp), "width": bgr.shape[1], "height": bgr.shape[0], "bits": 16, "nearness": "0 is far, 1 (65535) is near"}
    if k:
        rows = []
        for i, (rgba, a, b, share) in enumerate(layers(bgr, n, k)):
            f = out / f"{stem}.layer{i}.png"
            cv2.imwrite(str(f), rgba)
            rows.append({"index": i, "file": str(f), "near_from": round(float(a), 4), "near_to": round(float(b), 4),
                         "share": round(share, 4), "filled": i == 0})
        lj = out / f"{stem}.layers.json"
        lj.write_text(json.dumps({"source": str(path), "nearness": res["nearness"], "layers": rows}, indent=2))
        res["layers"] = rows
        res["layers_json"] = str(lj)
    print(json.dumps(res))


def clip(depth: Depth, w: int, h: int):
    import numpy as np

    size = w * h * 3
    inp, out = sys.stdin.buffer, sys.stdout.buffer
    lo = hi = None
    n = 0
    while True:
        buf = inp.read(size)
        if len(buf) < size:
            break
        d = depth.raw(np.frombuffer(buf, np.uint8).reshape(h, w, 3))
        # A running range, so the shade of a thing does not jump from frame to frame.
        a, b = np.percentile(d, [1, 99])
        lo, hi = (a, b) if lo is None else (0.9 * lo + 0.1 * a, 0.9 * hi + 0.1 * b)
        out.write((nearness(d, lo, hi) * 255).round().astype(np.uint8).tobytes())
        n += 1
    out.flush()
    print(json.dumps({"frames": n}), file=sys.stderr)


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--model", required=True, type=Path)
    p.add_argument("--image", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--layers", type=int, default=0)
    p.add_argument("--size")
    p.add_argument("--clip", action="store_true")
    p.add_argument("--move", choices=["dolly_zoom", "dolly_in", "parallax"])
    p.add_argument("--seconds", type=float)
    p.add_argument("--fps", type=float)
    p.add_argument("--focus")
    p.add_argument("--turn", type=float)
    a = p.parse_args()
    depth = Depth(a.model)
    if a.turn is not None:
        return turn(depth, a.image, a.out, a.turn)
    if a.clip:
        w, h = (int(x) for x in a.size.split("x"))
        return clip(depth, w, h)
    if a.move:
        import cv2

        w, h = (int(x) for x in a.size.split("x"))
        img = cv2.imread(str(a.image), cv2.IMREAD_COLOR)
        if img is None:
            print(json.dumps({"error": f"cannot read {a.image}"}), file=sys.stderr)
            sys.exit(3)
        focus = tuple(float(v) for v in a.focus.split(",")) if a.focus else None
        return move(depth, img, a.move, w, h, a.seconds, a.fps, max(2, a.layers or 3), focus)
    picture(depth, a.image, a.out, a.layers)


if __name__ == "__main__":
    main()
