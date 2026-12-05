"""A talking head from one picture and a voice, on the CPU (docs/specs/presenter.md):

    python -m scriptvox_presenter --sadtalker DIR --checkpoints DIR --picture IN --audio WAV --out DIR [--threads N]
        writes DIR/presenter.mp4 (25 fps, the picture's size, the face moved to the voice, no sound);
        prints one JSON line on stderr at the end

Own code: a thin wrapper. The model and its steps are SadTalker (Apache-2.0, Tencent), unpacked by `setup presenter`
from a pinned archive into its own folder and run here unchanged, in this separate process. Its optional face
enhancer (GFPGAN) is never used, so the `gfpgan` package is not installed: an empty stand-in module answers its import.
"""
