"""Measure a synthetic key round trip in a fresh, private, virtual Luma instance.
Requires the release binary and weston-eventdemo. Never attaches to a user's seat.
"""
import contextlib
import os
from pathlib import Path
import re
import signal
import socket
from statistics import median, quantiles
import subprocess
import tempfile
import time

BINARY = Path(__file__).resolve().parent / "target/release/luma-compositor"
KEY = re.compile(rb"wl_keyboard[#@]\d+\.key\(\d+, \d+, (\d+), (\d+)\)")


@contextlib.contextmanager
def child(argv, env, **kwargs):
    proc = subprocess.Popen(argv, env=env, stdin=subprocess.DEVNULL,
                            stdout=subprocess.DEVNULL, **kwargs)
    try:
        yield proc
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=2)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


def receive(stream, matches):
    signal.alarm(5)
    try:
        for line in stream:
            if matches(line):
                return
        raise RuntimeError("weston-eventdemo stopped before the expected event")
    finally:
        signal.alarm(0)


def timeout(*_):
    raise TimeoutError("Wayland client did not respond in time")


def measure(profile):
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp, contextlib.ExitStack() as stack:
        env = os.environ.copy()
        for key in list(env):
            if key.startswith("LUMA_") or key in ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS"):
                del env[key]
        env.update(XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma",
                   LUMA_KEYBOARD=profile)
        server = stack.enter_context(child([BINARY], env))
        path = Path(tmp) / "luma-control"
        for _ in range(200):
            if path.is_socket():
                break
            if server.poll() is not None:
                raise RuntimeError("Luma did not start")
            time.sleep(.01)
        control = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        control.connect(str(path))
        client = stack.enter_context(child(["weston-eventdemo", "--no-border"],
                                    dict(env, WAYLAND_DEBUG="client"), stderr=subprocess.PIPE))
        receive(client.stderr, lambda l: b"wl_keyboard" in l and b".enter(" in l)
        time.sleep(.2)
        for scenario, modifier in (("plain", None), ("command", 64 if profile == "pc" else 133),
                                   ("control", 37)):
            def send(code, state):
                packet = f"key {code} {state}".encode()
                expected = (str(code-8).encode(), str(state).encode())
                start = time.monotonic_ns()
                control.send(packet)
                receive(client.stderr, lambda l: (m := KEY.search(l)) and m.groups() == expected)
                return (time.monotonic_ns() - start) / 1e6

            times = []
            if modifier:
                send(modifier, 1)
            for i in range(320):
                time.sleep(.005)
                elapsed = send(54, 1)  # C
                send(54, 0)
                if i >= 20:
                    times.append(elapsed)
            if modifier:
                send(modifier, 0)
            percentiles = quantiles(times, n=100, method="inclusive")
            print(profile, scenario, len(times), *(f"{v:.4f}" for v in
                  (median(times), percentiles[94], percentiles[98], max(times))), flush=True)


if __name__ == "__main__":
    signal.signal(signal.SIGALRM, timeout)
    print("profile chord samples p50_ms p95_ms p99_ms max_ms")
    for keyboard in ("pc", "mac"):
        measure(keyboard)
