# FFmpeg watchdog and parent death

Fault (reported 5 Dec 2026): an FFmpeg from a `make` render ran 2 days 8 h at 97 % CPU and 3 GB RAM. Its `chunk_0000.mp4`
stayed at 48 bytes (the MP4 header, no frame), its inputs were many `-loop 1` stills, and its `scriptvox` parent was
gone.

## Cause

Two faults in the guard. Neither needs an endless input.

1. The watchdog took any `-progress` line as a heartbeat. FFmpeg prints a progress block every half second even when
   no frame moves. Measured on FFmpeg 9.0.1: a raw input that gives 10 frames and then stops gave 16 blocks
   in 8 s, all `frame=10`. So a stuck render never tripped the watchdog.
2. Nothing tied FFmpeg to its parent. When `scriptvox` died, nothing stopped FFmpeg. Measured on
   9.0.1: with the reader of `-progress pipe:1` gone, FFmpeg logs "Broken pipe" and runs to its end (6 s of input, exit
   0), so a stuck one runs on.

Every `-loop 1` input in the tree has a length: shots (`media::graph_part`, `-t` of the shot plus the xfade tail),
insets and overlay stills (`make.rs`, the scene span plus 0.1 s), the end card logo (card length plus 0.5 s), and the
`-frames:v` on the chunk pass bounds the output. `media_gate::guard` keeps `-t`. A 30-still graph from `media::graph`
through the chunk muxer ended in 11 s at 640x360 and 59 s at 1080x1920. The command that made the orphan was not
found on this machine, so what stopped its graph is not known. The fix makes any such stop end in seconds or minutes.

### Search for the hang, 6 Dec 2026

No hang was made again. What was measured, FFmpeg 8.1.3 pinned, this PC:

- A `make` of 24 picture scenes at 1080x1920, each with an inset still and a full-frame overlay still (48 `-loop 1`
  inputs in the last pass, each with its `-t`), 72.6 s: ended in 117 s, the largest FFmpeg 2.3 GB. Under a load of
  80 on 12 cores the same run took 259 s.
- While a chunk is written, its file is 48 bytes: the segment muxer writes the MP4 index at the end. So the 48-byte
  `chunk_0000.mp4` of the fault does not show that no frame was made.
- In a graph of only a 72 s base and N shifted looped stills, one decoded frame repeated by the `loop` filter in place
  of `-loop 1` cut N=48 from 39.6 s and 2.7 GB to 15.4 s and 1.4 GB. In `make` it did not help: `-framerate 1` on the
  inset and overlay stills gave 129 s and 3.0 GB against 117 s and 2.3 GB, so it was not kept.

The most likely cause stays the two faults below: a render whose parent had died, with a heartbeat that any progress
block kept alive. Both are fixed.

## Fix

- `Ffmpeg::run_watched`: the heartbeat is a change of `frame` or `out_time_us`. No change for
  `SCRIPTVOX_WATCHDOG_S` (default 120 s) stops FFmpeg: `RunError::Stalled`, "FFmpeg made no progress for N s".
- Wall limit: `engine_ffmpeg::watchdog(secs)` with `secs` the video length that the pass writes (the chunk pass: the
  frames left; a group of scenes: its frames). Limit = stall time + `SCRIPTVOX_WALL_X` (default 60) x `secs`. Past
  it: `RunError::Overtime`, "FFmpeg ran for N s, longer than the limit for this length". The 60 is a margin: the slowest
  render in `output-size.md` (5040x2160) took about 2.9x its length. Raise the knob on a slow box.
- Both give exit 7 (`WATCHDOG_KILL`) with the fix "Run the same command again: finished chunks are kept and the
  render resumes." (groups of scenes: the same words for groups).
- `Ffmpeg::command()`: every FFmpeg run comes from here (the version probe in `provision.rs` and the ffprobe calls
  do not; they are short). On Linux a `pre_exec` sets
  `PR_SET_PDEATHSIG` to SIGKILL, and refuses to start when the parent already died before `prctl`. The signal comes
  when the thread that started FFmpeg ends; every caller waits for its FFmpeg on that thread. A killed chunk is not in
  a segment list, so a resume makes it again.
- macOS and Windows: no such signal. The watchdog still bounds every watched run while `scriptvox` lives; an FFmpeg
  whose parent is killed there ends only by itself.

## Tests (`tests/resume.rs`)

- `watchdog_kills_a_stalled_render_with_exit_7`: a silent fake render pass, exit 7 in about 2 s.
- `watchdog_kills_a_render_whose_progress_blocks_do_not_move`: the fake prints `frame=10` every 0.2 s; exit 7 with
  "no progress". With the old heartbeat it ran to the fake's end (exit 1 after 60 s).
- `watchdog_kills_a_render_over_its_wall_time`: frames move every 0.2 s, `SCRIPTVOX_WALL_X=0.5`; exit 7 with "longer
  than the limit".
- `a_killed_parent_leaves_no_ffmpeg` (Linux): the fake writes its pid and sleeps, the test kills `scriptvox` with
  SIGKILL, and the fake is gone within 5 s. Without the `pre_exec` it ran on.
- `many_looped_stills_render_and_end`: 12 stills, 1 s chunks, exit 0 in a time limit.

Cores, 8 Dec 2026: every FFmpeg run (made by `Ffmpeg::command`) may use only `SCRIPTVOX_FFMPEG_THREADS` cores, default 2 (`0`: every core). It is the CPU affinity of the process, set between fork and exec, so FFmpeg sizes its own threads to it, whatever the argument list. A render takes longer; a small or shared PC does not stall.
