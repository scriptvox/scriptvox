# `scriptvox packs`: element packs by others (3 Dec 2026)

Why: Remotion and others have libraries of elements made by other people. ScriptVox had only its own HTML templates
(`scene-html.md`). Ideas only, no code of any rival.

## Call

- CLI: `scriptvox packs add <folder> --json`, `scriptvox packs list --json`.
- MCP: tool `scriptvox_packs` with `{"subcommand": "add", "args": ["<folder>"]}` or `{"subcommand": "list"}`.
- Brief: `"html": "pack:<pack>/<file>.html"` with `html_data`, or a Lottie file of a pack through the built-in
  template: `"html": "template:lottie", "html_data": {"file": "pack:<pack>/<file>.json"}`.

## A pack

A folder with `pack.toml`:

```toml
name = "svx-shapes"          # a-z, 0-9, -, at most 40
licence = "CC0-1.0"
source = "https://..."
author = "..."
files = ["badge.html", "tile.json"]
```

An HTML template has the contract of the built-in ones: the page clock, `window.scriptvoxData` (the scene's
`html_data`), `window.scriptvoxReady`. `/*BOOT*/` in it is replaced by our helpers (`D`, `onFrame`, `ease`, `el`,
`num`, `lang` and `accent`), as in `crates/scriptvox/html/`.

## Checks

`packs add`:

- reads `pack.toml` and copies only the files it lists into `<data>/packs/<name>/`. The same name again replaces
  the pack (through a temporary folder, then a rename).
- each file: a relative path, no `..`, no dot part, no `\`, a web, picture, sound, video or font kind (the kinds the
  browser part serves), a real file (no symbolic link) that resolves inside the folder, at most 5 MB; the pack at
  most 50 MB.
- the licence, source and author are data only: never a gate, never a note in the video.

`plan` and `make`: a `pack:` reference with no such pack or file is exit 2 before any work, with `packs list` as the
fix. The plan id holds the content of each pack file a scene uses; a brief with no pack keeps its old id.

`make`: the pack is copied into the run folder (`pack-<name>/`, inside the project, so the page route serves it); a
Lottie file's `file` becomes its path there. The page runs under the same rules as any scene page (no network,
project files only). `credits.txt` gets one line per pack used (`Element pack "<name>" by <author>, <licence>,
<source>`), the receipt and `export`'s metadata.json get `packs`.

## Tests

- Unit (`packs.rs`): names and file paths, `..`, absolute, dot parts, kinds; `template:` is not a pack; a brief
  with no pack adds nothing to the id.
- `tests/packs.rs` (no network, no browser): add copies only the listed files, `list` gives licence and `use`;
  a missing pack or file is exit 2; a good pack reaches the browser check (exit 10 with no part); `..`, absolute,
  a wrong kind, a dot file, a missing file and a symbolic link out are each exit 2 and leave no pack; the fixture
  pack adds and its two-scene brief passes the brief checks. `mcp.rs`: `packs add` of a folder outside the read roots
  is refused. Unit: the Lottie path in the run folder is made relative to the project.

## Real run, 3 Dec 2026

A pack made for it (`fixtures/packs/svx-shapes`, CC0 by its maker, rows in PROVENANCE.tsv): `badge.html`, our own template (a circle that grows in, a
dashed ring that turns, the text from `html_data`), and `tile.json`, a Lottie file written by hand (a rounded square
that moves left to right, turns 180 degrees and grows over 2 s). `packs add` (CLI and MCP), `packs list`, then `make`
of a 9:16 brief with one scene each, `tts: none`, `--local-only`: all gates pass but `silence` and `loudness` (warn,
no voice), `html_text` pass for both. `snapshot --at 0.3,1.5,2.4,3.0,4.0` read by eye: the badge in the accent
colour with the text, the ring at other angles; the tile small on the left, then large and turned on the right.
credits.txt has the pack line. The first try failed on scene 2: the Lottie path was absolute and the page asked the
route for it; it is now relative to the project. The run again from `fixtures/packs/svx-shapes` (`r_f5701d`): the same
frames at 1.5 and 3.5 s.

## Not done

No pack from a real third party was tried. No pack registry or download: a pack comes as a folder. A pack template
is not offered in `templates`.
