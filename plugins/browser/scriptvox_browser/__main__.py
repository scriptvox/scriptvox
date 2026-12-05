"""scriptvox_browser: one HTML scene to PNG frames with alpha, in a pinned headless Chrome, frame by frame.

Job on stdin (JSON): {"html": file, "root": project folder, "width", "height", "fps", "seconds", "out": folder,
"chrome": the pinned headless shell, "max_s": time limit, "data": a template's data or null}. Writes out/000001.png ... and prints one JSON line:
{"frames": n, "boxes": [...]} (the text boxes of the last frame, for the gates).

Rules (docs/specs/scene-html.md): the page is untrusted. Every request goes through one route that serves only files
under `root` (real path checked) and refuses all else, so the page reaches no network and no other file. The clock is
ours: time moves only when a frame is taken, never in real time. Own code under Apache-2.0; no code of a rival read.
"""

import ipaddress
import json
import mimetypes
import re
import sys
import time
from pathlib import Path
from urllib.parse import unquote, urlparse

ORIGIN = "https://scene.scriptvox.invalid"

# What a page may load: web, picture, sound, video and font files. Never a dot path (`.env`, `.git`), except the
# run folders under `.scriptvox/runs`, where `make` writes a template page.
KINDS = {".html", ".htm", ".css", ".js", ".mjs", ".json", ".geojson", ".svg", ".png", ".jpg", ".jpeg", ".webp", ".gif",
         ".avif", ".woff", ".woff2", ".ttf", ".otf", ".mp4", ".webm", ".mp3", ".wav", ".ogg", ".m4a"}


def allowed(root: Path, p: Path) -> bool:
    if not p.is_relative_to(root) or not p.is_file() or p.suffix.lower() not in KINDS:
        return False
    parts = p.relative_to(root).parts
    dots = [x for x in parts[:-1] if x.startswith(".")]
    if parts[-1].startswith("."):
        return False
    return not dots or list(parts[:2]) == [".scriptvox", "runs"] and len(dots) == 1

# The page clock: requestAnimationFrame, Date, performance.now and every Web Animation (CSS animations and
# transitions too) follow `__svxSeek(ms)`. A page that draws with timers gets the `scriptvox:frame` event instead.
CLOCK = """
(() => {
  let now = 0;
  const start = Date.UTC(2026, 0, 1);
  const rafs = new Map();
  let next = 0;
  window.requestAnimationFrame = (cb) => { rafs.set(++next, cb); return next; };
  window.cancelAnimationFrame = (i) => { rafs.delete(i); };
  performance.now = () => now;
  const RealDate = Date;
  class SvxDate extends RealDate {
    constructor(...a) { if (a.length) { super(...a); } else { super(start + now); } }
    static now() { return start + now; }
  }
  window.Date = SvxDate;
  window.__svxSeek = async (ms) => {
    now = ms;
    for (const a of document.getAnimations()) { a.pause(); a.currentTime = ms; }
    const cbs = [...rafs.values()];
    rafs.clear();
    for (const cb of cbs) { try { cb(ms); } catch (e) { console.error(String(e)); } }
    window.dispatchEvent(new CustomEvent("scriptvox:frame", { detail: { t: ms / 1000 } }));
    await document.fonts.ready;
  };
  window.__svxBoxes = () => {
    const out = [];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const n = walk.currentNode;
      const t = n.textContent.trim();
      if (!t) continue;
      const r = document.createRange();
      r.selectNodeContents(n);
      for (const b of r.getClientRects()) {
        if (b.width > 0 && b.height > 0) out.push({ text: t.slice(0, 32), x: b.left, y: b.top, w: b.width, h: b.height });
      }
    }
    return out;
  };
})();
"""


def serve(root: Path):
    """The one route: files under `root` only."""

    def route(r):
        u = urlparse(r.request.url)
        if r.request.url.startswith("data:"):
            return r.continue_()
        if f"{u.scheme}://{u.netloc}" != ORIGIN:
            return r.abort("blockedbyclient")
        p = (root / unquote(u.path).lstrip("/")).resolve()
        if not allowed(root, p):
            return r.fulfill(status=404, body="")
        ctype = mimetypes.guess_type(p.name)[0] or "application/octet-stream"
        return r.fulfill(status=200, body=p.read_bytes(), headers={"content-type": ctype})

    return route


