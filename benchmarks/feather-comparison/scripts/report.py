"""Reproduce the short comparison tables and checks without plotting packages."""

from pathlib import Path as P
from collections import defaultdict
from statistics import median
from analyse import read, write, describe, raw, aggregate, summaries, quant
import re


def tables(rows):
    metrics = (
        "pss",
        "uss",
        "anon",
        "cpu",
        "threads",
        "vram_total",
        "card_vram",
        "card_gtt",
        "package_w",
        "gpu_w",
        "flips",
        "delivered_hz",
        "p50",
        "p95",
        "p99",
        "gfx_ms",
        "cpu_ms_per_event",
    )
    combined = defaultdict(list)
    memory = []
    pty = []
    counts = []
    for r in rows:
        tag = r["run"]
        scene = r["scene"]
        if re.fullmatch(
            r"(gpui|tiny|cached|speed)-rows-\d|paced-(gpui|tiny)-\d|dock\d|(gpui|tuned)-(static|load)-\d|(stock|arenas|off|both|glass|shadows)-\d",
            scene,
        ):
            combined[(tag, r["role"], re.sub(r"-?\d$", "", scene))].append(r)
    for path in raw.glob("*/activity.jsonl.gz"):
        tag = path.parent.name
        for a in read(path):
            if a["name"] == "mappings":
                memory.append(dict(run=tag, scene=a["scene"], pid=a["pid"], **a["kib"]))
            if a["name"].startswith("pty-"):
                pty.append(dict(run=tag, **a))
            if a["name"] == "end" and a["exits"]:
                counts.append(dict(run=tag, scene=a["scene"], exits=a["exits"]))
    write("mappings-kib", memory)
    write("pty", pty)
    write("early-exits", counts)
    repeats = []
    for (tag, role, key), subset in sorted(combined.items()):
        for metric in metrics:
            values = [r[metric] for r in subset if r.get(metric) != None]
            if values:
                desc = describe(values)
                desc.pop("ci95_half")
                repeats.append(dict(run=tag, scene=key, role=role, metric=metric, **desc))
    write("repeated", repeats)
    for side in "lf":
        for tag in sorted({r["run"] for r in rows if r["desktop"] == side}):
            a = [r for r in rows if r["role"] == "session" and r["run"] == tag]
            print(tag, len(a), "session intervals", round(sum(r["seconds"] for r in a), 2), "s")
    if counts:
        print(len(counts), "early exits, inspect early-exits.csv")


if __name__ == "__main__":
    rows = aggregate()
    summaries(rows)
    tables(rows)
