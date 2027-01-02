"""Time client commits following synthetic input in a disposable Luma preview."""
import os
import json
import socket
import subprocess
import threading
import time
from pathlib import Path

if os.getenv("LUMA_DISPOSABLE") != "1" or not os.getenv("LUMA_PREVIEW"):
    raise SystemExit("Requires a private preview with synthetic files")
control = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
control.connect(os.environ["LUMA_CONTROL"])
gpu = Path("/sys/class/drm/card1/device")
power = next(gpu.glob("hwmon/*/power1_average"), None)
clock = time.monotonic


def key(*codes):
    for down in (1, 0):
        for code in (codes if down else reversed(codes)):
            control.send(f"key {code} {down}".encode())


def measure(binary):
    commit = threading.Event()
    frames = []
    devices = []
    start = clock()
    child = subprocess.Popen(["./" + binary, "--new"], stderr=subprocess.PIPE,
                             env=dict(os.environ, WAYLAND_DEBUG="client", VK_LOADER_DEBUG="all"))

    def events():
        for line in child.stderr:
            if b"vkCreateDevice layer callstack" in line:
                devices.append(1)
            if b"wl_surface#" in line and b".commit()" in line and b"mesa" in line:
                frames.append(clock())
                commit.set()

    reader = threading.Thread(target=events, daemon=True)
    reader.start()
    try:
        assert commit.wait(10)
        first = frames[0] - start
        time.sleep(.5)
        samples = []
        watts = []
        busy = []
        for i in range(20):
            commit.clear()
            t = clock()
            key(38)
            assert commit.wait(2)
            samples.append(round(1000 * (clock() - t), 2))
            if power:
                watts.append(int(power.read_text()) / 1e6)
            if (gpu / "gpu_busy_percent").exists():
                busy.append(int((gpu / "gpu_busy_percent").read_text()))
            time.sleep(.05)
        time.sleep(.6)
        print(json.dumps(dict(binary=binary, first_commit_ms=round(first*1000, 2),
                              key_to_commit_ms=samples, device_creations=len(devices),
                              gpu_board_w=watts, gpu_busy_pct=busy,
                              commit_ms=[round(1000*(t-start), 2) for t in frames])), flush=True)
    finally:
        child.terminate()
        child.wait(5)
        reader.join(2)


for order in range(5):
    variants = ["baseline", "multi", "tuned"]
    for variant in variants[::1 if order % 2 == 0 else -1]:
        measure(variant)
