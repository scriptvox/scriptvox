# `analyze --song`: the shape of a song (Trend Suite stages 0, 2 and 4, 21 Nov 2026)

Why: songs that people remember have a short intro, an early hook, a chorus that comes back, a build and one lift.
This measures those parts on each take, so a take can be checked before a person listens.

- `scriptvox analyze <file> --song [--vocals <stem>] [--loop <new.wav>]` adds `song` to the result:
  - `song.measure`: `bpm`, `beat_confidence`, `duration_s`, `intro_s` and `intro_from` (`vocals` or `loudness`),
    `first_vocal_s`, `chorus_starts`, `chorus_count`, `first_chorus_s`, `build_db` (per chorus), `lift_db`,
    `break_before_last`, `offbeat_share`.
  - `song.hook`: `pass` and one row per rule (stage 2). A failed rule is also a `warn` finding (`song_<rule>`).
  - `song.loop`: the 15 s loop (stage 4): `start_s`, `end_s`, `beats`, `seam`, `loudness_db`. With `--loop` it is
    written as a WAV, with 20 ms fades at the seam. `--loop` never writes over a file (exit 2).
- Off by default. It changes no take. No row and no network: FFmpeg decodes (mono 11025 Hz, at most 10 minutes),
  the rest is `src/song.rs` on the grid of `src/beats.rs`.
- A song with no steady beat (confidence under 0.25) has nothing to measure: exit 2.

## Method

- Per beat: loudness (dB of the mean power) and a 12-bin chroma (two 2048-sample FFT frames, 80 Hz to 2 kHz).
  Each chroma bin has its song mean taken off, so a drone (oud, a held tonic) does not make all parts look the same.
- Chorus: the 16-beat block that comes back most often, with a mean beat similarity in the top quarter of the song's best matches (from 0.45 to 0.9). The block
  must be at least as loud as the song mean. Ties go to the louder block. Each start then moves, within 4 beats, to
  the sharpest change of chroma (8 beats before against 8 after). Starts are known to about one bar.
- First vocal: the first 0.5 s of the vocal stem within 20 dB of its loud parts (90th percentile) and over -50 dBFS.
- Build: the 4 beats before a chorus against the 4 before them. Lift: the last chorus against the mean of the
  others. Break: the quietest of the 4 beats before the last chorus is 6 dB or more under the median beat.
- Off-beat share: onset rise on the half beats over all onset rise on the 8th-note grid.

## Hook rules (stage 2)

| Rule | Target |
|---|---|
| `intro_short` | intro at most 10 s |
| `hook_early` | first chorus in the first 30 s |
| `chorus_repeats` | chorus 3 or more times |
| `pre_chorus_build` | a build of 0.5 dB or more before at least one chorus |
| `lift_before_last` | reported only: last chorus 1 dB louder than the others, or a break before it. On 5 recorded songs it was 0.01 to 0.18 dB, so loudness does not show the lift; it becomes a rule after it is measured on takes before the master |

Syncopation (`offbeat_share`, band 0.25 to 0.45) is reported only. No Gulf listener data calibrates it yet.

## Style gate (stage 3)

`--score <file>` reads the JSON line that a style scorer printed for the take (the last line of the file):
`emirati`, `copy`, `copy_limit`, `singer`, `singer_limit`. Two rules, each a `fail` finding when missed:
`not_a_copy` (copy under its limit) and `not_a_known_singer` (singer under its limit). The limits come from the
file, because the scorer computes them from its own references. The style number is in `song.style.score` to rank
takes; its threshold is not validated, so it never fails a take. When the file has `voiced` (the pitched share of
the vocal stem), a third rule `sung_voice` needs it at `voiced_min` or more (0.25 when the file gives none): a take
that barely sings can score high on style. The scorer is not part of ScriptVox.

## Loop (stage 4)

The loop starts on a chorus and is the number of whole beats nearest to 15 s. Score: loudness plus 30 times the
seam similarity (the beat after the loop against its first beat). A chorus with less than 15 s after it is not used.

## Licences

No model. All-in-one (Kim and Nam 2023) was checked first: code MIT and weights MIT (`taejunkim/allinone`
model card, read 21 Nov 2026). But it imports madmom at run time (spectrogram and downbeat code), and the madmom
package carries model files under CC BY-NC-SA. So it is not in the product. Essentia is not used.

## First run on recorded songs (21 Nov 2026)

6 recorded Emirati and Gulf songs (private test material): 5 measured, with 3 to 5 choruses each, tempo
79 to 96 BPM, intro 2.6 to 39 s. All 5 fail the hook gate, mostly on `lift_before_last` and the intro. 1 song has a
free tempo (beat confidence 0.09): exit 2. No hand labels yet, so no number here says the chorus starts are right.

## Proof before it is on by default

Not checked against hand labels yet. Gate: agreement with hand labels on 30 Gulf songs (chorus starts within one
bar, chorus count exact, first vocal within 1 s). Then an A/B panel against plain takes for the hook rules.

Tests: 4 unit tests in `src/song.rs` (FFT pitch class, a pop shape that passes and loops on a chorus, a long intro
with 2 choruses that fails, silence and no voice) and `song_measures_the_shape_passes_the_hook_gate_and_writes_a_loop`
in `tests/analyze.rs`. Not run: real recorded songs, 6/8 khaleeji rhythms, a song that changes tempo.
