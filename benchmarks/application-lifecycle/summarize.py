"""Render client medians from the raw Linux measurements, in MiB."""
import json
from pathlib import Path
from statistics import median

here = Path(__file__).resolve().parent
runs = [json.loads(line) for file in ("scaling.jsonl", "tuned.jsonl")
        for line in (here / file).read_text().splitlines()]
print("| Build | Windows | PSS | PSS range | USS | VRAM | GTT | CPU % | Threads | Last ID ms | Compositor PSS |")
print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
for n in (1, 2, 5, 10, 20, "retained"):
    for variant in ("baseline", "multi", "tuned"):
        sample = [r for r in runs if r["windows"] == n and r["run"] == variant]
        assert len(sample) == 5
        clients = [r["client"] for r in sample]
        pss = [c["Pss"] / 1024 for c in clients]
        memory = [median(c[k] / 1024 for c in clients) for k in ("USS", "vram", "gtt")]
        cpu = median(r["cpu"] for r in sample)
        threads = median(c["threads"] for c in clients)
        elapsed = median(r["app_id_ms"] for r in sample) or "—"
        comp = median(r["compositor"]["Pss"] / 1024 for r in sample)
        print(f"| {variant} | {n} | {median(pss):.1f} | {min(pss):.1f}–{max(pss):.1f} | "
              + "".join(f"{v:.1f} | " for v in memory)
              + f"{cpu} | {threads} | {elapsed} | {comp:.1f} |")