def public(ip: str) -> bool:
    """True when `ip` is a global address, also when an IPv6 form carries an IPv4 one (mapped, compatible, NAT64
    64:ff9b::/96 and 64:ff9b:1::/48, 6to4 2002::/16). The same ranges as `local_ip` in `http_rows.rs`. An IPv6 pin
    comes in brackets, as the MAP rule takes it."""
    try:
        a = ipaddress.ip_address(ip.removeprefix("[").removesuffix("]") if ip.startswith("[") else ip)
    except ValueError:
        return False
    if a.version == 6:
        n = int(a)
        if n >> 80 == 0x64FF9B0001:
            return False
        inner = a.ipv4_mapped or a.sixtofour
        if inner is None and (n >> 32 == 0 or n >> 32 == 0x64FF9B << 64):
            inner = ipaddress.IPv4Address(n & 0xFFFFFFFF)
        if inner is not None:
            return public(str(inner))
    return a.is_global and not a.is_multicast


def checked(url: str, hosts: dict) -> bool:
    """An https URL on a pinned host whose pinned address is public."""
    u = urlparse(url)
    return u.scheme == "https" and u.hostname in hosts and public(hosts[u.hostname])


def launch_options(hosts: dict) -> dict:
    """Chrome for `pinned`: each pinned host resolves only to its checked address and is reached directly; every other
    connection (a redirect to another host, an address, WebRTC over TCP) goes to a proxy that does not exist, so it
    reaches nothing, also where the route does not see it (the hops of a redirect)."""
    # Chrome will not keep a wildcard "not found" rule beside a pinned host, so other names are stopped by the proxy.
    rules = ", ".join(f"MAP {n} {ip}" for n, ip in hosts.items())
    # Only plain names go on the bypass list: a wildcard or a list separator in a name would open more than that host.
    direct = [n for n in hosts if re.fullmatch(r"[a-z0-9-]+(\.[a-z0-9-]+)+", n) and public(hosts[n])]
    return {
        "args": [
            "--disable-gpu",
            "--force-color-profile=srgb",
            "--disable-extensions",
            "--mute-audio",
            "--hide-scrollbars",
            f"--host-resolver-rules={rules}",
            "--dns-prefetch-disable",
            "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
            "--webrtc-ip-handling-policy=disable_non_proxied_udp",
        ],
        "proxy": {"server": "http://127.0.0.1:9", "bypass": ",".join(["<-loopback>", *direct])},
    }


def pinned(p, job, w, h):
    """Chrome with only the checked hosts (`hosts`: {name: address}, pinned by ScriptVox; no DNS rebinding). A
    request to any other host is refused by the route before it is sent, or else reaches only the dead proxy.
    Returns (browser, page, blocked hosts)."""
    hosts = job["hosts"]
    if not hosts or not all(public(ip) for ip in hosts.values()):
        raise SystemExit("a pinned host has an address that is not public")
    blocked = set()

    def route(r):
        url = r.request.url
        if url.startswith("data:") or checked(url, hosts):
            return r.continue_()
        u = urlparse(url)
        blocked.add(u.hostname or u.scheme)
        return r.abort("blockedbyclient")

    b = p.chromium.launch(executable_path=job["chrome"], headless=True, chromium_sandbox=True, **launch_options(hosts))
    ctx = b.new_context(viewport={"width": w, "height": h}, device_scale_factor=1, service_workers="block",
                        accept_downloads=False)
    ctx.route("**/*", route)
    ctx.route_web_socket("**/*", lambda ws: ws.close())
    page = ctx.new_page()
    page.goto(job["url"], wait_until="load", timeout=45000)
    page.wait_for_timeout(800)
    # The page as it is now, after any redirect or move of its own: still on a checked host, or nothing is read.
    if not checked(page.url, hosts):
        b.close()
        raise SystemExit("the page ended on a host that was not checked")
    return b, page, blocked


