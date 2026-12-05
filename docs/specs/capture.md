# `scriptvox capture`: a page of your own as scene media (MILESTONE-RIVALS M2, 2 Dec 2026)

Why: video-shotcraft claims product promos made from the user's own pages (idea only, nothing read but its README).
`capture` makes the pictures: the page as it looks, and a clip that scrolls it, for scene `media`.

- `scriptvox capture <https address> --out <new folder> [--size 1080x1920] [--scroll 6] [--also <host>]...`:
  `page.png` (the first screen) and, with `--scroll S` (0 to 30), `scroll.mp4`, the page from top to bottom with an
  eased scroll, H.264 at 30 fps. `--out` must not exist.
- It needs two opt-ins: `setup fetch` (its notice: the page comes from the network, and the choice is the user's) and
  `setup browser`. Not an MCP tool, as `fetch` is not: the opt-in must come from the person.

## The guards

- https only. Each host (the page's, and each `--also`) is checked before any request: a host that is local by its
  form, or that has any private, loopback or link-local address, is refused (the same check as `fetch` and research
  pages). A page inside a network: save it as HTML into the project and use scene `html`.
- Chrome resolves each allowed host only to the address checked here (`--host-resolver-rules`), so a name that
  changes its address between the check and the load (DNS rebinding) is not followed.
- One route refuses every request to another host before it is sent; WebSockets are closed; DNS prefetch is off;
  WebRTC does not use UDP. Chrome keeps its sandbox. (A wildcard "not found" rule beside the pinned hosts made Chrome
  refuse the pinned host too, 2 Dec 2026, so the route does that part.)
- A proxy that does not exist takes every connection but those to the pinned names, so a redirect hop and WebRTC over
  TCP reach nothing else; the page's final address must be on a pinned host (as `browse`, 5 Dec 2026).
- The hosts that the page asked for and did not get are named in `blocked_hosts`, with a `capture_hosts` warning and
  the `--also` to add: a page that loads its styles from another host looks bare without it.

## Measured, 2 Dec 2026

`capture https://www.rust-lang.org/ --scroll 6`: 12.8 s; the page redirects to `rust-lang.org`, which was not
allowed, so the picture had no styles and `blocked_hosts` named `rust-lang.org`. With `--also rust-lang.org`: the
styled page, and a 6 s scroll clip that was looked at. `https://192.168.1.1/` is refused before any request, and no
folder is made. Unit test `sizes_hosts_and_local_pages` (`src/capture.rs`).

## Not done

Pins for Windows and macOS (as the browser part). A shot recipe that turns a capture into a promo scene (zoom on a
part, a cursor). Pages behind a sign-in.
