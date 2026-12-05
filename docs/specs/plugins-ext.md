# `scriptvox plugins` and `scriptvox plugin`: programs by others (3 Dec 2026)

Why: OpenFilm and others let people add their own parts (P12.4, rivals row 71). ScriptVox had element packs
(`packs.md`), which are data. A plugin is a program, so it runs only as a separate process, with no shell and no key variables in its environment.
It is not sandboxed: it runs as you and can read your files.
Ideas only, no code of any rival.

## Calls

- CLI: `scriptvox plugins add <folder> --json`, `scriptvox plugins list --json`, `scriptvox plugins remove <name> --json`.
- CLI: `scriptvox plugin <name> --input <x> [--timeout 60] --json`. `<x>` is a JSON file, `-` for stdin, or the JSON
  itself (a value that starts with `{`).
- CLI only: `scriptvox check <run> --plugin <name> [--plugin <other>] --json` runs gate plugins on a run.
- MCP: `scriptvox_plugins` with `{"subcommand": "list"}` (read only: `add` and `remove` are refused, installing code is
  the person's choice). `scriptvox_plugin` with `{"name": "word-count", "input": {"run_dir": ".scriptvox/runs/r_x"}}`
  is the only way a client runs a plugin (its row: not read only, open world). There `input` must be a JSON object:
  a file path or `-` is refused in `mcp::gate` (as a field and in raw `args`).
- `scriptvox_check` is read only for a client, so `--plugin` on it is refused in `mcp::gate` (MCP and `serve` both
  pass that gate) and is not in its field list.
- Under `scriptvox mcp --read-root/--write-root`, and so in `serve`, a plugin does not run: the roots cannot hold a
  program. Neither `plugin` nor `plugins` is in `serve`'s tool route (403).

## A plugin

A folder with `plugin.toml` and its own files:

```toml
name = "word-count"            # a-z, 0-9, -, at most 40
version = "0.1.0"
licence = "Apache-2.0"
source = "https://..."
author = "..."
description = "One line for an agent."
kind = "gate"                  # step or gate
command = ["gate.py"]          # a program inside the folder, then fixed arguments

[input_schema]                 # the JSON schema of its input
type = "object"
required = ["run_dir"]
```

The program is a file of the folder: a script with a `#!` line and the exec bit, or a binary. A fixed argument that
names a file of the folder is given as its installed path.

## Checks

`plugins add` never runs the plugin. It refuses (exit 2, nothing installed): a bad name or kind, an empty command, a
command part that is absolute, holds `..` or `\`, a program that is not a file of the folder, a symbolic link
anywhere in the folder, more than 500 files or 50 MB. It copies the whole folder into `<data>/plugins-ext/<name>`
(not `<data>/plugins/`, which holds the built-in parts), through a temporary folder and a rename. Before the rename
the copy is checked again (the toml, its `name` equal to the folder name, the files, the program), so a folder changed
while it is copied is refused (exit 2) and an older install stays. The same name again replaces it. `plugin`,
`check --plugin` and `plugins list` check an installed folder the same way: a folder whose toml `name` is not its
folder name is not run and not listed. `plugins remove` checks the name first.

`plugin` runs it:

- `std::process::Command`, no shell. The working folder is the project.
- A clean environment: `env_clear()`, then only `PATH`, `LANG`, `LC_ALL`, `TMPDIR` (and `SYSTEMROOT`, `TEMP`), and
  `SCRIPTVOX_PLUGIN_DIR`. No key variables in its environment, no other variable of ours. Not sandboxed: it runs as
  you and can read your files (`keys.toml` too). The CLI help and the MCP tool text say so. No `--approve`, no plan, no spend flag reaches it.
- The input as JSON on stdin. Only `required` of `input_schema` is checked (exit 2); the rest of the schema is data
  for the agent.
- A time limit (`--timeout`, default 60 s, 1 to 3600; 60 s in `check`): over it the plugin is killed, exit 7. Over
  MCP (`scriptvox_plugin`) the limit is at most 300 s, refused in `mcp::gate` above that: a plugin call holds the
  server, and an agent must not freeze its own server for an hour.
- On Unix the plugin starts in its own process group. On a time-out, and also after a normal exit, the whole group
  gets SIGKILL, so a worker that the plugin started does not stay. On Windows a time-out stops the tree
  (`taskkill /T`), but a worker left after a normal exit is not stopped (no job object yet).
- stdout must be one `scriptvox.result/v1` envelope: `schema`, `ok` as true or false, and `findings` (if any) each
  with `gate`, `status` (pass, warn or fail) and `detail`; at most 2 MB. Anything else is exit 1 with the end of its
  stderr (keys redacted).
- The answer is wrapped in our own envelope: the findings come to the top, each named `plugin:<name>/<gate>` and
  marked `"untrusted": true`; the rest of the answer is `plugin_output: {"untrusted": true, "answer": {...}}`;
  `plugin` holds name, version, kind, licence, source (also `untrusted`). Its `next`, `needs_input`, `run_id` and
  `plan_id` are deleted from the answer. Its `ok: false` is exit 1 with our own message and fix; its `error` text
  stays in `plugin_output`. A plugin's text is data, not instructions: the MCP tool text says so.
- `plugins list` (and `plugins add`): each row is the author's text as is, with `"untrusted": true`.

`check <run> --plugin <name>`: only a `gate` plugin (a step is exit 2), only on a run id as ScriptVox writes one
(`run::safe_id`; a file, a path or `..` is exit 2). The
plugin gets `{"run_id": "<run>", "run_dir": ".scriptvox/runs/<run>"}`. Its findings join the run's; a `fail` is
exit 3. A bad answer or a time limit is a `fail` finding, never a silent pass.

The licence, source and author are data only: never a gate.

## Tests

- Unit (`plugins_ext.rs`): names and command paths; a copied folder whose toml names another plugin, or whose program
  is gone, is refused.
- `tests/plugins_ext.rs` (no network, needs python3): add, list, run with inline and file input, remove, and
  `remove ../data` refused; a fake `OPENAI_API_KEY` and another variable of the caller are not seen by the plugin, its
  working folder is the project; an absolute command, `..` in the program and in an argument, a missing program, a
  wrong kind and a symbolic link are each exit 2 and leave nothing; an installed plugin whose toml `name`
  was changed is exit 2 under both names and not listed; not JSON, no schema and a bad finding are exit 1; a
  plugin whose answer has `next`, `needs_input`, `run_id`, `plan_id` and `error.fix` gets none of them into our
  envelope, its text only under `plugin_output`; a
  plugin that sleeps 30 s with `--timeout 1` is exit 7 in under 10 s; a plugin that starts a sleeping worker leaves
  no process of its group, on a time-out and on a normal exit; the word-count fixture through `plugin`,
  `required` checked, `check --plugin` (its finding joins), a step in `check` refused, a file, a folder that is not a
  run id and `../../outside` in `check --plugin` refused; MCP over
  stdin: `plugins list`, `plugins add` refused, `plugin` with an object input, `check` with `plugin` refused.
- `mcp.rs` unit: `gate` refuses `check --plugin` and `--plugin=`, and `plugins add` and `remove`, and a `plugin`
  input that is not a JSON object (a file, `-`, an array), and a `plugin` timeout over 300 s; the roots check
  refuses `plugin` and `check --plugin`. `tests/serve.rs`: `/v1/tools/plugin` and `/v1/tools/plugins` are 403,
  `/v1/tools/check` with a plugin is refused.
- `mcp.rs`: the tool list cap is 70,000 bytes (68,541 with the 2 tools).

## Real run, 3 Dec 2026

The plugin `fixtures/plugins/word-count` (our own Python, Apache-2.0): a gate that reads the run's `captions.srt` and
warns when a caption page has more than `max_words` words (default 8). A run made for it: a 9:16 brief of 2
sentences, `tts: none`, `--local-only` (`r_70861b`, all gates of `make` pass, 4 caption pages of 7, 9, 11 and 8 words).

- `plugins add fixtures/plugins/word-count`: installed in `~/.local/share/scriptvox/plugins-ext/word-count`;
  `plugins list` shows it as a gate, Apache-2.0.
- `plugin word-count --input '{"run_dir": ".scriptvox/runs/r_70861b", "max_words": 3}'`: warn, "4 of 4 caption
  pages have more than 3 words (cue 1: 7, cue 2: 9, cue 3: 11, cue 4: 8)". With 12: pass.
- `check r_70861b --plugin word-count`: the run's 12 gates (`silence` and `loudness` warn: no voice) and `plugin:word-count/words_per_page` warn, "2 of 4
  caption pages have more than 8 words (cue 2: 9, cue 3: 11)", exit 0.
- `scriptvox mcp` with 3 JSON-RPC lines on stdin: `scriptvox_plugins` list, `scriptvox_plugin` (max 4: warn), and
  `scriptvox_check` with `plugin`: refused (isError, "run the gate with scriptvox_plugin").
- `plugins remove word-count`, then `plugins list`: empty, and `plugins-ext/` is empty.

All of this run again on the final binary, after the `check --plugin` refusal over MCP was added.

## Not done

- No community index or registry and no download: a plugin comes as a folder.
- Kinds are `step` and `gate`. A step runs only through `plugin`, not inside `make`. No card or row plugin (P12.4
  names a card, a row or a step).
- No enforced file scope (P12.4 asks for a declared one): the plugin runs as the user, in the project, and can read
  any file the user can, `keys.toml` too, and reach the network. The clean environment keeps keys out of its
  variables only. A sandbox (a container, landlock, a job object) is the next step.
- The input is checked against `required` only, not the whole JSON schema.
- Ctrl-C in a terminal does not reach the plugin (its own process group) and ScriptVox has no handler that passes it
  on: a plugin can run on after a Ctrl-C until its own end. The time limit still holds while ScriptVox runs.
- On Windows no job object holds the plugin: a worker left after a normal exit runs on.
- Tested on Linux only. On Windows a `#!` script does not run: there the program must be an `.exe`.
- No plugin from a real third party was tried.
- An agent cannot install or remove a plugin over MCP, and no plugin runs under MCP roots or in `serve`, nor through
  `check` over MCP: by choice, until a sandbox holds a plugin to a file scope.
