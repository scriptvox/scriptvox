# SPDX-FileCopyrightText: 2026 ScriptVox contributors
# SPDX-License-Identifier: Apache-2.0
"""The browser part's pinned Chrome (browse, capture): requests stay on the checked public hosts. No browser needed."""

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location(
    "svx_browser_pinned", ROOT / "plugins/browser/scriptvox_browser/__main__.py"
)
browser = importlib.util.module_from_spec(spec)
spec.loader.exec_module(browser)


def test_only_global_addresses_are_public():
    for ip in ["8.8.8.8", "2606:4700::1", "::ffff:8.8.8.8", "64:ff9b::808:808", "2002:808:808::1",
               "[2606:4700::1]"]:
        assert browser.public(ip), ip
    for ip in ["127.0.0.1", "10.0.0.5", "172.16.0.1", "192.168.1.1", "169.254.169.254", "100.64.0.1", "0.0.0.0",
               "192.0.0.8", "198.18.0.1", "240.0.0.1", "255.255.255.255", "224.0.0.1", "::1", "::", "fc00::1",
               "fd12::1", "fe80::1", "ff02::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1", "::127.0.0.1",
               "64:ff9b::a00:1", "64:ff9b:1::1", "2002:a00:1::1", "2002:7f00:1::1", "[::1]", "[fd12::1]",
               "not-an-ip", ""]:
        assert not browser.public(ip), ip


def test_only_https_on_a_pinned_public_host_passes():
    hosts = {"example.com": "93.184.215.14", "bad.example": "10.0.0.5"}
    assert browser.checked("https://example.com/a?b", hosts)
    assert browser.checked("https://EXAMPLE.com:8443/a", hosts)
    assert browser.checked("https://v6.example/", {"v6.example": "[2606:4700::1]"})
    for url in ["http://example.com/", "https://other.example/", "https://169.254.169.254/latest",
                "https://127.0.0.1/", "https://bad.example/", "https://user@10.0.0.1/", "file:///etc/passwd",
                "about:blank", "chrome-error://chromewebdata/"]:
        assert not browser.checked(url, hosts), url


def test_launch_sends_all_but_the_pinned_hosts_to_a_dead_proxy():
    o = browser.launch_options({"example.com": "93.184.215.14", "*": "8.8.8.8", "a.com,b.com": "8.8.8.8",
                                ".wild.com": "8.8.8.8", "inner.example": "10.0.0.5"})
    assert o["proxy"]["server"] == "http://127.0.0.1:9"
    assert o["proxy"]["bypass"] == "<-loopback>,example.com"
    assert "--force-webrtc-ip-handling-policy=disable_non_proxied_udp" in o["args"]
    assert any(a.startswith("--host-resolver-rules=MAP example.com 93.184.215.14") for a in o["args"])
