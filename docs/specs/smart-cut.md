# Smart cut: `edit --keep "0:10-0:25@copy"`

Licence backlog row 9 (G062). A cut of a long video re-encoded the whole kept picture: slow, and a little quality lost each time.

- `edit video.mp4 --keep "10.3-25,30-36.5@copy"`: each kept part is encoded only from its start to its first keyframe and from its last keyframe to its end; between them the source's own packets are copied. The sound is cut once on the picture's frame times and encoded (AAC 192k). Opt-in only; `--keep` without `@copy`, `--from/--to` and every other cut still encode the normal way.
- With `--look`, `--fade`, `--duration`, `--speed` (range or reverse), `--lower-third` or `--progress`, the checked cut is the input to the next encode. If the packet copy cannot run, the normal encode applies the cut and the requested effects together.
- Plan: from every picture packet's time and key flag (ffprobe), so a variable frame rate counts by time, never by a fixed rate. A part with fewer than two keyframes inside is encoded whole.
- Encoded pieces match the source: H.264 (libx264: high, main or baseline) or HEVC (libx265: main, main10), its level, pixel format, time base and colour tags; crf 16 (seam frames measured 0.06 mean grey-level difference from the source). Any other codec or profile: the normal encode.
- Check of the joined file before it is kept: it decodes with no error, it holds exactly the planned frames, and the frames on both sides of each seam equal the source's (mean difference at most 1 on a 160x90 grey copy). An open-GOP source fails this (the copied part needs frames from before its keyframe) and falls back. Answer `smart_cut`: `used`, `copied_s`, `encoded_s`, `pieces`, `frames`, `checked`, `limit`; on a fallback `used: false` and `reason`.
- Limit (in the answer): the MP4 header describes the first encoded piece. Software players and browsers read the parameters in the stream and play the whole file; a hardware player that trusts only the header may fail on the copied part. For such a player use `--keep` without `@copy`.

Real runs (9 Dec 2026): 40 s 720p H.264, two parts: 18 s copied, 3.2 s encoded, 7 s against 19 s for the normal encode, av_drift pass. Variable frame rate and HEVC sources: 12 s copied, 2.7 s encoded, checks pass. Open-GOP H.264: falls back ("does not decode cleanly").

Tests: `smartcut::tests` (head, copy and tail; start on a key; a part inside one interval; uneven frame times) and `keep_at_copy_copies_and_falls_back` (`tests/edit.rs`).

Provenance: `docs/provenance/smart-cut.md`.
