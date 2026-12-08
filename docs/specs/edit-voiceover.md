# edit --music-level replace: a voice-over in place of the sound

Eval 8 Dec 2026, sentence 68: "Replace the sound of my video with this voice-over file." `--music` lays a bed under the video's own sound: it loops, fades and ducks under the speech, which is wrong for a voice. No flag swapped the sound.

- `edit talk.mp4 --music voiceover.mp3 --music-level replace`: the file is the whole sound, from the start, cut or padded with silence to the picture's length. No loop, no fade, no duck. The -14 LUFS step follows, as for every edit.
- A value of `--music-level` and not a new flag: the MCP tool list is at its size limit.
- The answer's `music`: `replaced`, `file_s`, `video_s`. When they differ by more than 0.5 s, the warning `voice_length` says whether the end was cut or silence follows.
- A file only (an address or a library track is a bed).

Test: `cut_silence_removes_the_pause_and_reframe_makes_it_tall` (`tests/edit.rs`). Real run: a 4 s clip with a 500 Hz tone and a 3 s 1200 Hz voice file: at 1 s the sound above 900 Hz is -16.5 dB and under 700 Hz -33.8 dB; from 3.4 s, -91 dB; `voice_length` warns.
