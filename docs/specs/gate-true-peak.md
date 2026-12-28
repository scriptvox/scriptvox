# The loudness gate reads the true peak (13 Dec 2026, G222)

Gap: the master pass limits the true peak to -2.5 dBTP (`audio::TRUE_PEAK`, `loudnorm`), but no gate read the peak
of the finished file. A file from `check` (a user's own video) or a mix the limiter missed could clip on a
platform's own normalising and still pass. Idea from reading onetake (PolyForm Noncommercial 1.0.0, licence row 27),
whose film check has an audio leg for the peak and clipped samples. Our own code (`gates.rs` `true_peak`).

- The one FFmpeg pass of the gates already runs `ebur128`; it now runs `ebur128=peak=true`, so the peak costs no
  second read of the file.
- The `loudness` finding says `-14.0 LUFS, true peak -1.5 dBTP`. Its first word is still the LUFS number.
- Above `DELIVERY_PEAK` (-1.0 dBTP: room for the encoder): `warn`, with the fix `scriptvox edit <file> --from 0
  --out <new>.mp4`, which masters the sound again. A loudness off target still warns as before.
- No sound: the peak is `-inf` and is left out.

Measured 13 Dec 2026: two `make` runs of the post card (Edge voice, 9:16): true peak -1.5 dBTP each, so `make`
output passes.

Not taken from onetake: its carry score needs the identity of each element on an HTML page, which an FFmpeg render
does not have; its rhythm checks (shot length spread, still share, bursts) did not separate rejected from accepted
films by its own notes, so they are not gates here.

Test: unit `the_true_peak_is_read_from_the_summary`; the `gates` and `demo` tests read the LUFS number as before.

## AAC headroom (28 Dec 2026, F004)

AAC raised the original film peak from -1.5 to -0.8 dBTP. The PCM master now leaves
1.5 dB below the delivery limit. The gate still warns above -1.0 dBTP. An edit with
acceptable loudness also runs the master pass if its measured peak exceeds that limit.
The test `master_leaves_headroom_for_aac` measures both the PCM and encoded peaks.
