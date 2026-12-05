# Platform limits and screen zones (G057)

`registry/platforms.toml` holds, per platform: frame shapes, maximum length, maximum file size, the screen zones the platform's own controls cover, the date the row was read, and `source` (`official`, or `secondary` for third-party guides that quote the platform).

- `check <run or file> --platform <name>` adds a finding `platform`. A shape is right when the width over the height is within 1% of a listed shape (an encoder may round 1920 to 1918). A wrong shape, or a length or size over the row's limit, fails with exit 3, as any gate does. The finding says the date and the source, and which limits have no value on record and so were not checked.
- `snapshot <target> --safe <name>` shades the row's zones in red on each frame. A row with no zones refuses with exit 2, and says so.
- An unknown name is exit 2 and lists the names.
- With a run that has a zone on record (instagram-reels, tiktok), `check` also adds gate `safe_area` (1 Dec 2026, the lint HyperFrames added in November; idea only): every caption and card text box, measured as gate `text_bounds` measures it, against the part of the frame the platform leaves clear. A box in a zone is a warning, not a failure: it is in the frame, and the platform draws over it. The finding names the first 3 boxes and how far each runs into which zone. A plain file has no text layer, so no `safe_area`. Real run, 1 Dec 2026: a 9:16 run with bottom captions on `tiktok` gave 6 of 9 boxes 308 px into the bottom zone, the 3 centre title cards clear; `snapshot --safe tiktok` showed the same. Test: `safe_area_warns_for_text_under_the_platform_screen` in `src/gates.rs`.

Rules of the table: a limit nobody could read is left out, never guessed. Only YouTube's two rows come from the platform's own page. On 10 Nov 2026 the Meta and TikTok help pages could not be read from this machine (expired certificate), so their rows are `secondary`, and each `note` says what is weak. TikTok publishes no fixed zone: the row gives one guide's reading.

Text limits (2 Dec 2026): `title_max` and `description_max`, with `text_url`, for `write --posts` (`write-posts.md`). Only the YouTube rows have them, from YouTube's own help page.

Not in this slice: the caption margin taken from this table, and more platforms. Tests: `src/platforms.rs` (table, rules, a shape within 1%, filter), `tests/gates.rs` (a real file through `check` and `snapshot`).
