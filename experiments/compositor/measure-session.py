"""Magnolia physical lab. Sample a seat session or GNOME user slice and its optional Notes client."""
import argparse
import csv
import os
from pathlib import Path
import statistics
import sys
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("server", type=int)
parser.add_argument("scene", choices=["empty", "notes", "sidebar", "network", "applications"])
parser.add_argument("--notes", type=int, help="same Notes build started outside the GNOME scope")
parser.add_argument("--tty", default="tty8", help="expected active virtual terminal")
args = parser.parse_args()
proc = Path("/proc")
group = (proc / str(args.server) / "cgroup").read_text().split("::", 1)[1].strip()
server = (proc / str(args.server) / "comm").read_text().strip()
if server not in {"luma-compositor", "gnome-shell"}:
    sys.exit("Unexpected compositor")
if server == "gnome-shell" and "/user@" in group and group.endswith(".service"):
    group = group.split("/user@", 1)[0]
elif not Path(group).name.startswith("session-") or not group.endswith(".scope"):
    sys.exit("Unexpected seat scope")
scope = Path("/sys/fs/cgroup") / group.lstrip("/")
if args.notes and (proc / str(args.notes) / "comm").read_text().strip() != "luma-gpui":
    sys.exit("Expected a Notes client")
clock = os.sysconf("SC_CLK_TCK")


def sample(pid):
    path = proc / str(pid)
    comm = (path / "comm").read_text().strip()
    stat = (path / "stat").read_text().rsplit(")", 1)[1].split()
    ticks = sum(map(int, stat[11:13]))
    fields = {s.split()[0]: int(s.split()[1]) for s in
              (path / "smaps_rollup").read_text().splitlines()
              if s.startswith(("Pss:", "SwapPss:"))}
    if comm == "luma-gpui":
        flags = (path / "cmdline").read_bytes().split(b"\0")
        role = "panel" if b"--panel" in flags else "client"
    elif pid == args.server:
        role = "shell"
    else:
        role = "support"
    gfx, vram = {}, {}
    for fd in (path / "fdinfo").iterdir():
        try:
            drm = dict(line.split(":", 1) for line in fd.read_text().splitlines()
                       if line.startswith("drm-"))
        except FileNotFoundError:
            continue
        if "drm-client-id" not in drm:
            continue
        client = drm["drm-client-id"]
        for key, result in [("drm-engine-gfx", gfx), ("drm-memory-vram", vram)]:
            if key in drm:
                result[client] = int(drm[key].split()[0])
    return role, fields["Pss:"] / 1024, fields.get("SwapPss:", 0) / 1024, ticks, sum(gfx.values()), sum(vram.values()) / 1024


def snapshot():
    if Path("/sys/class/tty/tty0/active").read_text().strip() != args.tty:
        sys.exit("Physical lab lost the seat")
    ids = set()
    for path in scope.rglob("cgroup.procs"):
        try:
            ids.update(map(int, path.read_text().split()))
        except FileNotFoundError:
            continue
    if args.notes:
        ids.add(args.notes)
    rows = {}
    for pid in ids:
        try:
            rows[pid] = sample(pid)
        except (ProcessLookupError, FileNotFoundError, KeyError):
            continue
    if args.server not in rows or (args.notes and args.notes not in rows):
        sys.exit("A required process exited")
    return rows


def total(row, index, roles):
    return sum(v[index] for v in row.values() if v[0] in roles)


def measure():
    length = 10 if args.scene == "sidebar" else 15
    start = time.monotonic()
    frames = []
    for n in range(length + 1):
        time.sleep(max(0, start + n - time.monotonic()))
        frames.append(snapshot())
    elapsed = time.monotonic() - start
    for label, roles in [("core", {"shell", "panel"}), ("client", {"client"}),
                         ("session", {"shell", "panel", "support", "client"})]:
        def median(index):
            return statistics.median(total(row, index, roles) for row in frames)

        def delta(index):
            return sum(max(0, frames[-1][pid][index] - frames[0][pid][index])
                       for pid in frames[0].keys() & frames[-1].keys() if frames[-1][pid][0] in roles)

        yield [label, round(median(1), 2), round(median(2), 2),
               round(100 * delta(3) / clock / elapsed, 3), round(median(5), 2),
               round(delta(4) / 1e6, 2), len(frames[0]), len(frames[-1]), round(elapsed, 2)]


writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow("server scene repeat boundary pss_mib swap_pss_mib cpu_percent vram_mib gfx_ms start_pids end_pids seconds".split())
for repeat in range(3):
    for row in measure():
        writer.writerow([server, args.scene, repeat + 1, *row])
    sys.stdout.flush()
