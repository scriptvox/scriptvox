# Analyze a folder of raw clips (G223)

Run `scriptvox analyze raw --json` or call `scriptvox_analyze` with `{"input":"raw"}`.
Read up to 200 clips and 7200 seconds in total. Count MP4, MOV, MKV, WebM, M4V and AVI names
directly in the folder. Skip subfolders. Refuse links. Check the MCP roots and the media gate.
Over either limit, return exit 2 before decoding. Split the input into smaller folders.
Use installed FFmpeg and ffprobe (`--use-system` for PATH). Leave the folder unchanged.
Progress goes to stderr during probing, per clip and about every five seconds during long decodes.
With `--json`, stdout contains one result.

Return `clips` in UTC order, then by relative `path`. Each valid row has `shot_at`, `time_source`
(container creation time or file modification time), `duration_s`, `bytes`, encoded `width` and `height`,
`rotation` in degrees, `fps`, `has_audio` and `speech`. Audio means a track exists.
Only the installed local speech plugin checks for words. Return yes, no or not_checked.
Let FFmpeg recover from individual damaged frames. A clip with no decoded frames or a failed decode gets a finding.
Each complete sample advances the FFmpeg stall watchdog. The wall limit uses the probed clip duration.
On timeout stop the decoder, report the clip and continue. List failed clips last.

Use the existing 4 fps cut finder with `--threshold`. Both `shots` and `unusable` use `from` and `to`
in seconds. At 24 fps or more, ask FFmpeg to skip non-reference frames. Score cuts and
measure faults on the same 64 by 36 grey samples. This can miss fine detail or brief cuts. Flag sustained darkness, low detail, repeated pictures and
changes of motion. These are review hints. They cannot distinguish a deliberate still, a plain wall
or a fast subject from a fault. No speaker identity, scene description or external model call.

Each `unusable` entry gives a `reason` and the mean `value` for that range.
At 64 by 36 pixels, use these review thresholds within each shot.

| Reason | Measurement | Minimum |
|---|---|---|
| dark | Mean grey level below 25 out of 255 | 0.5 s |
| blurred | Mean squared Laplacian below 80 on frames above the darkness threshold | 0.5 s |
| shaky | Change in the shift between successive frames of at least 4 pixels | 0.5 s |
| frozen | Mean absolute difference below 0.5 grey levels between adjacent frames | 1 s |

Treat the shift as zero unless about 20% of pixels change by at least 8 grey levels.
This reduces shake warnings for a moving subject against a fixed background.
The flags can overlap. Short faults between samples can go undetected.
A missing track gives `speech: "no"`. An absent or failed local check gives `not_checked` on a clip with audio.
Use `--lang` to guide the local check. The plugin uses temporary audio outside the input folder.
For a large MCP reply, use `scriptvox_page` with path `/clips`.

## Review on 28 Dec 2026

Compared samples from six existing portrait clips in `hero/clips` with the results.
Each had one continuous shot and no obvious fault. The scan found one shot each and no warnings.
It accepted the dim desk and filmstrip, the slow sunrise and the sharp pen against a soft
background. Kept the blur threshold at 80. These clips do not test missed faults.

The seventh file, `scriptvox-edit/talk.mp4`, shows a moving test pattern. The first scan
reported ten shaky stretches despite fixed colour bars. The changed-area check cleared all ten.
The generated sideways jump below still triggered a shake warning.

The debug CLI took 94.755 seconds of wall time to scan 3600.1 seconds of video
(38 times playback speed). Used two logical CPUs via `taskset`, system FFmpeg and no speech
model. The input was one looped copy of the test pattern (H.264, 1280 by 720, 25 fps, AAC).
Higher resolutions, different codecs and many short files can change the time.

## Generated clips on 28 Dec 2026

`scriptvox analyze .g223/raw --use-system --json` read four FFmpeg clips. They show black followed by
colour bars, a moving test pattern with a tone, a grey field and a crop that jumps sideways.
The jump caused a false cut at 0.25 s. The grey field illustrates a false blur warning.
The local speech part was absent. No test with a speech model or a full phone folder.

```json
{"schema":"scriptvox.result/v1","ok":true,"status":"ok","command":"analyze","run_id":null,"plan_id":null,"needs_input":[],"findings":[],"next":["Review clips and unusable spans. Trim with `scriptvox edit <clip> --keep <start-end> --json`, then join the results with `scriptvox join`."],"error":null,"artifacts":{},"metrics":{},"events_file":null,"clips":[{"bytes":2746,"duration_s":3.0,"fps":8.0,"has_audio":false,"height":90,"path":"z.mp4","rotation":0,"shot_at":"2020-01-01T00:00:00.000Z","shots":[{"from":0.0,"to":1.0},{"from":1.0,"to":3.0}],"speech":"no","time_source":"creation_time","unusable":[{"from":0.0,"reason":"dark","to":1.0,"value":0.0},{"from":0.0,"reason":"frozen","to":1.0,"value":0.0},{"from":1.0,"reason":"frozen","to":3.0,"value":0.0}],"width":160},{"bytes":20822,"duration_s":1.0,"fps":8.0,"has_audio":true,"height":90,"path":"a.mp4","rotation":0,"shot_at":"2021-01-01T00:00:00.000Z","shots":[{"from":0.0,"to":1.0}],"speech":"not_checked","time_source":"creation_time","unusable":[],"width":160},{"bytes":2027,"duration_s":2.0,"fps":8.0,"has_audio":false,"height":90,"path":"grey.mp4","rotation":0,"shot_at":"2022-01-01T00:00:00.000Z","shots":[{"from":0.0,"to":2.0}],"speech":"no","time_source":"creation_time","unusable":[{"from":0.0,"reason":"blurred","to":2.0,"value":0.0},{"from":0.0,"reason":"frozen","to":2.0,"value":0.0}],"width":160},{"bytes":25543,"duration_s":2.0,"fps":4.0,"has_audio":false,"height":180,"path":"shake.mp4","rotation":0,"shot_at":"2026-12-27T21:32:30.871Z","shots":[{"from":0.0,"to":0.25},{"from":0.25,"to":2.0}],"speech":"no","time_source":"file_modified","unusable":[{"from":0.5,"reason":"shaky","to":1.75,"value":8.19}],"width":320}]}
```