def capture(job) -> None:
    """`scriptvox capture`: a live page of the user's own, as a picture and an optional scroll clip."""
    w, h = int(job["width"]), int(job["height"])
    out = Path(job["out"])
    out.mkdir(parents=True, exist_ok=True)
    from playwright.sync_api import sync_playwright

    with sync_playwright() as p:
        b, page, blocked = pinned(p, job, w, h)
        page.screenshot(path=str(out / "page.png"), type="png")
        frames = 0
        scroll = float(job.get("scroll") or 0)
        if scroll > 0:
            fps = int(job.get("fps", 30))
            frames = max(1, round(scroll * fps))
            height = page.evaluate("() => document.documentElement.scrollHeight - window.innerHeight")
            for i in range(frames):
                k = i / max(1, frames - 1)
                k = k * k * (3 - 2 * k)
                page.evaluate("y => window.scrollTo(0, y)", height * k)
                page.screenshot(path=str(out / f"s{i + 1:06d}.png"), type="png")
        b.close()
    print(json.dumps({"frames": frames, "blocked": sorted(blocked)}))


# `scriptvox browse` (docs/specs/browse.md): the page as data for an agent. The rendered HTML is read here as text by
# the standard library parser; nothing of the page runs in this process, and no reader runs inside the page, where
# its own script could change what is read.
SKIP = {"script", "style", "noscript", "template", "svg", "iframe", "canvas", "object", "head", "select"}
# Page furniture, left out of the main text. From a header inside <main> or <article> only its headings stay (the title).
FURNITURE = {"nav", "aside", "form"}
# An ARIA role counts as its element (Sphinx and other doc pages have no <main>).
ROLES = {"main": "main", "navigation": "nav", "banner": "header", "contentinfo": "footer", "complementary": "aside",
         "search": "form"}
BLOCKS = {"p", "div", "li", "ul", "ol", "h1", "h2", "h3", "h4", "h5", "h6", "section", "article", "main",
          "blockquote", "pre", "dd", "dt", "dl", "tr", "table", "figcaption", "br", "hr", "td", "th", "caption"}
VOID = {"br", "hr", "img", "input", "meta", "link", "source", "wbr", "area", "base", "col", "embed", "track"}
MAX_TEXT, MAX_LINKS, MAX_IMAGES, MAX_FOUND, MAX_PARA = 20000, 300, 100, 20, 1000


def site(host: str) -> str:
    # ponytail: the last two labels, not the public suffix list; `a.co.uk` and `b.co.uk` count as one site.
    return ".".join((host or "").lower().split(".")[-2:])


def read_page(html: str, url: str, find: str | None = None) -> dict:
    """Rendered HTML to the JSON `browse` returns: title, headings, the main text, links, images, and the
    paragraphs that hold `find` (any case)."""
    from html.parser import HTMLParser
    from urllib.parse import urljoin

    blocks = []  # [text, in main or article, in page furniture, heading level]
    links, images, seen_links, seen_images = [], [], set(), set()
    page_site = site(urlparse(url).hostname)

    class P(HTMLParser):
        def __init__(self):
            super().__init__(convert_charrefs=True)
            # The open elements: (tag, what it counts as).
            self.open, self.buf, self.title, self.a = [], [], None, None

        def inside(self, names):
            return any(k in names for _, k in self.open)

        def flush(self):
            t = " ".join("".join(self.buf).split())
            self.buf = []
            if t:
                level = next((int(x[1]) for _, x in reversed(self.open) if x in {"h1", "h2", "h3", "h4", "h5", "h6"}), 0)
                main = self.inside({"main", "article"})
                furniture = self.inside(FURNITURE) or self.inside({"header", "footer"}) and not (main and level)
                blocks.append([t, main, furniture, level])

        def handle_starttag(self, tag, attrs):
            a = dict(attrs)
            if tag in BLOCKS:
                self.flush()
            if tag == "a" and a.get("href"):
                self.a = (urljoin(url, a["href"].strip()), [])
            if tag == "img" and not self.inside(SKIP):
                src = urljoin(url, (a.get("src") or "").strip())
                if src.startswith(("https://", "http://")) and src not in seen_images and len(images) < MAX_IMAGES:
                    seen_images.add(src)
                    images.append({"url": src, "alt": " ".join((a.get("alt") or "").split())})
            if tag not in VOID:
                self.open.append((tag, ROLES.get((a.get("role") or "").strip().lower(), tag)))

        def handle_endtag(self, tag):
            if tag in BLOCKS:
                self.flush()
            if tag == "a" and self.a:
                href, text = self.a
                self.a = None
                if href.startswith(("https://", "http://")) and href not in seen_links and len(links) < MAX_LINKS:
                    seen_links.add(href)
                    links.append({"text": " ".join("".join(text).split()), "url": href,
                                  "site": "same" if site(urlparse(href).hostname) == page_site else "other"})
            if any(t == tag for t, _ in self.open):
                while self.open.pop()[0] != tag:
                    pass

        def handle_data(self, data):
            if self.open and self.open[-1][0] == "title" and self.title is None:
                self.title = " ".join(data.split())
            if self.inside(SKIP):
                return
            self.buf.append(data)
            if self.a:
                self.a[1].append(data)

    p = P()
    p.feed(html)
    p.flush()
    main = [b for b in blocks if b[1] and not b[2]] or [b for b in blocks if not b[2]]
    text = "\n".join(("#" * b[3] + " " if b[3] else "") + b[0] for b in main)
    out = {
        "title": p.title or "",
        "headings": [{"level": b[3], "text": b[0]} for b in main if b[3]][:100],
        "text": text[:MAX_TEXT],
        "truncated": len(text) > MAX_TEXT,
        "links": links,
        "images": images,
    }
    if find:
        k = find.casefold()
        out["found"] = [b[0][:MAX_PARA] for b in blocks if k in b[0].casefold()][:MAX_FOUND]
    return out


