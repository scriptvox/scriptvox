# Your own GPU service (5 Nov 2026)

Most AI rows run on a service you host: `services/gen` holds the queue and the engines for Wan, FLUX.2 klein, Chatterbox, Whisper, ACE-Step, SeedVR2, RIFE, BiRefNet, Demucs, MMAudio and LatentSync. The built-in rows name an example host and do nothing until you add yours.

- Rows: put them in `generators.toml` in the config folder (`~/.config/scriptvox`). A row with the same name replaces the built-in one; a new name is added. Give `base`, `hosts` and, for a private certificate, `ca` with its file in `<config>/ca/`.
- Key: `scriptvox keys set selfhost` (the name of the self-hosted key).
- Vision: `SCRIPTVOX_VISION_URL` or the file `vision-url` in the config folder, any OpenAI-compatible base URL; key with `scriptvox keys set vision`. With none set, nothing is sent.
- `scriptvox providers` shows each row's `service` and `key_set`.

Measured: the rows of the self-hosted pods work through this file on the workstation; an empty config sees the example rows with `key_set: false`.

Names (5 Nov 2026): gateway, engine and key `selfhost`, variable `SCRIPTVOX_SELFHOST_KEY`, row names end in `-self`. They replace older private names, with no alias: nothing is released, so no stranger has the old ones. An old brief stops with "no voice matches" or an unknown row and points to `scriptvox voices` or `scriptvox providers`. An old key entry in `keys.toml` is ignored, so set the key again with `scriptvox keys set selfhost`.

Vision model name (G136): `SCRIPTVOX_VISION_MODEL`, or the file `vision-model` in the config folder, names the model for every vision call. `judge --model` wins over it.

Update 7 Nov 2026 (audit B1, docs part): `services/gen/README.md` is the public start: the three images, the weights list (source, files, licence, date read; revisions were not pinned), one `docker run` line per image, the card it ran on, and how to point a row at your host. No image was built or pushed for this.

## One row on several servers (4 Dec 2026)

One FastWan job peaks at 57.4 GB on one H100, so one server runs one job at a time. To make clips at once, run one server per card and list them all on the row:

```toml
[[generator]]
name = "fastwan22-self"
bases = ["https://gen.your.host/gpu0", "https://gen.your.host/gpu1"]
hosts = ["gen.your.host"]
```

- `bases` is only for a `selfhost` row; each entry is `https://`, or `http://` on 127.0.0.1 or localhost (a GPU server reached by an SSH tunnel, 6 Dec 2026; list `127.0.0.1` in `hosts`). The first becomes the row's `base` (other commands, such as `providers test`, use it). One key (`selfhost`) for all servers. `hosts` lists every host the servers return file URLs on.
- `make` keeps up to 4 plain clip jobs going at once (G201), or as many as the row has servers when that is more (32 at most). Brief `parallel` (1 to 32) sets the number (next part). Each job goes to the next server, round robin. The plan line of the row says `jobs at once spread over 2 servers: 1 <base>, 2 <base>`.
- Each entry of `metrics.generate` has `server` (its number from 1) and `base`, read from the job record (where the job really is), and the progress line says `on server N (<base>)`, so an agent and a person can see the spread.
- Before the jobs go out, each server gets one TCP connect. One that does not answer is skipped, with a `services` finding and a progress line; the other servers take its jobs. A job sent alone (one clip scene, `generate`, a still) goes to the first server that answers. When none answers, all stay and the job fails as before. The connect is per host and port: two servers behind one proxy (`/gpu0`, `/gpu1`) both answer while the proxy does, so a dead one there fails its job. Give each server its own port to be skipped.
- A job keeps the URLs its server gave, so a resume polls that server whichever server is first now.
- Tests: `SCRIPTVOX_FAL_BASE` takes a comma list of loopback servers and works as `bases` (`tests/generate.rs`: two stub servers, 4 clips, 2 on each, the jobs on the two servers overlap).

Not done: least busy instead of round robin (a slower card gets as many jobs as a fast one); a dead server behind a shared proxy is not seen (no `/healthz` check); stills with a character, first frames and scenes from a character go one at a time to the first server that answers; no `make` test reads a real `bases` row (the tests use the `SCRIPTVOX_FAL_BASE` list on a hosted row, and a unit test reads `bases`); not run on two real cards yet.

## More jobs at once: brief `parallel` (4 Dec 2026)

`parallel` in the brief (1 to 32) is how many generated clip jobs `make` keeps going at once. With none it is 4, or one per server of a row with more `bases`, 32 at most. Past 32 is a usage error (exit 2) before any call.

- The jobs go through one pool: when a job ends, the next starts, so `parallel` jobs stay in flight until fewer are left. In flight = min(`parallel`, clip jobs). They spread round robin over the row's servers as before.
- Takes use the same pool: the takes of `takes` on network rows that are not in the store yet go out together (all takes of a judged scene before the vision service scores them, the other takes after the video), round robin over the servers. Each finished take is kept in the store before an error stops the run, so a rerun does not pay for it again. Takes on a row on this machine, and a single take, go one at a time as before.
- Not in the pool, and why: stills, first frames and scenes from a character. A first frame or a character picture must exist before its clip starts, so these run in scene order in the scene loop; moving them means a two-step pool (pictures, then clips). One card or CPU on this machine (`gateway` local) is not shared, so local rows stay one at a time.
- Paid (hosted) rows: nothing changes in the price or the approval. Each job books its cost in state.db before it goes (`plan::reserve`, under a write lock), so 32 jobs at once still cannot pass the approved cap. `parallel` is not part of the plan id: it changes no cost, so an approved plan stays approved.
- The plan (`plan`, `make --plan` and the exit 4 approval stop) gives `generate_at_once`: the number of clip jobs that will go at once. The result gives `metrics.generate_at_once` and, per job, `metrics.generate` with its times, so an agent can check the overlap. The progress line says `generating 12 scenes, up to 8 at once` and `making 6 takes, up to 8 at once`.
- Set it to what your servers take: servers times their `WORKERS` (`services/gen/README.md`). More only waits in the server's queue, and that wait counts against the 900 s each job waits (`GEN_WAIT_S`); past it the job stays on record and a rerun resumes it.
- Test: `tests/generate.rs` `make_keeps_parallel_jobs_in_flight_over_two_servers`: 12 scenes, `parallel` 8, two stub servers on loopback: never more than 8 jobs in flight, 8 at once at some time, 6 jobs on each server; the plan and the result say 8; `parallel` 33 is exit 2.

Not done: not run on real cards with more than 4 jobs; the plan counts every server of the row, the run only those that answer, so the run can give fewer.
