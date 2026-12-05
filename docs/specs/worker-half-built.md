# A worker env left half built by a kill (5 Dec 2026)

The flake: `tests/detach.rs` `a_foreground_make_killed_by_its_shell_is_resumed_under_its_out_name` failed once on 4 Dec
2026 under `just ci` with "worker_crashed: the worker exited" on the resume. The test kills the first `make` as soon
as it prints its run id, and that `make` is the first to start the worker, so the kill can land while uv builds the
worker env (`.venv`).

Root cause, shown by killing `uv run` of a fresh worker copy at 0.5 ms and 4 ms steps (the uv cache warm):

- A kill at about 24 ms left `.venv` with uv's first files and no Python. Every later `uv run` refuses it: "cannot be
  used because it is not a valid Python environment (no Python executable was found)". The worker exits at once.
- A kill between about 21 and 100 ms left packages half installed (`No module named 'edge_tts'`, `cannot import name
  'istr' from 'multidict'`): 8 of 56 kill points (two scans), and 1 left no Python. `uv run` and `uv sync` both keep that env as it is.
- Before 20 ms and after the install, the next run worked.

The same holds outside tests: a user who stops the first run (Ctrl-C, a closed terminal) while `prepare_worker` runs
`uv sync` could keep a broken env, then the ready stamp was written over it by the next successful `uv sync`.

Fix (`provision::prepare_worker`, for the worker and every plugin): no stamp means no build finished, so a `.venv` there
is removed before `uv sync`, and a lock file (`.scriptvox-prepare.lock`) keeps two first runs from building at once.
With `SCRIPTVOX_WORKER_SRC` (a checkout, and every test) the worker was built implicitly by `uv run`; it now builds the
same way, its stamp in `.venv/.scriptvox-ready` (removed with the env). Plugins under `SCRIPTVOX_WORKER_SRC` are not
built, as before. `scriptvox worker` (the health check) started the worker with no `prepare_worker`; it now prepares
it too, so no start path builds an env with no stamp. Once per checkout, a `.venv` that `uv run` built before this
change (no stamp) is built again; a process using that env at that moment can fail once (`tests/contract.rs` starts
`python/` directly, not through `SCRIPTVOX_WORKER_SRC`).

Test: `a_worker_env_left_half_built_by_a_kill_is_built_again` makes the no-Python state by hand (`.venv` with uv's
`.gitignore` and `CACHEDIR.TAG` only) and runs `make`: on the old code exit 1 with the 4 Dec message, now exit 0.

Runs (copies of the test binaries and `scriptvox`, so another worktree's build cannot swap them; the env of `just
test`; the machine busy with other builds):

| | Before | After |
|---|---|---|
| `detach.rs`, all tests, default threads | 20 of 20 | 20 of 20 |
| `detach.rs`, all tests, `--test-threads 1` | 20 of 20 | 20 of 20 |
| The killed-foreground test, 3 loops at once on CPU 0 | 30 of 30 | 30 of 30 |
| `resume.rs`, all tests, default threads | 20 of 20 | 20 of 20 |
| `resume.rs`, all tests, `--test-threads 1` | 20 of 20 | 20 of 20 |
| The half-built env test (old `scriptvox` binary, new test) | 0 of 5 | 20 of 20 |

The timed kill did not hit the window in 70 runs of that test before the fix (the window is a few ms of a first
build); the hand-made state fails every time on the old code. Not changed: the test still kills on the early line, not on a real condition;
with the fix any kill point gives a working resume.
