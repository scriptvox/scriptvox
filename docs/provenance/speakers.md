# Speaker labels (`crates/scriptvox-speakers`): learned from BaoCut, built from public specifications

Licence backlog row 7 (`docs/plan/LICENCE-REWRITE.md`), owner rule of 8 Dec 2026.

Read on 11 Dec 2026: BaoCut, https://github.com/JimLiu/baocut, commit `daf23e92`, BaoCut Community License (source-available): `crates/model-runtime/src/diarize.rs`, `backend/candle/{pyannote,wespeaker}.rs` (headers and structure) and `speech/speaker_projection.rs` (function names and tests). We learned that local speaker labels work in Rust on candle with pyannote segmentation, WeSpeaker voice prints and clustering, numbered by first appearance, with short label flicker smoothed away.

Written from: the WeSpeaker ResNet architecture (`wespeaker/models/resnet.py`, https://github.com/wenet-e2e/wespeaker, commit `9fecd6cb`, Apache-2.0), pyannote's fbank settings (`pyannote/audio/models/embedding/wespeaker/__init__.py`, https://github.com/pyannote/pyannote-audio, commit `8edacbbf`, MIT) and the Kaldi fbank definition. The weights are `pyannote/wespeaker-voxceleb-resnet34-LM` (CC-BY-4.0), downloaded at run time, not in the tree. No line of BaoCut was copied; our FFT, fbank, network and pooling code is our own.
