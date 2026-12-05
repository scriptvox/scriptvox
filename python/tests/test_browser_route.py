# SPDX-FileCopyrightText: 2026 ScriptVox contributors
# SPDX-License-Identifier: Apache-2.0
"""The browser part's one route (plugins/browser): files of the project only, nothing else. No browser needed."""

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location(
    "svx_browser", ROOT / "plugins/browser/scriptvox_browser/__main__.py"
)
browser = importlib.util.module_from_spec(spec)
spec.loader.exec_module(browser)


class Req:
    def __init__(self, url):
        self.url = url


class Route:
    def __init__(self, url):
        self.request = Req(url)
        self.did = None

    def continue_(self):
        self.did = ("continue",)

    def abort(self, why):
        self.did = ("abort", why)

    def fulfill(self, status, body, headers=None):
        self.did = ("fulfill", status, body)


def go(root, url):
    r = Route(url)
    browser.serve(root)(r)
    return r.did


def test_only_project_files_are_served(tmp_path):
    (tmp_path / "p").mkdir()
    (tmp_path / "p" / "a.css").write_text("body{}")
    (tmp_path / "secret.txt").write_text("no")
    root = (tmp_path / "p").resolve()
    o = browser.ORIGIN
    assert go(root, f"{o}/a.css") == ("fulfill", 200, b"body{}")
    assert go(root, f"{o}/../secret.txt")[1] == 404
    assert go(root, f"{o}/%2e%2e/secret.txt")[1] == 404
    assert go(root, "https://example.com/x.png") == ("abort", "blockedbyclient")
    assert go(root, "file:///etc/passwd") == ("abort", "blockedbyclient")
    assert go(root, "data:image/png;base64,AA==") == ("continue",)


def test_dot_paths_and_other_kinds_are_not_served(tmp_path):
    root = tmp_path.resolve()
    (root / ".env").write_text("KEY=1")
    (root / ".git").mkdir()
    (root / ".git" / "config.json").write_text("{}")
    (root / "notes.txt").write_text("x")
    run = root / ".scriptvox" / "runs" / "r_1"
    run.mkdir(parents=True)
    (run / "scene1.template.html").write_text("<p>")
    o = browser.ORIGIN
    assert go(root, f"{o}/.env")[1] == 404
    assert go(root, f"{o}/.git/config.json")[1] == 404
    assert go(root, f"{o}/notes.txt")[1] == 404
    assert go(root, f"{o}/.scriptvox/runs/r_1/scene1.template.html")[1] == 200

