"""Replay only inside an isolated physical Luma lab with Notes in front."""
from pathlib import Path
import math
import socket
import statistics
import subprocess
import sys
import time

log = Path(sys.argv[1])
control = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
pids = []
for line in log.read_text().splitlines():
    if line.startswith("Runtime "):
        control.connect(line.split()[1] + "/luma-control")
    if line.startswith(("Panel ", "Notes ", "Compositor ")):
        pids.append(line.split()[1])
if len(pids) != 3 or not all((Path("/proc") / p / "comm").read_text().startswith("luma-") for p in pids):
    sys.exit("Start with a fresh Luma lab and open Notes first.")
if "KMS flip confirmed" not in log.read_text():
    sys.exit("A physical display is required.")


def send(command):
    control.send(command.encode())


def play(mode, seconds=10):
    dock = mode == "dock"
    send("effects " + ("both" if dock else mode))
    time.sleep(0.8)
    offset = log.stat().st_size
    sampler = Path(__file__).resolve().parents[1] / "gpui/measurements/sample.py"
    proc = subprocess.Popen(["sudo", "-n", "python3", "-I", str(sampler), str(seconds), *pids],
                            stdout=subprocess.PIPE, text=True)
    start = time.monotonic()
    hz = 4 if dock else 60
    for n in range(seconds * hz):
        time.sleep(max(0, start + n / hz - time.monotonic()))
        if dock:
            send(f"bench-dock {(0,1,2,3,2,1)[n % 6]}")
        else:
            t = n * math.pi / 60
            send(f"bench-move {round(538 + 448 * math.sin(t))} {round(548 + 50 * math.cos(t))}")
    out, _ = proc.communicate()
    if proc.returncode:
        sys.exit("Sampler failed")
    with log.open() as stream:
        stream.seek(offset)
        flips = [int(line.split()[2]) for line in stream if line.startswith("flip ")]
    if len(flips) < 10:
        sys.exit("Check LUMA_TIMING=1, LUMA_EFFECTS_LAB=1 and Notes focus.")
    gaps = [(b-a)/1000 for a, b in zip(flips, flips[1:])]
    print(mode, "flips", len(flips), "interval ms p50/p95",
          round(statistics.median(gaps), 2), round(statistics.quantiles(gaps, n=20)[18], 2))
    print(out, flush=True)
    send("bench-move 538 262")
    time.sleep(0.5)


try:
    if sys.argv[2:] == ["--dock-only"]:
        for _ in range(3):
            send("bench-dock 4")
            play("dock")
    elif sys.argv[2:] == ["--compare-renderers"]:
        for name in ("both", "dock") * 3:
            play(name, 5)
    else:
        for name in ("off", "shadows", "glass", "both", "dock"):
            play(name)
finally:
    send("effects both")
    send("bench-dock 4")
    send("bench-move 538 262")
