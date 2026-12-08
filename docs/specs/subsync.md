# Subtitle file fitted to the speech: `edit --captions-file late.srt@sync`

Licence backlog row 22. A subtitle file from elsewhere is often early, late, on another frame rate, or jumps where a break was cut out. An agent had no way to fix it but to guess an offset.

- `edit video.mp4 --captions-file late.srt@sync`: before the captions, the file's cues are fitted to the video's own speech, then burned (or muxed with `--soft-subs`) as usual. The fitted SRT is written beside the result as `<out>.synced.srt` (artifact `synced_srt`).
- Speech: the complement of FFmpeg `silencedetect` at `--noise-db` and 0.3 s. No speech to text, no network.
- Fit: a frame-rate scale (1, 25/23.976, 23.976/25, 25/24, 24/25, 24/23.976, 23.976/24) and a shift per cue on a 50 ms grid up to half the length (5 to 60 s). Each cue scores the seconds it overlaps speech; one dynamic-programming pass picks the shifts, where a change of shift between two cues costs 2.5 s of overlap. So one shift wins unless the file truly jumps.
- No move without a clear gain: on a tie the smallest shift wins, and a move must add at least 0.5 s of caption time on speech (or 2 percent of it) over leaving the file as it is. So a correct file, or a sound that is all music or all silence, stays as it is (`moved: false`).
- Answer `captions_sync`: `cues`, `scale`, `shifts_s` (one value, or one per jump), `on_speech_before`, `on_speech_after` (share of caption time on speech), `reach_s`, `speech_share` (share of the video that is speech), `moved`. Speech share under 5 or over 90 percent: warning `captions_sync` (little to fit on). Under 0.5 after the fit: warning `captions_sync` (wrong file or language, or noisy sound).
- SRT only (JSON word files carry their own times); a video with no sound is refused.

Tests: `subsync::tests` (one shift, a frame-rate change, a cut-out break as one jump, a fitted file stays, retime keeps the rest of the file) and `captions_file_at_sync_fits_a_late_file` (`tests/edit.rs`). Real run: a 28 s clip with 8 irregular tone bursts and an SRT 1.7 s late: shift -1.7, scale 1, caption time on speech 0.197 to 1.0.

Provenance: `docs/provenance/subsync.md`.
