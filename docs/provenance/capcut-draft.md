# CapCut draft: capcut-cli-david (MIT)

Source: capcut-cli-david 2.5.0 on npm (github.com/Davidb-2107/capcut-cli-david), Copyright (c) 2026 Rene Zander,
Copyright (c) 2026 David Beles, MIT. Read: `docs/draft-schema/00` to `05`, `COMPATIBILITY.md`,
`templates/minimal/draft_content.json`, `dist/utils/draft-meta.js`, `dist/commands/create.js`,
`dist/utils/companion.js`, `dist/utils/draft-token.js`.

Taken as data, in our own Rust (`crates/scriptvox/src/timeline.rs`, `capcut`): the top-level keys of
`draft_content.json` and their empty values, the list of material slots, the keys of `draft_meta_info.json`, the
fields of video, audio and text materials and of a segment, the companion materials per segment (speed,
placeholder info, sound channel mapping, vocal separation; canvas and material colour for video), and the path token
`##_draftpath_placeholder_0E685133-18CE-45ED-8CB8-2904A212EC80_##`. The device id and MAC address of the template
are not copied.

pyJianYingDraft (GPL-3.0) was not read; only the fact that JianYing 6 and later encrypt the draft, as quoted in the
MIT `COMPATIBILITY.md`.
