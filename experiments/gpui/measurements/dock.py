"""Run on a disposable, timed 1080p HDMI session with lab input enabled.

Usage: python3 dock.py SESSION_LOG [--sudo-sampler]
On trusted labs with restricted /proc, the optional flag runs only the
existing process meter under sudo -n. Inspect sample.py before using it.
Use six default tiles, size 35, peak 80, auto-hide, scale 1. Sample the
matching panel and compositor only. The lab operator owns the physical seat.
"""
import argparse
import ctypes
import math
from pathlib import Path
import socket
import struct
import subprocess
import sys
import time


def cpu_clock(pid):
    """POSIX clock for a process, including its threads and excluding children."""
    clock = ctypes.c_int()
    error = ctypes.CDLL(None).clock_getcpuclockid(int(pid), ctypes.byref(clock))
    if error:
        raise OSError(error, f"Cannot read CPU clock for {pid}")
    return clock.value


def intervals(lines):
    flips = [int(row.split()[2]) for row in lines if row.startswith("flip ")]
    deltas = sorted((y - x) / 1000 for x, y in zip(flips, flips[1:]))
    percentiles = [round(deltas[round(q * (len(deltas) - 1))], 3)
                   for q in (.5, .95, .99)] if deltas else []
    return len(flips), percentiles, sum(d > 20 for d in deltas)


def run(log, sudo_sampler):
    lines = log.read_text().splitlines()
    if not any("1920x1080 @ 74973 mHz, scale=1," in l for l in lines):
        sys.exit("Expected a 1920 × 1080 lab at 74.973 Hz and scale 1")
    if not intervals(lines)[0]:
        sys.exit("Start with LUMA_TIMING=1 and wait for presentation")

    def latest(key):
        return next(l.split()[1] for l in reversed(lines) if l.startswith(key + " "))

    pids = [latest("Panel"), latest("Compositor")]
    clocks = [cpu_clock(pid) for pid in pids]
    meter_cmd = [sys.executable, "-I", str(Path(__file__).with_name("sample.py")), "6", *pids]
    if sudo_sampler:
        meter_cmd = ["sudo", "-n", *meter_cmd]
    runtime = Path(latest("Runtime"))
    if not runtime.name.startswith("luma.") or runtime.stat().st_mode & 0o077:
        sys.exit("Expected a private Luma runtime")

    with socket.socket(socket.AF_UNIX) as sock:
        sock.connect(str(runtime / "lab-input"))

        def move(x, y=1052):
            sock.sendall(struct.pack(">BBHH", 2, 0, round(x), y))

        def sample(moving):
            move(960, 1079)
            time.sleep(.4)
            move(960)
            time.sleep(.7)
            with log.open() as stream:
                stream.seek(0, 2)
                meter = subprocess.Popen(meter_cmd, stdout=subprocess.PIPE, text=True)
                begin = [time.clock_gettime(c) for c in clocks]
                start = time.monotonic()
                if moving:
                    for i in range(900):
                        time.sleep(max(0, start + i / 150 - time.monotonic()))
                        move(960 + 125 * math.sin(i / 150 * 4.5))
                time.sleep(max(0, start + 6 - time.monotonic()))
                elapsed = time.monotonic() - start
                cpu = [round((time.clock_gettime(c) - t) * 100 / elapsed, 3)
                       for c, t in zip(clocks, begin)]
                frames = intervals(stream.readlines())
                report = meter.communicate(timeout=10)[0]
                if meter.returncode:
                    sys.exit("Process sampler failed")
                print("motion" if moving else "idle", *frames, "clock_cpu", *cpu,
                      report.strip(), flush=True)

        try:
            for moving in (False, True, True):
                sample(moving)
        finally:
            move(960, 700)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--sudo-sampler", action="store_true")
    args = parser.parse_args()
    run(args.log, args.sudo_sampler)
