# `edit --layout`: two speakers in one frame (2 Dec 2026)

A podcast or interview clip for a short: both people on screen, the one who talks lit. Ideas from the public pages of hypit and OpusClip; no code read.

- `edit <video> --layout stack`: two panels, one above the other, 1080x1920. `--layout side`: side by side, 1920x1080.
- Panels: the left and right half of one wide two-shot (panel 1 left, panel 2 right), or the video and `--with <second video>`. Each source fills its panel, centre crop. With `--with` the result is as long as the shorter video, and the two sounds are mixed (or the one there is).
- `--speakers <file>`: the file that `analyze <video> --transcript --speakers` names in `transcript.file` (the row's words with its own speaker ids, named S1 and S2 in the order they first talk, as `analyze` does). JSON with `words` or `sentences` that carry `speaker`, `start` and `end` also works. S1 is panel 1, S2 panel 2; `--swap-speakers` turns that round, for when the first person to talk sits on the right. While one talks, the other panel is dimmed. The answer's `speakers` gives each speaker's panel, turns and seconds. A third speaker has no panel: a `layout_speakers` warning.
- No `--speakers`: a plain split and a `layout_speakers` warning that says how to get speaker times.
- Captions, a second call on the result: `edit <layout.mp4> --captions-file <the same file>`. Words of S2 (and any later speaker) light up in light blue, S1 in the accent colour, as in a `make` dialogue.
- Refused, exit 2: `side` with one video (it is the same video), a tall video with no `--with`, any other edit option in the same call, a speakers file with no speaker, an unknown layout.
- Local and free. Speaker times come from `analyze --transcript --speakers`: free on the CPU after `scriptvox setup speakers` (`speakers.md`), or a paid speech row through `--plan` and `--approve`.

Agent call. CLI: `scriptvox analyze talk.mp4 --transcript --speakers --json` (paid row: `--plan`, then `--approve <plan_id>`), take `transcript.file` from the answer, then `scriptvox edit talk.mp4 --layout stack --speakers <file> --out pod.mp4 --json`, then `scriptvox edit pod.mp4 --captions-file <file> --json`. MCP: tool `scriptvox_edit` with `{"input": "talk.mp4", "layout": "stack", "speakers": "<file>", "out": "pod.mp4"}` (add `"swap_speakers": true` to turn the panels round), then `{"input": "pod.mp4", "captions_file": "<file>"}`.

## Checked, 2 Dec 2026

Test `edit_layout` on clips made with FFmpeg `color`, `testsrc2` and `sine`, with a file in the shape of the diarizing row's reply: size, which half goes in which panel, the silent panel darker at 1 s and at 3 s, `--swap-speakers`, the shorter length with `--with`, the refusals, and the caption colour by pixel (S1's word yellow, S2's not, also after `--from`). Test `image_and_transcript_rows_are_priced_and_need_approval` (fake fal queue, no network): the `transcript.file` of `analyze --transcript --speakers` goes straight into `--layout --speakers` and `--captions-file`, with no second speech call. By eye: two `snapshot` frames of a `testsrc2` two-shot with captions, at 1.2 s (S1 talks: top lit, bottom dim, caption in the accent colour) and at 3.2 s (bottom lit, top dim, caption in light blue).

## Not done

No real podcast footage and no real diarized transcript (the fake queue's reply and a hand-written file). No name label on a panel. No face tracking: a panel is a centre crop of its half, so a person off centre can be cut. No free local route to speaker times. More than two panels.

## Inset and circle (7 Dec 2026)

- `--layout inset --with cam.mp4` or `--layout circle --with cam.mp4`: the `--with` video small in the bottom right corner over this one, which keeps its own size (a webcam over a screen recording). `circle`: a disc 28 percent of the width across, cut from the middle of the webcam, with a thin white ring. `inset`: a box at most 32 percent of the width and half the height, with a thin white edge. Sound as the other layouts: both when both have one, else the one there is. As long as the shorter video. No `--speakers`.
- Measured: a 1920x1080 test screen with a 9:16 webcam clip: circle and box inside the frame (checked by eye at 3 s); the first box at 32 percent of the width alone ran off the top, so its height is capped. Sound -15.5 dB mean.

