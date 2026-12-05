"""Picture upscale, one picture, one process (docs/specs/upscale-image.md):

    python -m scriptvox_upscale --model FILE --size WxH  < rgb24 WxH > rgb24 (4W)x(4H)

The last stderr line is JSON: tiles, seconds. The picture goes through in tiles, so memory stays bounded on a large
picture; each tile has a margin that is cut off again, so no seam shows.

Own code. The network is RRDBNet as the ESRGAN paper describes it (Wang et al. 2018: 23 blocks of 3 dense blocks,
residual scale 0.2, two nearest-neighbour 2x steps), with the layer names of the published Real-ESRGAN x4plus
weights (BSD-3-Clause), so that file loads as it is. The file is a pickle: it is read with `weights_only=True`.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time

SCALE = 4


def tiles(w: int, h: int, size: int, margin: int) -> list[tuple[int, int, int, int, int, int]]:
    """Tiles of at most `size` px that cover the picture once: (x0, y0, x1, y1) of the part that is kept, and the
    left and top margin read around it (each tile reads up to `margin` px more on every side)."""
    out = []
    for y0 in range(0, h, size):
        for x0 in range(0, w, size):
            x1, y1 = min(x0 + size, w), min(y0 + size, h)
            out.append((x0, y0, x1, y1, min(margin, x0), min(margin, y0)))
    return out


def network():
    import torch
    from torch import nn

    def conv(i, o):
        return nn.Conv2d(i, o, 3, 1, 1)

    act = nn.LeakyReLU(0.2, inplace=True)

    class Dense(nn.Module):
        def __init__(self, f=64, g=32):
            super().__init__()
            for n in range(1, 5):
                setattr(self, f"conv{n}", conv(f + (n - 1) * g, g))
            self.conv5 = conv(f + 4 * g, f)

        def forward(self, x):
            xs = [x]
            for n in range(1, 5):
                xs.append(act(getattr(self, f"conv{n}")(torch.cat(xs, 1))))
            return self.conv5(torch.cat(xs, 1)) * 0.2 + x

    class Block(nn.Module):
        def __init__(self):
            super().__init__()
            self.rdb1, self.rdb2, self.rdb3 = Dense(), Dense(), Dense()

        def forward(self, x):
            return self.rdb3(self.rdb2(self.rdb1(x))) * 0.2 + x

    class Net(nn.Module):
        def __init__(self, blocks=23):
            super().__init__()
            self.conv_first = conv(3, 64)
            self.body = nn.Sequential(*[Block() for _ in range(blocks)])
            self.conv_body = conv(64, 64)
            self.conv_up1, self.conv_up2 = conv(64, 64), conv(64, 64)
            self.conv_hr, self.conv_last = conv(64, 64), conv(64, 3)

        def forward(self, x):
            up = nn.functional.interpolate
            f = self.conv_first(x)
            f = f + self.conv_body(self.body(f))
            f = act(self.conv_up1(up(f, scale_factor=2, mode="nearest")))
            f = act(self.conv_up2(up(f, scale_factor=2, mode="nearest")))
            return self.conv_last(act(self.conv_hr(f)))

    return Net()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True)
    ap.add_argument("--size", required=True)
    ap.add_argument("--tile", type=int, default=256)
    a = ap.parse_args()
    w, h = (int(v) for v in a.size.split("x"))

    import torch

    torch.set_num_threads(int(os.environ.get("SCRIPTVOX_UPSCALE_THREADS") or max(1, (os.cpu_count() or 2) // 2)))
    started = time.time()
    state = torch.load(a.model, map_location="cpu", weights_only=True)
    net = network()
    net.load_state_dict(state.get("params_ema", state.get("params", state)), strict=True)
    net.eval()

    raw = sys.stdin.buffer.read(w * h * 3)
    if len(raw) != w * h * 3:
        print(f"expected {w * h * 3} bytes on stdin, got {len(raw)}", file=sys.stderr)
        return 2
    img = torch.frombuffer(bytearray(raw), dtype=torch.uint8).view(h, w, 3).permute(2, 0, 1).float().div(255)
    out = torch.empty(3, h * SCALE, w * SCALE)
    parts = tiles(w, h, a.tile, 16)
    with torch.inference_mode():
        for x0, y0, x1, y1, ml, mt in parts:
            crop = img[:, y0 - mt : min(y1 + 16, h), x0 - ml : min(x1 + 16, w)].unsqueeze(0)
            r = net(crop)[0]
            ys, xs = mt * SCALE, ml * SCALE
            out[:, y0 * SCALE : y1 * SCALE, x0 * SCALE : x1 * SCALE] = r[
                :, ys : ys + (y1 - y0) * SCALE, xs : xs + (x1 - x0) * SCALE
            ]
    pix = out.clamp(0, 1).mul(255).round().byte().permute(1, 2, 0).contiguous()
    sys.stdout.buffer.write(pix.numpy().tobytes())
    sys.stdout.flush()
    print(json.dumps({"tiles": len(parts), "seconds": round(time.time() - started, 1)}), file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
