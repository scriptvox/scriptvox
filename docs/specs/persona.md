# Persona: a saved person used by name in any brief (3 Dec 2026)

Gap G215 and MILESTONE-RIVALS row 84: OpenArt AI Influencer and Character Builder (closed product, public pages read
2 Dec 2026, idea only). `character` (`character.md`) kept a person across the scenes of one brief, but nothing was
saved for the next brief. Own design; it reuses the brand kit idea (`brand-kit.md`): the brief wins, the saved file
fills the rest when the brief loads, so `request.json`, `resume` and `replay` hold the full values.

## Commands (CLI and MCP, all `--json`)

- `scriptvox persona add <name> --picture <file> [--picture ...] [--voice <engine:id>] [--look <look>] [--about "..."]`
  - The name is a-z, 0-9 and -, at most 40.
  - 1 to 4 pictures: PNG, JPEG or WebP, at most 10 MB each, inside the project, and plain picture data by their
    first bytes (the media gate).
  - The pictures are copied to `<data>/personas/<name>/<sha256>.<ext>`, and the persona is saved in
    `persona.json` beside them.
  - `--voice` is `engine:id`, for example `kokoro-rust:af_heart`. `--look` is a look name. `--about` is at most 400
    characters.
  - If the name is already saved, `add` replaces that persona and gives `replaced: true`. This is how you edit a
    persona. The old pictures stay on disk until `remove`, so a request from an older run still finds them.
- `persona list` and `persona show <name>` give each persona with:
  - the pictures, each with its full path and sha256;
  - the voice, the look and the about words;
  - `sha256`, the content hash of the persona;
  - `use`, the brief fields that name the persona.
- `persona remove <name>` deletes the persona and its pictures. It works even when a picture is broken.
- MCP has one tool, `scriptvox_persona`, with `{"subcommand": "add", "args": ["maya", "--picture", "m.png"]}`. Unlike
  `plugins add`, it is not refused over MCP: a persona holds only data, never a program.

MCP roots (`scriptvox mcp --read-root --write-root`, and `serve`'s brief check):

- The real guard is in the child. When the roots do not hold the data folder's `personas/`, `scriptvox mcp` starts
  each tool with `SCRIPTVOX_PERSONA_OFF=1`. `serve` does the same, because its project is its only folder.
- With that variable set:
  - `Brief::load` refuses any persona reference (a `persona` field or a `persona:` string) with exit 2: "personas
    are off here", with a fix line;
  - `persona add` and `persona remove` are refused;
  - a stored picture is no longer taken from outside the project.
- When the read roots hold `personas/` but the write roots do not, the value is `write`, which turns off only `add`
  and `remove`.
- The gate checks below are only the first line.

- `persona add` and `persona remove` are refused unless the data folder's `personas/` is inside the write folders.
  The check looks for `add` or `remove` anywhere in the args, so a flag before the subcommand changes nothing.
- A file is read as a brief when its name ends in `.json` or when it starts with `{` or `[`. So `b.txt` or a brief
  with no extension is checked too.
- `persona.json` fails closed: each picture name must be `<sha256>.<ext>` (64 lower hex, the same as its `sha256`),
  or the persona is refused before any path is built.
- Each `--picture` must be inside the read folders, like any other file argument.
- A brief that names a persona (a `persona` field or a `persona:` string) is refused unless `personas/` is inside the
  folders. Without this, a brief could read pictures through the data folder past the roots.

## In a brief

- `"character": {"persona": "maya"}`, or an entry of `characters` (`{"persona": "maya"}`, `name` defaults to the
  persona name). When the brief loads, the character gets these fields, but only when the brief does not set them:
  - `file`: the first picture, the reference picture of `character.md`;
  - `prompt`: the about words;
  - `name`: the persona name.

  The character always gets `persona_sha256`.
- The voice of the first persona fills `tts` and `voice` only when the brief sets neither. Its look fills `look`
  when the brief has none. The order of precedence is: the brief, then the persona, then the brand kit.
- A scene can show a stored picture with `"media": "persona:maya"` (the first picture) or `"persona:maya:2"`. This
  works with no image row. `make` accepts these files from the data folder; they were checked when they were added.
- When the brief loads, the name is checked before it is used in any path. Each picture's sha256 is checked again.
  A persona that is not saved, a bad name or a changed picture is exit 2, and the fix names `persona list`.

## Content hash and plan id

The hash is a sha256 over the pictures' sha256 values (in order), the voice, the look and the about words. It holds
no path, time or name. When the cast has a persona, the plan id input gets `persona`, a list of these hashes. So
any change to a persona gives a new plan id, even a change that no other field shows (for example new about words in
a video with no generated scene). A brief with no persona keeps its old id.

## Real run, 3 Dec 2026 (local only, no network, kokoro-rust)

These steps used the two CC0 repo fixtures `fixtures/media/02-fractal.jpg` and `04-cells.jpg` as the persona's
pictures. They are not a face: there is no free person picture in the repo and no local image row.

1. `persona add maya-1203 --picture 02-fractal.jpg --picture 04-cells.jpg --voice kokoro-rust:af_heart --look warm
   --about "..."`: ok, hash `db1bf263…`.
2. Two different briefs used it. Neither brief had `tts`, `voice` or `look`. Brief 1 had 2 scenes with `persona:maya-1203`
   and `:2`. Brief 2 had 3 scenes with `:2`, the first picture and `:2`. Both ran with `make --local-only`: r_8920ba
   and r_4bc444, all 11 gates pass. Both `request.json` hold the same character (file, prompt, persona,
   `persona_sha256` `db1bf263…`), `tts` kokoro-rust, voice af_heart, look warm, and the same stored picture paths.
   On the `snapshot --sheet` pictures, both videos show the persona's two pictures with the warm look.
3. Edit: `add` again with `--look mono` gave `replaced: true`. The plan ids changed: brief 1 from p_ee15585e… to
   p_b8c8b276…, brief 2 from p_c5a87e61… to p_8e3f5e1f…. Then `add` again with only new about words: brief 1 changed
   to p_3ab286ad…. `make` gave r_2dbdd8, and its sheet shows the same pictures in black and white.
4. MCP `scriptvox_persona`: add, list and remove of a second persona, all ok.
5. `persona remove maya-1203`: ok. After it, `plan` of brief 1 is exit 2 with the fix line.

## Tests

- `tests/persona.rs` runs with no network and with the data folder outside the project. It checks:
  - a bad name, a picture outside the project and a playlist named `.png` are refused;
  - add, list, plan and make work;
  - the request holds the persona, its hash, the prompt and the look;
  - a second `add` with the same name replaces the persona and moves the plan id;
  - a picture changed on disk is exit 2;
  - after `remove`, the brief is exit 2 with the fix line.
- `persona::tests`: names are checked before any path, and the hash covers the content but not the name.
- `mcp::tests`: the `persona` tool's arguments, and the gate lets `persona add` through.

## Not done

- `resume --patch` does not resolve a persona (give the fields). `resume --brief` loads the brief, so it does.

- No consent record for a picture of a real person (G215 asks for one; `voice-consent.md` has the pattern).
- The second and later pictures are scene media only. The reference picture for generated stills is the first
  picture; the others are not sent as extra references.
- No real run with a generated still from a persona on a GPU row. `character.md` has measured that path with a
  `file` character.
