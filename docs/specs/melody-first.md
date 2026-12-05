# Melody first: a song sung on a guide tune, then a stem master (21 Nov 2026)

Why: ACE-Step writes its own vocal melody, and its Arabic default is long tarab phrases. On 21 Nov 2026 a guide tune
with short Gulf phrases, sung over by the SFT model with `task_type="cover"`, gave notes per sung vowel 2.45 to 2.76
(real Emirati 2.6, plain text to music 4.1 to 4.5). The turbo model ignored the guide (3.7 to 4.1). These numbers come from
the original ACE-Step 1.5 code, which the engine below runs. Its first GPU run must give the same take for the same
seed, guide and strength.

## Generate a song

`scriptvox generate --model acestep-xl-sft-self --prompt "<caption>" --lyrics song.txt --audio guide.wav --strength 0.5 --bpm 96 --seconds 60`

- `--lyrics`: `[verse]` text of 1 to 4096 bytes (`scriptvox lyrics --out song.txt`). Sent as `lyrics`.
- `--audio` on a music row: the guide tune, sent as `guide_url` (a data URI). It counts in the plan id by its hash.
- `--strength`: 0.1 to 1, how much of the guide stays (`audio_cover_strength`). 0.4 to 0.6 kept the tune best. It
  needs `--audio`. `--bpm`: the tempo, sent as `bpm`.
- `--lyrics`, `--strength` and `--bpm` on a row that is not `music.gen`: exit 2.
- Engine `acestep-sft/music` in the video image of `services/gen`: the original ACE-Step 1.5 handler (MIT), the
  code the guide numbers were measured on. Each take runs `services/gen/acestep_run.py` in its own process with the
  handler's Python (`ACESTEP_PYTHON`, `ACESTEP_ROOT`, `ACESTEP_PROJECT`), so one adapter per process and the card is
  free after it. 40 steps, guidance 5, `task_type="cover"` with a guide. A row picks an adapter by name with
  `extra = { adapter = "<name>" }`, a folder under `ACESTEP_ADAPTERS`. The guide's format comes from its first bytes
  (WAV, MP3 or FLAC).
- Engine `acestep-xl-sft/music` (diffusers `AceStepPipeline` on `acestep-v15-xl-sft-diffusers`) stays as an option.
  No row uses it: its layer names (`to_q`) differ from those of the ACE-Step adapters (`q_proj`).

## Caption rule

A row with `caption_prefix` (for example `"house-style"`) gets every prompt started with it, unless the prompt
already starts with it (any case). An adapter trained on captions that start with a fixed word hears it every time.


## Master

`scriptvox generate --model demucs-master-self --audio take.wav`: a new row kind `master`. Engine
`demucs-htdemucs/master` in the audio image: Demucs v4 splits vocals, drums, bass and other (the oud is in other);
vocals +3 dB with a 90 Hz high pass and a light echo, other +1.5 dB; one bus with 3.2 kHz +1.5 dB, a 2:1 compressor,
a limiter and loudnorm to -14 LUFS. Inputs `vocal_db` and `other_db` (-12 to 12) change the two gains.

## Not run yet

No GPU run of either engine through the service: the SFT weights must be put in the models folder and the images
rebuilt first. The request body is tested (`song_tests` in `src/generate.rs`) and `--plan` gives a plan for both
rows.

