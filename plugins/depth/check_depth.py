"""Checks of the depth plugin with no model: the turn (`--turn`, edit-image --angle from_left|from_right) with a
stand-in depth on the repo's fixture photos, and the layer sizes of the depth push in (`dolly_in`). Run by `just test`:

    uv run --frozen --project plugins/depth python plugins/depth/check_depth.py [plugin __main__.py]

Scene: alpine-ridge as the far ground (nearness rising to the bottom), an ellipse of forest-trail as a near object and a
thin white pole, with the soft depth edges of a depth model (a 3 px blur). Landscape: alpine-ridge with only the
ground's depth. Numbers of 5 Dec 2026 in docs/specs/edit-image.md (the plugin of 4 Dec: seam 60 and 62, the pole in
2 pieces, a dark gap of 13.5 percent)."""

import contextlib
import importlib.util
import io
import json
import sys
import tempfile
from pathlib import Path

import cv2
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
PLUGIN = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "plugins/depth/scriptvox_depth/__main__.py"
W, H = 512, 344


class Stub:
    def __init__(self, n):
        self.n = n

    def raw(self, bgr):
        return self.n.copy()


def photo(name):
    return cv2.resize(cv2.imread(str(ROOT / f"fixtures/photos/{name}.jpg")), (W, H), interpolation=cv2.INTER_AREA)


def scene():
    bg, fg = photo("alpine-ridge"), photo("forest-trail")
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    ell = ((((xx - 0.42 * W) / (0.13 * W)) ** 2 + ((yy - 0.75 * H) / (0.42 * H)) ** 2) < 1).astype(np.float32)
    pole = ((np.abs(xx - 0.75 * W) < 3) & (yy > 0.25 * H)).astype(np.float32)
    a = cv2.GaussianBlur(ell, (0, 0), 1.0)[..., None]
    ap = cv2.GaussianBlur(pole, (0, 0), 0.7)[..., None]
    img = (bg * (1 - a) + fg * a) * (1 - ap) + 240 * ap
    n = np.where(ell > 0, 0.9, np.where(pole > 0, 0.7, 0.35 * yy / H)).astype(np.float32)
    return np.clip(img + 0.5, 0, 255).astype(np.uint8), cv2.GaussianBlur(n, (0, 0), 3.0)


def landscape():
    return photo("alpine-ridge"), np.repeat((np.arange(H, dtype=np.float32) / H)[:, None], W, 1)


def seam(mask):
    """Kept pixels among gap pixels (at least 15 of their 5x5 neighbours are gap): the dots and thin curtains a warp
    leaves at a depth edge, per 1000 pixels of gap border."""
    m = (mask > 0).astype(np.float32)
    sliver = (m == 0) & (cv2.blur(m, (5, 5)) * 25 >= 15)
    border = (cv2.dilate(mask, np.ones((3, 3), np.uint8)) > 0) & (mask == 0)
    return 1000 * float(sliver.sum()) / max(int(border.sum()), 1)


def pole_pieces(img):
    """White runs in the rows of the pole's middle (the median): a thin object that splits shows 2."""
    runs = []
    for y in range(int(0.45 * H), int(0.85 * H), 8):
        white = (img[y].min(-1) > 200).astype(np.int8)
        runs.append(int((np.diff(np.concatenate(([0], white))) == 1).sum()))
    return int(np.median(runs))


def run(mod, img, n, deg, tmp):
    p = Path(tmp) / "in.png"
    cv2.imwrite(str(p), img)
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        mod.turn(Stub(n), p, Path(tmp) / f"o{deg}", deg)
    r = json.loads(buf.getvalue().strip().splitlines()[-1])
    return r, cv2.imread(r["turn"]), cv2.imread(r["mask"], cv2.IMREAD_GRAYSCALE)


def main():
    spec = importlib.util.spec_from_file_location("scriptvox_depth_main", PLUGIN)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    bad = []
    with tempfile.TemporaryDirectory() as tmp:
        img, n = scene()
        for deg in (40.0, -40.0):
            r, out, mask = run(mod, img, n, deg, tmp)
            s, pieces = seam(mask), pole_pieces(out)
            dark = float((out[mask > 0].max(-1) < 90).mean())  # the near object's dark trunks pulled into the gap
            print(json.dumps({"scene": deg, **{k: r.get(k) for k in ("degrees", "parallax", "holes")},
                              "seam": round(s, 1), "pole_pieces": pieces, "dark_gap": round(dark, 3)}))
            if s > 15:
                bad.append(f"scene {deg}: seam {s:.1f} per 1000 border pixels (at most 15)")
            if pieces != 1:
                bad.append(f"scene {deg}: the pole is in {pieces} pieces")
            if dark > 0.1:
                bad.append(f"scene {deg}: {dark:.0%} of the gap is dark, pulled from the near object")
            # The turn steps down from 40 while the gaps pass a fifth of the picture, never under the 25 of 4 Dec.
            if not (25 <= r.get("degrees", 0) <= 40) or (r["degrees"] > 25 and r["holes"] > 0.2 + 1e-6):
                bad.append(f"scene {deg}: turned {r.get('degrees')} degrees with gaps {r['holes']}")
        img, n = landscape()
        r, out, mask = run(mod, img, n, 40.0, tmp)
        print(json.dumps({"landscape": 40.0, **{k: r.get(k) for k in ("degrees", "parallax", "holes")}}))
        if not (r.get("degrees", 0) >= 30 and r.get("parallax", 0) >= 0.25):
            bad.append(f"landscape: a gentle depth turned only {r.get('degrees')} degrees, parallax {r.get('parallax')}")
    # dolly_in: every layer grows from 1, the near one most, so near things come closer faster than far ones.
    if hasattr(mod, "place"):
        far, near = (mod.place("dolly_in", z, 1.0, W, H)[0] for z in (0.0, 1.0))
        start = mod.place("dolly_in", 1.0, 0.0, W, H)[0]
        print(json.dumps({"dolly_in": {"far": far, "near": near, "start": start}}))
        if not (start == 1.0 and 1.0 < far < near <= 1.25):
            bad.append(f"dolly_in: far {far}, near {near}, start {start}")
    for b in bad:
        print("FAIL:", b)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
