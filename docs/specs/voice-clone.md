# A cloned voice in `make`: brief `voice_sample` (MILESTONE-RIVALS M3, rows 36, 41, 65)

Why: pyVideoTrans, VideoLingo and NarratoAI clone a voice locally. ScriptVox could clone only through `generate
--audio` (G036). Own design, ideas only.

- Brief `voice_sample`: a wav or mp3 inside the project, with `tts: selfhost` (the open voice, Chatterbox
  Multilingual on the user's own GPU service, MIT). Each speech part goes out with the sample; the clone speaks the
  script. Any other `tts` is exit 2.
- Consent first: a sample with no consent record (`voices add --sample f --own`, or `--consent <proof>` for another
  person; `voice-consent.md`) stops at exit 10, `needs_input` kind `consent`, before any call.
- The sample's hash is part of each speech part's cache key: another sample is another voice.
- AI label: the result has `voice_clone` (`ai: true`, a label, the sample hash, the consent record id) and the finding
  `cloned_voice` (warn). `check <run>` gives the same finding from the run's request. Test only with a voice that the
  tool made.
- `resume --brief` keeps the parent's sample when the brief leaves it out, like the voice.

- `dub <video> --lines f --voice-sample s` puts the sample (as a full path) and `tts: selfhost` into the brief that
  `dub` gives `make`: dubbing in a cloned voice, with the same consent stop and label.

Not done: cloning the speaker of a source video from its own sound (a sample cut from it needs that person's consent).

## Real run, 2 Dec 2026

A k8s Job on a GPU cluster (HAMi share, 47 GB), the audio gen server of `services/gen` in the Job on 127.0.0.1
(Chatterbox Multilingual and faster-whisper large-v3 from the node's model folder), the release binary and our own
FFmpeg. Only a voice the tool made:

1. `make` with `tts: selfhost`, voice `chatterbox-en`, no sample: 63 s (model load). Its voice, cut to 4 s, is the sample.
2. The same brief with `voice_sample` and no record: exit 10, kind `consent`, no call to the server.
3. `voices add --sample sample.wav --consent proof.txt` (the proof says it is a tool-made voice, no person).
4. `make` again: 11 s, ok; the server log shows the reference used; result `voice_clone` with `ai: true`, the sample
   hash and record `c_633e7522…`; finding `cloned_voice`; `check <run>` gives the same finding.

The sample and the clone are item 28 of the review folder (listening by a person still to do).

`dub` the same day, in a second Job: the first video (its tool-made voice) dubbed with `--lines` (one line) and
`--voice-sample`, `--base-sound none`: 12 s, ok, `voice_clone` and `cloned_voice` in the result. Item 29.

## Tests

`tests/edit.rs` `dub_with_a_voice_sample_stops_for_consent_first`: the sample takes the open voice; with no service
of its own, exit 10 names it.

`tests/generate.rs` `a_voice_sample_needs_the_open_voice_and_a_consent_record`: `tts: edge` with a sample is exit 2;
`tts: selfhost` without a record is exit 10 with kind `consent` and no call.

## A voice of another engine, 2 Dec 2026

To check that the sample shapes the voice: a Kokoro voice (`am_michael`, made on the workstation), cut to 8 s, as
`voice_sample` (with its consent record), and the same brief with no sample. Median pitch: no sample 189 Hz, the
sample 139.5 Hz, the clone 150 Hz: the clone moves to the sample. Review folder item 33 (sample, plain, clone).