def browse(job) -> None:
    """`scriptvox browse`: the page as JSON, and with `shot` a picture of its first screen."""
    from playwright.sync_api import sync_playwright

    with sync_playwright() as p:
        b, page, blocked = pinned(p, job, 1280, 900)
        html, final = page.content(), page.url
        if job.get("shot"):
            Path(job["shot"]).parent.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=job["shot"], type="png")
        b.close()
    print(json.dumps({"url": final, "blocked": sorted(blocked), **read_page(html, final, job.get("find"))}))


def main() -> None:
    job = json.load(sys.stdin)
    if job.get("mode") == "capture":
        return capture(job)
    if job.get("mode") == "browse":
        return browse(job)
    root = Path(job["root"]).resolve()
    html = Path(job["html"]).resolve()
    if not html.is_relative_to(root):
        raise SystemExit("the HTML file is outside the project")
    w, h, fps, secs = int(job["width"]), int(job["height"]), int(job["fps"]), float(job["seconds"])
    out = Path(job["out"])
    out.mkdir(parents=True, exist_ok=True)
    frames = max(1, round(secs * fps))
    deadline = time.monotonic() + float(job.get("max_s", 600))
    from playwright.sync_api import sync_playwright

    with sync_playwright() as p:
        b = p.chromium.launch(
            executable_path=job["chrome"],
            headless=True,
            chromium_sandbox=bool(job.get("sandbox", True)),
            args=[
                "--disable-gpu",
                "--force-color-profile=srgb",
                "--disable-background-networking",
                "--disable-extensions",
                "--mute-audio",
                "--hide-scrollbars",
                "--font-render-hinting=none",
                # Channels the request route does not see: WebRTC goes through the (dead) proxy only.
                "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
                "--webrtc-ip-handling-policy=disable_non_proxied_udp",
            ],
            # A proxy that does not exist: anything that slips past the route reaches nothing.
            proxy={"server": "http://127.0.0.1:9", "bypass": "<-loopback>"},
        )
        ctx = b.new_context(viewport={"width": w, "height": h}, device_scale_factor=1, service_workers="block")
        ctx.route("**/*", serve(root))
        ctx.route_web_socket("**/*", lambda ws: ws.close())
        page = ctx.new_page()
        page.add_init_script(CLOCK)
        # A template's data, as plain JSON: the page sets it as text, never as HTML.
        if job.get("data") is not None:
            page.add_init_script("window.scriptvoxData = " + json.dumps(job["data"]) + ";")
        page.goto(f"{ORIGIN}/{html.relative_to(root).as_posix()}", wait_until="load", timeout=30000)
        # A page that loads its own data first (a template's animation file) says so with `window.scriptvoxReady`.
        page.evaluate("() => Promise.resolve(window.scriptvoxReady || null).then(() => true)")
        for i in range(frames):
            if time.monotonic() > deadline:
                raise SystemExit(f"over the time limit at frame {i + 1} of {frames}")
            page.evaluate("ms => window.__svxSeek(ms)", i * 1000.0 / fps)
            page.screenshot(path=str(out / f"{i + 1:06d}.png"), omit_background=True, type="png")
        boxes = page.evaluate("() => window.__svxBoxes()")
        b.close()
    print(json.dumps({"frames": frames, "boxes": boxes}))


if __name__ == "__main__":
    main()
