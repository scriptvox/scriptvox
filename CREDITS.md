# Credits and prior art

ScriptVox stands on the work of others. This file names the projects we learned from and the components we use.

## Prior art (ideas only, no code)

We studied these projects and their issue trackers to learn what users need. No code, prompt or text from them is in ScriptVox.

- **OpenMontage** (AGPL-3.0): agent-driven video production, and the budget and slideshow-risk ideas.
- **ComfyUI** (GPL-3.0): workflows saved inside the output file.
- **Remotion** (source-available): word-level caption highlight and render retries.

## Code and designs reused with attribution

- **MoneyPrinterTurbo** (MIT, harry0703): pause-tag rules, the encoder fallback idea, script-order stock search, Range resume. See `docs/provenance/`.
- **HyperFrames** (Apache-2.0, HeyGen): agent-mode environment variables, the doctor checklist, the plugin layout.
- **Manim** (MIT): render-test ideas.
- **FilmCraft** (MIT OR Apache-2.0, used here as Apache-2.0, the ArtCraft Team and the FilmCraft contributors): the Rust Kokoro voice and its English text front end, at commit 72831a4. See `docs/provenance/kokoro-rust.md`.
- **craft-ai-integrations** (MIT OR Apache-2.0, used here as Apache-2.0, the ArtCraft Team and the craft-ai-integrations contributors): small helpers of the ComfyUI bridge, at commit 29297b2. See `docs/provenance/comfyui-bridge.md`.

## Components

ScriptVox's own code is Apache-2.0. Models and components are used as separate parts, like an API call. Each keeps its own licence unchanged, and ScriptVox claims no ownership of them. A licence is recorded, not a reason to stop. Do not paste AGPL, GPL or source-available code into our tree. Run such a part as a separate component. Terms data, `commercial_ok` and the spend cap stay.

