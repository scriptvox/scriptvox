# SPDX-FileCopyrightText: 2026 ScriptVox contributors
# SPDX-License-Identifier: Apache-2.0
"""`scriptvox browse`: saved HTML to the JSON it returns (plugins/browser). No browser and no network."""

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("svx_browser_read", ROOT / "plugins/browser/scriptvox_browser/__main__.py")
browser = importlib.util.module_from_spec(spec)
spec.loader.exec_module(browser)
HTML = (Path(__file__).parent / "data/browse-page.html").read_text()


def test_page_to_json():
    j = browser.read_page(HTML, "https://en.example.org/wiki/Rain", "RAIN")
    assert j["title"] == "Rain & Rivers"
    assert j["headings"] == [{"level": 1, "text": "Rain and rivers"}, {"level": 2, "text": "Floods"}]
    assert j["text"].splitlines()[:3] == ["# Rain and rivers", "Rivers carry rain to the sea.", "## Floods"]
    # The main text only: no script, style, navigation, banner or footer.
    for no in ("never in text", "hacked", "Site banner", "Footer", "Partner", "color:red"):
        assert no not in j["text"], no
    assert not j["truncated"]
    links = {x["url"]: x for x in j["links"]}
    assert links["https://en.example.org/wiki/Flood#top"] == {
        "text": "too much water", "url": "https://en.example.org/wiki/Flood#top", "site": "same"}
    assert links["https://other.org/x"]["site"] == "other"
    assert links["https://en.example.org/"]["text"] == "Home"
    assert not any(u.startswith(("javascript:", "mailto:")) for u in links)
    assert j["images"] == [{"url": "https://en.example.org/img/river.png", "alt": "A wide river"}]
    # --find reads every paragraph, the page furniture too, in any case, in page order.
    assert j["found"] == ["Rain and rivers", "Rivers carry rain to the sea.", "Rain falls", "Footer rain note"]


def test_long_text_is_cut_and_marked():
    j = browser.read_page("<p>" + "word " * 10000 + "</p>", "https://a.example/")
    assert len(j["text"]) == browser.MAX_TEXT and j["truncated"]
    assert "found" not in j


def test_roles_count_as_their_elements():
    j = browser.read_page((Path(__file__).parent / "data/browse-docs.html").read_text(), "https://docs.example/3/json.html")
    assert j["text"] == "# json\nUse indent for pretty output."
    assert j["links"][0]["url"] == "https://docs.example/3/genindex.html"
