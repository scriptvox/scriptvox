# Who speaks when, on the CPU (licence backlog row 7, G020)

Today speaker labels need a paid speech row. Goal: local labels in Rust, no Python, no GPU.

## Step 1, a voice print (11 Dec 2026): crate `scriptvox-speakers`

- `fbank`: Kaldi-style log mel filterbank (25 ms frames every 10 ms, Hamming, pre-emphasis 0.97, 80 mel bands 20 Hz to 8 kHz, the mean of each band over the clip taken out).
- `VoicePrint`: WeSpeaker ResNet34 (`pyannote/wespeaker-voxceleb-resnet34-LM`, CC-BY-4.0, 26.6 MB `pytorch_model.bin`) on candle, read from the published checkpoint with candle's pickle reader, which runs no code from the file. 256 numbers per stretch of speech.
- Real run, 11 Dec 2026, five tool-made Edge lines (two by Guy, two by Jenny, one by Ryan, 3 to 4 s each), `cargo run --release -p scriptvox-speakers --example prints`:

| | a1 Guy | a2 Guy | b1 Jenny | b2 Jenny | c1 Ryan |
|---|---|---|---|---|---|
| a1 Guy | 1.000 | 0.818 | 0.239 | 0.166 | 0.118 |
| a2 Guy | | 1.000 | 0.215 | 0.182 | 0.138 |
| b1 Jenny | | | 1.000 | 0.798 | 0.207 |
| b2 Jenny | | | | 1.000 | 0.174 |

  The same voice is 0.80 to 0.82; two voices are 0.12 to 0.24. No number was compared with the Python reference (no torch here); the check is the separation.
- Not done: no CLI, no MCP tool, no download step; the weights are not pinned in the tree yet.

## Next steps

1. Speech stretches from the transcript (`analyze --transcript` words and sentence pauses), one voice print each, grouped by cosine with a threshold, speakers numbered by first time heard; a short flicker of labels inside a sentence does not count. This needs no segmentation model (pyannote `segmentation-3.0` is gated on Hugging Face).
2. `scriptvox setup speakers` downloads and pins the weights (sha256); `analyze --speakers` writes speaker labels to the words; `dub` gives each speaker its own voice.
3. Test on a dialogue of two Edge voices with known turns.