- FFmpeg (GPL-3.0-or-later build by BtbN), downloaded at first use and not mirrored without sources.
- Noto Sans, Noto Sans Arabic, Noto Sans Math and Noto Sans Mono fonts (SIL OFL 1.1), embedded. Rawivox Symbols is cut from Noto Sans Math (OFL 1.1).
- Noto Sans SC, JP and KR (the Noto Sans CJK region subsets, Sans2.004) and Noto Sans Devanagari (SIL OFL 1.1, The Noto Project Authors): caption fonts of Chinese, Japanese, Korean and Hindi, downloaded at the first need or by `scriptvox setup fonts` and checked by sha256, not held in this repository or the binary.
- Noto Sans Bengali, Gujarati, Tamil, Telugu, Kannada, Malayalam, Sinhala, Hebrew, Ethiopic and Georgian (SIL OFL 1.1, The Noto Project Authors): caption fonts of those scripts, the same way.
- The voices of `setup voice-mms --lang` (not held in this repository or the binary): Meta MMS-TTS (`facebook/mms-tts-<language>`, weights CC BY-NC 4.0, Meta AI; V. Pratap et al., "Scaling Speech Technology to 1,000+ Languages", 2023), one language at a time, pinned by Hugging Face revision and sha256. They run in a separate plugin process (our own code, Apache-2.0) with Hugging Face Transformers (Apache-2.0) and PyTorch (BSD-3-Clause). This project uses the universal romanizer software 'uroman' written by Ulf Hermjakob, USC Information Sciences Institute (2015-2020) (Tigrinya and other scripts that a model reads in Latin letters).
- The sample lines of `registry/mms.toml` (data, the preview sentence and the test text of each MMS language): article 1 of the Universal Declaration of Human Rights in the OHCHR translations, from the UDHR in XML project (github.com/eric-muller/udhr at e6a1b6f), and for 7 languages line 40 of the FLORES-200 dev set (CC BY-SA 4.0, Meta AI; those 7 lines stay under CC BY-SA 4.0).
- PyArud (MIT, unmodified, in the Python worker): Arabic meter and rhyme for `scriptvox lyrics`.
- edge-tts (LGPL-3.0, unmodified, in the Python worker), and Microsoft Edge online voices (unofficial, for personal or non-commercial use).
- The depth model of `setup depth` (not held in this repository or the binary): Depth Anything V2 Small (Apache-2.0; L. Yang et al., "Depth Anything V2", 2024), the ONNX export of onnx-community at revision 4472b73, pinned by sha256. It runs in a separate plugin process (our own code, Apache-2.0) with ONNX Runtime (MIT), OpenCV (Apache-2.0) and NumPy (BSD-3-Clause).
- The two photos in `fixtures/photos/` (public domain, US government works, from Wikimedia Commons; rows in PROVENANCE.tsv): a forest trail by the US National Park Service, and an alpine ridge in Shoshone National Forest (NPS / Jacob W. Frank).
- The face swap models of `setup faces` (not held in this repository): YuNet 2023mar from the OpenCV model zoo (MIT), and InsightFace ArcFace w600k_r50 and inswapper_128 (InsightFace code MIT; these model weights for non-commercial research only). The plugin code is our own (Apache-2.0).
- The face restore model of `setup face-restore` (not held in this repository or the binary): GFPGAN 1.4 (X. Wang, Y. Li, H. Zhang, Y. Shan, "Towards Real-World Blind Face Restoration with Generative Facial Prior", CVPR 2021; github.com/TencentARC/GFPGAN, Apache-2.0, with StyleGAN2 code under the NVIDIA licence and DFDNet code under CC BY-NC-SA 4.0 listed in its LICENSE), the ONNX export in FaceFusion's Hugging Face mirror at revision 728b965 (no licence named there), pinned by sha256. The FFHQ 512 px five-point alignment is the published data of that method. It runs in the faces plugin (our own code, Apache-2.0) with YuNet to find the faces.
- The presenter of `setup presenter` (not held in this repository or the binary): SadTalker (W. Zhang et al., "SadTalker: Learning Realistic 3D Motion Coefficients for Stylized Audio-Driven Single Image Talking Face Animation", CVPR 2023; github.com/OpenTalker/SadTalker, Tencent, Apache-2.0), its code at commit cd4c046 and its 256 px model and mapping net from huggingface.co/vinthony/SadTalker-V002rc at revision df6f230 (MIT on the card), with the face finder (RetinaFace R50 from biubug6/Pytorch_Retinaface, MIT) and landmark weights (AdaptiveWingLoss, Apache-2.0) of facexlib's release v0.1.0 (xinntao/facexlib, MIT). All pinned by sha256. The SadTalker code runs unchanged in a separate plugin process; the wrapper is our own (Apache-2.0).
- The picture upscale model of `setup upscale-image` (not held in this repository or the binary): Real-ESRGAN x4plus (Xintao Wang et al., "Real-ESRGAN: Training Real-World Blind Super-Resolution with Pure Synthetic Data", 2021; github.com/xinntao/Real-ESRGAN, release v0.1.0, BSD-3-Clause), pinned by sha256. The network code of the plugin is our own (Apache-2.0), written from the ESRGAN paper (Wang et al. 2018) with the layer names of the published weights; it runs with PyTorch (BSD-3-Clause) in a separate process.
- The browser part of `setup browser` (not held in this repository): Chrome headless shell from Chrome for Testing (Chromium, BSD-3-Clause, with the third-party notices in its `LICENSE.headless_shell`), driven by Playwright for Python (Apache-2.0). The plugin code and the page clock are our own (Apache-2.0).
- lottie-web 5.13.0, the light SVG player, by Bodymovin (MIT), bundled unmodified in `crates/scriptvox/html/vendor/` for the `lottie` scene template.
- three.js 0.187.0 by the three.js authors (MIT), downloaded by `setup browser` (not held in this repository) for the `3d` scene template.
- The Arabic speech model of `setup speech-local --arabic` (version r12-a70, not held in this repository): OpenAI Whisper small (`openai/whisper-small`, Apache-2.0 on its model card, MIT code), fine-tuned on the Meta Omnilingual ASR Corpus (CC BY 4.0), Google FLEURS (CC BY 4.0), LibriSpeech (CC BY 4.0) and Mozilla Common Voice 18 Arabic (CC0).
- uv (MIT or Apache-2.0), harfrust, read-fonts, rusqlite with SQLite, blake3, ureq, clap, serde and the other crates listed by `cargo deny`.
