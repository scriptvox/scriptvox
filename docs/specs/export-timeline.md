# `export --timeline fcpxml,otio --stems` (G053, 8 Nov 2026)

An editor wants the video as a timeline, not one flat file. From the public FCPXML and OpenTimelineIO specifications; no code of OpenChatCut, Venturi, OpusClip or auto-editor read.

- `--stems` (a run id only): `narration.wav` (the voice) and `music.wav` (the bed as it went into the mix, before its level and ducking), 48 kHz stereo, each the video's length.
- `--timeline fcpxml`, `otio` or both: `timeline.fcpxml` (version 1.10: Final Cut Pro, DaVinci Resolve) and `timeline.otio` (OpenTimelineIO JSON: Kdenlive, Resolve and others) next to `video.mp4`. The picture is one clip per shot of `video.mp4`, cut at its shot changes: found with the 4 fps scene test of `analyze` (threshold 0.25), then placed on the exact frame by the same test on every frame of the second around it. With `--stems` the sound is one track per stem (FCPXML: connected clips on lanes -1 and -2, and the picture's own sound at -96 dB); without, the video's own sound.
- Files are named by absolute `file://` URLs, so move the folder and the editor asks to relink.
- The picture still has the captions and cards burned in; `--overlay` writes them alone, but a clean picture without them is not made here.

## Measured, 8 Nov 2026, 2 cores

A 9.47 s `make` run: 3 stills with hard cuts, Kokoro voice, the `calm` bed.

| Check | Result |
|---|---|
| `export --timeline fcpxml,otio --stems` | 0.8 s; 2 WAVs, 2 timelines |
| Parse back with OpenTimelineIO 0.18.1 (PyPI, through uvx) | V1 3 clips, A1 narration.wav, A2 music.wav, each 9.467 s |
| Parse back with Python's XML parser | FCPXML 1.10, 3 spine clips at 0/30s, 100/30s, 181/30s, lanes -1 and -2 |
| Frames 99 and 100, 180 and 181, read by eye | red then green, green then blue: each clip starts on the first frame of its shot |
| The first version, at 4 fps only | cut 1 was 2 frames early (3.27 s for 3.33 s); fixed by the exact-frame step |
| Unit tests | shots cover the video once; OTIO durations add up; FCPXML spine adds up; a path with a space and `&` is escaped |

## Markers and EDL (G192, 1 Dec 2026)

- `--timeline edl`: a CMX 3600 EDL (`timeline.edl`) for older editors. One event per shot (`AA/V`: the picture and
  its own sound; with `--stems`, `V` alone, then one `AA` event per stem from 0). Non-drop timecode at the rounded
  frame rate.
- The chapters (`export`'s scene chapters: each scene's first word, named by its card or first words) are markers in
  all three: FCPXML `<marker>` in the shot clip that holds it, OTIO `Marker.2` on the picture track, EDL `* LOC:`
  lines under the shot event. A one-scene run or a plain file has no chapters, so no markers. Failed gate findings
  are not markers: a finding has no time.
- Real run, 1 Dec 2026 (3 scenes, `tts: none`, 15 s): `export --timeline fcpxml,otio,edl --stems` wrote all three.
  Python's XML parser reads the FCPXML with 3 markers at 0, 144 and 282 frames. OpenTimelineIO 0.18.1 reads the OTIO
  (3 markers, 15 s) and, with its CMX 3600 adapter, the EDL: 2 video events, the stereo stem as 2 audio tracks, 15 s,
  markers at 0, 4.8 and 9.4 s. Test: `chapters_are_markers_and_the_edl_adds_up` in `src/timeline.rs`.
- From the public CMX 3600 and FCPXML descriptions; auto-editor and Descript claims (G192), no code read.

## Timeline import (G203, 2 Dec 2026)

`scriptvox edit <video> --keep-timeline <file>`: an .otio, .fcpxml or .edl of this video, cut in an editor (a shot
removed, a shot trimmed), becomes the `--keep` parts of `edit`: the clips of the first video track (OTIO), the
`asset-clip`s at the top of the FCPXML spine, or the video events of the EDL, each mapped to its source times; gaps
are skipped and touching parts joined. Every clip must come from this video (its file name); a clip of another file,
a part moved before an earlier one, or an FCPXML of `clip` elements is refused (exit 2) with the reason. auto-editor
(FCPXML import, 31.9) and Remotion (OTIO import) claim this; idea only. Test `timelines_read_back_as_keep_parts`
(`src/timeline.rs`): the three files ScriptVox writes read back as their shots, a removed middle shot gives two
parts, a part out of order and another file are refused. Real run, 2 Dec 2026: the OTIO of a 33.4 s video, trimmed to 0 to 8 s and 16 to 33.4 s as an editor would, gave a 25.4 s video; the EDL of the same video kept it whole; `--keep` with it is refused.

## CapCut draft (3 Dec 2026)

`scriptvox export <run> --timeline capcut --json`. MCP: tool `scriptvox_export` with
`{"run": "<run_id>", "timeline": ["capcut"]}` (or `{"args": ["<run_id>", "--timeline", "capcut"]}`). It goes with the
other timelines (`--timeline fcpxml,capcut`).

- Writes the folder `capcut-<run>` next to `video.mp4` and gives it as `artifacts.timeline_capcut`. In it:
  `draft_content.json`, `draft_meta_info.json` and `Resources/` with `video.mp4`, `narration.wav` and `music.wav`
  (hard links when the disk allows, else copies). Copy the folder into CapCut's drafts folder
  (Windows: `%LOCALAPPDATA%\CapCut\User Data\Projects\com.lveditor.draft`; macOS:
  `~/Movies/CapCut/User Data/Projects/com.lveditor.draft`).
- Video track: one segment per shot of `video.mp4` (the same shot cuts as FCPXML). Audio: one track per stem from 0.
  On a run, capcut turns on the stems by itself, so the voice and the music are their own tracks and the picture
  segments are at volume 0. Text track: one segment per cue of the run's `captions.srt`, white, low in the frame.
- Times are microseconds. Each segment starts on its frame (frame times 1e6 / fps, rounded) and lasts to the next
  frame, so the picture segments add up to the draft's `duration` exactly. Cues are cut to the video's length.
- Ids are uuids from sha256 of the run id and a counter: the same run gives the same `draft_content.json`. The draft
  times are the time of the run's `receipt.json`, not the clock. `platform` has no device id or MAC address.
- Media paths are `##_draftpath_placeholder_0E685133-18CE-45ED-8CB8-2904A212EC80_##/Resources/<file>`, the token
  CapCut reads as the draft's own folder, so the folder can move. `draft_meta_info.json` names the folder where
  it was written (`draft_fold_path`, `draft_root_path`); that is not CapCut's folder, and we do not know whether
  CapCut corrects it on its own.
- The picture still has the captions burned in, so the text track shows them a second time until you hide one.

Sources (no CapCut format spec is published; JianYing is the same format):

| Source | Licence | What was taken |
|---|---|---|
| capcut-cli-david 2.5.0, `docs/draft-schema/*.md`, `COMPATIBILITY.md` (npm; github.com/Davidb-2107/capcut-cli-david) | MIT (Rene Zander, David Beles) | field names, microseconds, the material slots, the companion materials of a segment, the UTF-16 range of a text style |
| the same package, `templates/minimal/draft_content.json`, `dist/utils/draft-meta.js`, `dist/commands/create.js`, `dist/utils/companion.js`, `dist/utils/draft-token.js` | MIT | top-level keys and their empty values, the key list of `draft_meta_info.json`, the shape of video, audio and text materials, the path token |
| pyJianYingDraft (github.com/GuanYixuan/pyJianYingDraft), as cited in the MIT docs above | GPL-3.0 | nothing read: only the fact, quoted in `COMPATIBILITY.md`, that JianYing 6 and later encrypt `draft_content.json` |

Our own Rust code; the attribution is in `docs/provenance/capcut-draft.md`.

Checked, 3 Dec 2026, no CapCut here (CapCut has no Linux build):

| Check | Result |
|---|---|
| `validate --strict` of capcut-cli-david 2.5.0 (npm, MIT) on a stub run's draft: references, duplicate ids, companions, zero lengths, length under and over, overlaps, orphan materials, canvas, the meta file | 0 errors, 0 warnings, 13 checks run; 2 skipped (`assets.missing_file` and `timelines.divergence`, both opt-in; the first also skips paths with the `##` token, so our test checks the files) |
| `info` of the same tool | 3.60 s, 1080x1920, 30 fps, 3 tracks, 4 segments |
| Unit test `capcut_draft_adds_up` (`src/timeline.rs`) | 3 shots add up to 9.467 s in microseconds; 2 audio tracks the whole length; a cue past the end is cut, an empty one goes; every id unique and every reference found; an Arabic and emoji cue has a range of 8 UTF-16 units; the same run gives the same draft |
| Test `run_exports_as_a_capcut_draft` (`tests/make.rs`, stub voice, no network) | the JSON parses, the length is the video's within 0.05 s, the voice is an audio track, one text segment per SRT cue, every media path is a file in the folder, a second export gives the same `draft_content.json` byte for byte |
| Unit test in `src/mcp.rs` | `{"run": "r_1", "timeline": ["capcut"]}` is `r_1 --timeline capcut` |

The narration stem is the voice as it went into the mix: `voice_fit.wav` when `make` changed its pace, else
`voice.wav`, else `voice.mp3` (an online voice that nothing converted; before 3 Dec such a run had no stem). Read
from `make`'s code, not tested on a run with a pace change.

Not proven: CapCut opening the draft. The path separator: we write `/Resources/`; capcut-cli-david writes
`\Resources\` and its docs saw both, so CapCut on Windows with our form is not known. JianYing 6 and later, and CapCut versions that keep `draft_content.json`
encrypted, cannot read a plain JSON draft. The text style (size 8, white) is a guess at a readable default, not the
run's caption style. No effects, transitions or keyframes.

## Not done

A person opening the files in Resolve, Final Cut, Kdenlive or CapCut (none runs here). A clean picture without captions. Sound effects and scene ambience as their own stems (they stay in the mix only). A dissolve between shots is found as one cut, or not at all.
