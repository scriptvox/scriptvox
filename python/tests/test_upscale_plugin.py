"""The upscale plugin's tiles cover the picture once, with margins inside it. No model and no torch needed."""

import importlib.util
from pathlib import Path

PLUGIN = Path(__file__).parents[2] / "plugins/upscale/scriptvox_upscale/__main__.py"


def load():
    spec = importlib.util.spec_from_file_location("upscale_plugin", PLUGIN)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def test_tiles_cover_every_pixel_once():
    tiles = load().tiles
    for w, h, size in [(160, 160, 256), (513, 300, 256), (1024, 1024, 256), (7, 5, 2)]:
        seen = [[0] * w for _ in range(h)]
        for x0, y0, x1, y1, ml, mt in tiles(w, h, size, 16):
            assert 0 <= ml <= 16 and 0 <= mt <= 16 and x0 - ml >= 0 and y0 - mt >= 0
            assert x1 - x0 <= size and y1 - y0 <= size
            for y in range(y0, y1):
                for x in range(x0, x1):
                    seen[y][x] += 1
        assert all(c == 1 for row in seen for c in row), (w, h, size)
