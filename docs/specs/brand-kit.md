# Brand kit: one saved file that every brief of a project takes

Gap G214: OpenArt Brand Kit (closed product, public pages read 2 Dec 2026, idea only). The kit is the brand file of
`brand-file.md` (4 Nov): brief field `brand`, the fields of `brief::BRAND_KEYS`, the brief wins, the kit fills the
rest when the brief loads, so `request.json`, `resume` and `replay` hold the full values. Added 2 Dec:

- The kit must be inside the project folder, checked before it is read: else exit 2, `brand ... is outside this
  project folder`, fix "Move the brand file into the project folder".
- A field the kit may not hold (`script`, `scenes` ...) is exit 2 with its own fix ("Drop that field").
- A music file named in the kit is taken next to the kit, as the logo, font and `.cube` look already were. A
  built-in bed, a library name or an address stays as it is.

Agent use: write `kit/brand.json` once, for example `{"accent": "#40C0FF", "caption_size": "large", "font":
"brand.ttf", "logo": {"file": "logo.png"}, "look": "sketch", "outro": {"text": "Made with the kit"}}`, then each
brief takes `{"brand": "kit/brand.json", "scenes": [...]}` through `make --brief b.json --json` or the MCP `make` tool
(`{"brief": "b.json"}`). The field is in `scriptvox schema brief`. `resume --patch` does not take `brand` (give the
fields); `resume --brief` takes a brief with it.

Measured 2 Dec 2026, run r_58da8b (`tts: none`, the kit above with a made-up logo and a Noto font copied as
`brand.ttf`): the request holds the kit's accent, size, font, logo, look and outro; 9 gates pass; sheet by eye: blue
logo top right, blue word highlight, the mono font, the sketch look, the outro text. Run r_7ee0ff, the same kit with
`caption_box: 0`: white captions on the light sketch, gate `contrast` warns (1.1 to 1) with its fix.

Tests: `brief::tests::a_brand_file_fills_missing_fields_and_the_brief_wins` and `tests/brand_kit.rs` (request values,
the brief wins, both refusals with exit 2).

Open: no default kit found without `brand` (each brief names it).
