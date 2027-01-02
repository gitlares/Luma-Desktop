"""Consistency checks for stored evidence. Never infer visibility from a process alone."""

from pathlib import Path as P
from analyse import raw, read
from xml.etree.ElementTree import parse
import gzip, re, struct

for p in raw.rglob("*.gz"):
    data = gzip.open(p).read()
    assert not re.search(
        rb"/home/|/Users/|DBUS_SESSION_BUS_ADDRESS|BEGIN .* KEY|SSH_AUTH_SOCK", data
    ), p
for path in raw.glob("*/samples.jsonl.gz"):
    samples = read(path)
    assert samples
    tag = path.parent.name
    hardware = read(path.parent / "hardware.json.gz")[0]
    assert any('"1920x1080": 75 ' in mode for mode in hardware["mode"]), tag
    assert "llvmpipe" not in str(hardware).lower()
    for s in samples:
        assert s["begin"] < s["end"]
        assert all(str(pid) in s["after"] for pid in s["core"])
        if re.fullmatch(r"[lf]a\d", tag):
            assert s["end"] - s["begin"] >= 60
            assert len(s["samples"]) >= 100
        assert all(r["mem"]["Rss"] >= r["mem"]["Pss"] for r in s["after"].values())
        if re.fullmatch(r"(tiny|gpui)-(process|binary)-\d+", s["scene"]):
            n = int(s["scene"].split("-")[-1])
            assert len(s["clients"]) == n
            assert all(str(pid) in s["after"] for pid in s["clients"])
    if tag in ("lm1", "fm1"):
        assert len(samples) == 50
        assert all(
            s["events"] and len(s["events"]) > 1 for s in samples if "-anim-75-" in s["scene"]
        )
for p in P("screenshots").glob("*.png"):
    with p.open("rb") as f:
        head = f.read(24)
    assert head[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack(">II", head[16:]) == (1920, 1080), p
for p in P("charts").glob("*.svg"):
    parse(p)
print("Checked stored runs, resolutions, counts, scope membership, capture headers and charts.")
