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

## Step 2, speakers from stretches (11 Dec 2026)

- `speakers(spans, prints, SAME_SPEAKER)`: each stretch of speech (for now given by the caller; later the transcript's sentences) gets a voice print when it lasts `MIN_PRINT_S` (1 s) or more. Groups join, the two most alike first (mean cosine of all their pairs), while they are at least `SAME_SPEAKER` (0.5, between the 0.24 and 0.80 measured) alike. A stretch too short for a print takes the speaker of the nearest printed stretch in time. Speakers are numbered 0, 1, ... in the order they are first heard.
- Unit test: B first then A, a short line in B's turn, one voice is one speaker, no prints is no speaker.
- Real run, 11 Dec 2026: a 27.9 s dialogue of two tool-made Edge voices (Guy and Jenny), 8 lines in the order A A B A B B A B, 0.4 s between lines (`--example turns`): `[0, 0, 1, 0, 1, 1, 0, 1]`, 8 of 8 right.
- Limits: stretches with two people at once get one label; a threshold fixed on Edge voices may be wrong for real recordings (room, phone line); 2 voices only were tested.

## Step 3, in the CLI (11 Dec 2026)

- `scriptvox setup speakers`: the pinned weights (`toolchain.lock` `speakers-wespeaker`, Hugging Face revision `837717dd`, sha256 checked, 26.6 MB, CC-BY-4.0).
- `scriptvox analyze <video> --transcript --speakers`: with the weights installed, the plain transcript (any speech row, the local one first) and then one voice print per sentence, grouped; `S1`, `S2` on each word and sentence. `transcript.speakers` gives how many, `speakers_by` says `local voice prints`, and `transcript.file` (`<key>-speakers.json`) carries the labels, so `edit --layout --speakers` reads it. The free local route goes first, as the free speech rows do; a paid row that tells speakers apart (`scribe-fal`) is used only when the weights are not installed. Neither installed: exit 10 with both ways.
- Real run, 11 Dec 2026: the 28 s two-voice Edge dialogue as a video, local Whisper small: `speakers: 2`, the 8 sentences `S1 S1 S2 S1 S2 S2 S1 S2`, all right. `edit wide.mp4 --layout stack --speakers <that file>` then made the stacked video with `lit_by_speaker: true`.
- No test in CI runs the weights or Whisper (neither is in CI): the grouping has a unit test, the rest the real run above.

## A voice per speaker in a dub (11 Dec 2026, no code change)

`dub` already gave each line its `speaker` and took `--voices S1=...,S2=...`; it only lacked free labels. Real run on the 28 s English dialogue:

1. `dub dialog.mp4 --plan --speakers --lang en`: 8 lines, `S1 S1 S2 S1 S2 S2 S1 S2`, all right.
2. The lines put into Arabic by hand, then `dub dialog.mp4 --lines ar-lines.json --lang ar --voices "S1=ar-AE-HamdanNeural,S2=ar-AE-FatimaNeural" --base-sound none`: the run's request gives Hamdan on the S1 lines and Fatima on the S2 lines. The run stopped at the `slideshow` gate because the test video is a still grey frame; the sound was made.
3. `analyze <the dub> --transcript --speakers --lang ar` on the result: 2 speakers, `S1 S1 S2 S1 S2 S2 S1 S2`, the same pattern, now in Arabic.

No person listened to the dub.

## Next steps

1. Overlapping speech and turns inside one sentence: today a sentence has one speaker. A segmentation model (pyannote `segmentation-3.0`, MIT, gated on Hugging Face) would split them.
2. A real recording (room sound, two people talking over each other) to check the threshold.
