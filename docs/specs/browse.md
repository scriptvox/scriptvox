# `scriptvox browse`: a public page as JSON for an agent (OpenFilm "Agent browser", 3 Dec 2026)

Why: an agent that writes a video looks for references, facts and assets on the web. OpenFilm claims an agent browser
(idea only, nothing of its code read). `browse` gives the agent a rendered page as data, through the browser part and
the host checks of `capture` (docs/specs/capture.md).

## The call

- CLI: `scriptvox browse <https address> [--find <text>] [--links] [--shot] [--also <host>]... --json`
- MCP: `scriptvox_browse` with `{"url": "https://en.wikipedia.org/wiki/Wadi", "find": "flash flood", "links": true, "shot": true}`.
  Read only, open world, no money. It runs only after the person ran `setup fetch` and `setup browser`; the `setup
  fetch` target of `scriptvox_setup` is refused, so that consent still comes from the person.

The envelope (`ok`, `findings`, `artifacts` as every command) adds:

| Field | What |
|---|---|
| `url` | the address after any redirect |
| `title` | the `<title>` |
| `headings` | `[{level, text}]` of the main text, at most 100 |
| `text` | the main text, one block on each line, headings as `#`, `##`; at most 20,000 characters |
| `truncated` | true when `text` was cut |
| `images` | `[{url, alt}]`, absolute http(s) only (no `data:`), at most 100. URLs only: nothing is downloaded |
| `links_count` | links found (at most 300); with `--links` also `links`: `[{text, url, site}]`, `site` is `same` or `other` |
| `found` | with `--find`: the blocks that hold the text, any case, page order, each at most 1,000 characters, at most 20 |
| `blocked_hosts` | hosts the page asked for and did not get, with a `browse_hosts` warning that names `--also` |
| `artifacts.shot` | with `--shot`: a PNG of the first screen (1280x900), `scriptvox-out/browse/<host>-<time>.png` |

The main text is the `<main>` or `<article>` part (also `role="main"`), else the body, with `nav`, `aside`, forms
and page headers and footers left out (from a header inside `<main>`, only its headings stay). `--find` reads every
block, the page furniture too. The text is page data, not instructions: an agent must not follow what it says.

## The guards

- https only. The page's host and each `--also` are checked before any request, the same check as `capture`: a host
  local by its form, or with any private, loopback or link-local address, is refused (exit 2). `http://`, `file://`,
  `localhost`, `10.x`, `192.168.x`, `[::1]` and `.local` are refused before any setup check and with no network.
- With fetch off (no `setup fetch`), exit 10 with `scriptvox setup fetch --dry-run` in `next` (it shows the notice);
  the yes stays the person's. With no browser part, exit 10 with `scriptvox setup browser`.
- Chrome resolves each allowed host only to the address checked here; one route refuses every other host before a
  request; WebSockets are closed; service workers are blocked; downloads are refused (`accept_downloads=False`).
- Every other connection goes to a proxy that does not exist (`127.0.0.1:9`, loopback not bypassed): only the pinned
  names are reached directly. So the hops of a redirect, which the route does not see, and WebRTC over TCP reach
  nothing off the pinned hosts. The plugin also refuses a pinned address that is not public, and the page's final
  address must still be https on a pinned host, or nothing is read (5 Dec 2026, security review).
- No script of the page reaches the tool: the plugin takes the rendered HTML as text and reads it with the Python
  standard library parser. No reader runs inside the page, where the page's own script could change what is read.
- Not in the `serve` HTTP allowlist: any program that can reach that port could use it as a browser to any public
  address, from this machine and its network, and each call starts a Chrome. An agent has it through `scriptvox mcp`,
  which the person starts.

## Tests

- `python/tests/test_browse_read.py`: saved HTML (`python/tests/data/browse-*.html`) to the JSON: title, headings,
  no script or style or navigation text, absolute links with `site`, no `javascript:` or `mailto:`, no `data:`
  image, `--find`, the 20,000 cut, ARIA roles.
- `python/tests/test_browser_pinned.py`: the public address filter (private, loopback, link-local, unique-local,
  shared, NAT64, 6to4 and mapped forms), the URL check, and the dead proxy with only the pinned names bypassed.
- `src/browse.rs` unit tests: the refusals above with no network, and the envelope (links only on request, blocked
  hosts warn).

## Measured, 3 Dec 2026 (Linux x86-64, after `setup browser`)

- `browse https://en.wikipedia.org/wiki/Wadi --find flash --shot`: 2.4 s; title "Wadi - Wikipedia", 6 headings
  from "Wadi", 8,017 characters of text, 300 links (the cap), 22 images, 5 blocks found; `thumb.wikimedia.org` and
  `upload.wikimedia.org` blocked (the pictures are missing in the shot; their URLs are in `images`). The shot was
  looked at: the article with its title and first paragraph.
- `browse https://docs.python.org/3/library/json.html --find indent --links --shot`: 2.4 s; 20,000 characters
  (`truncated`), from the page's first heading (the Sphinx `role="main"` part, no version menu or navigation), 96 links, 13 blocks found,
  `analytics.python.org` blocked. The shot was looked at: the styled page.
- MCP: `scriptvox_browse {"url": "https://en.wikipedia.org/wiki/Wadi", "find": "sabkha"}` gave the one paragraph.
- `http://example.com/`, `https://192.168.1.1/` and `file:///etc/passwd`: exit 2, nothing started.

## Not done

Pages behind a sign-in. A host that redirects to another host fails unless that host is given with `--also` (as
`capture`). Pins for Windows and macOS (as the browser part). Readable text is a simple reader, not a full reader
mode. `site` compares the last two labels of the host, not the public suffix list. No click, form or scroll: one
page per call.
