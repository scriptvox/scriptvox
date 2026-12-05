# `export --bundle`: a portable bundle (3 Dec 2026)

Why: NarratoAI and others hand on a project as one folder. ScriptVox had `serve`, a local page, but nothing to send
to a person on another computer. Ideas only, no code of any rival.

## Call

- CLI: `scriptvox export <run_id> --bundle hand/r.zip --json` (or `--bundle hand/r` for a folder only). Not with
  `--dir` (exit 2). The bundle folder must be new or empty (exit 2), so no other file goes into the zip. The other export flags (`--format`, `--gif`, `--timeline`, ...) still work and their files go in.
- MCP: tool `scriptvox_export` with `{"run": "<run_id>", "bundle": "hand/r.zip"}`. Under `scriptvox mcp
  --write-root`, the bundle path must be inside a write root.

## What is in it

The export folder (video.mp4, captions.srt and .vtt, cover.jpg, credits.txt, metadata.json, and what the flags add),
then:

- `brief.json`: the run's request as a brief that `resume --brief` and `make --brief` take (`review::brief_of`).
- `receipt.json`: the plan that ran: plan id, rows, pins, cost, voice, stock and element packs with their terms.
  Its `video` and `credits` are the bundle's own names, not paths of this machine.
- `storyboard.png` (from `make --storyboard`) and `takes.png` (from takes), when the run has them.
- `index.html`: the video, the sheets, the credits and a link to each file. Relative links only, no `file://`, no
  script (`script-src 'none'`), nothing from the network. No `<track>`: the captions are in the picture, and Chrome
  refuses a track from a `file:` page.

With a `.zip` path, the folder is made beside it (`hand/r/`) and the zip holds the same files by the same names.

The envelope: `artifacts.bundle` (the zip, or the folder), `artifacts.bundle_folder` (with a zip), and
`bundle_files` (the relative names, sorted).

## Tests

- Unit (`bundle.rs`): every `src`, `href` and `poster` of the page is a file of the bundle, no `file://`, no
  `<script`, no absolute path, the title escaped; the zip lists the same names as `bundle_files`.
- `tests/make.rs` `export_bundle_is_one_folder_and_a_zip`: a stub run, the files exist, `--bundle` with `--dir` is
  exit 2, the same folder again is exit 2, and no text file of the bundle holds the project's path.
- `mcp.rs`: `--bundle` outside the write roots is refused.

## Real run, 3 Dec 2026

A 6.2 s 9:16 run with two pack scenes (`tts: none`), `export r_f47c2c --bundle hand/r.zip`: 9 files. The zip was
unpacked into another folder and `index.html` opened from `file://` in the pinned headless Chrome: the video loaded
(1080x1920, 6.2 s), no console message, the credits showed the pack line. The first page had a `<track>`, which
Chrome refused from `file:`; it was taken out. The same bundle also came through the MCP tool.
Again after the receipt fix (run `r_f5701d`, the fixture pack): 9 files, no path of the machine in any text file,
the same folder again refused (exit 2).

## Not done

The bundle holds no pack files and no source media, so `brief.json` makes the same video only where those exist.
No storyboard or takes sheet was in the real run (a unit test covers them).
