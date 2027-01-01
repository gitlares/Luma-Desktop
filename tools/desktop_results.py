"""Report the three-window physical comparisons without mixing process boundaries."""
import argparse
import csv
import math
from pathlib import Path
from statistics import median


def scene(path):
    with path.open(newline="") as stream:
        rows = list(csv.DictReader(stream))
    keys = {(r["boundary"], int(r["repeat"])) for r in rows}
    expected = {(name, i) for name in ("core", "client", "session") for i in range(1, 4)}
    if keys != expected or len(rows) != len(expected):
        raise ValueError(f"{path} requires three observations of each process boundary")
    if {r["scene"] for r in rows} != {path.stem} or len({r["server"] for r in rows}) != 1:
        raise ValueError(f"{path} contains a different workload or multiple desktops")
    duration = 10 if path.stem == "sidebar" else 15
    if any(not duration <= float(row["seconds"]) <= duration + 1 for row in rows):
        raise ValueError(f"{path} contains an unexpected sample duration")

    def read(boundary, column):
        values = [float(r[column]) for r in rows if r["boundary"] == boundary]
        if not all(math.isfinite(v) and v >= 0 for v in values):
            raise ValueError(f"Invalid {column} in {path}")
        return median(values)

    return [
        *(f"{read(part, 'pss_mib'):.2f}" for part in ("core", "client", "session")),
        *(f"{read(part, 'cpu_percent'):.3f}" for part in ("core", "session")),
        *(f"{read(part, col):.2f}" for col in ("vram_mib", "gfx_ms") for part in ("core", "session")),
    ]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", type=Path, help="Directories from measure-session.py")
    args = parser.parse_args()
    print("| Run | Scene | Core MiB | Client MiB | Session MiB | Core CPU % | Session CPU % "
          "| Core VRAM MiB | Session VRAM MiB | Core gfx ms | Session gfx ms |")
    print("|---|---|" + "---:|" * 9)
    for run in args.runs:
        for workload in ("empty", "notes", "sidebar"):
            print("| " + " | ".join([run.name, workload, *scene(run / (workload + ".csv"))]) + " |")
