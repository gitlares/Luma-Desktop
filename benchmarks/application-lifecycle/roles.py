"""Exercise native role activation with a private test user and disposable shells."""
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import time
import probe

if os.getenv("LUMA_DISPOSABLE") != "1" or not os.getenv("LUMA_PREVIEW"):
    sys.exit("Requires a private Luma preview")
control = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
control.connect(os.environ["LUMA_CONTROL"])


def role(name, binary, args, second, count):
    probe.app = "org.luma." + name
    children = []

    def start(options):
        proc = subprocess.Popen([binary, *options], stderr=subprocess.PIPE,
                                env=dict(os.environ, WAYLAND_DEBUG="client"))
        children.append(proc)
        threading.Thread(target=probe.trace, args=(proc,), daemon=True).start()
        return proc

    try:
        owner = start(args)
        probe.wait(1)
        client = start(second)
        assert client.wait(10) == 0
        time.sleep(.6)
        ws = probe.wait(count)
        assert {w["pid"] for w in ws} == {owner.pid}
        if name == "Terminal":
            def shells():
                return {pid for f in Path(f"/proc/{owner.pid}/task").glob("*/children")
                        for pid in f.read_text().split()}
            old = shells()
            assert len(old) >= 2
        for remaining in reversed(range(count)):
            control.send(f"focused close {probe.app}".encode())
            probe.wait(remaining)
            time.sleep(.35)
            if name == "Terminal" and remaining:
                assert len(shells() & old) == 1
        if name == "Notes":
            assert owner.poll() is None
        else:
            assert owner.wait(8) == 0
        print(name, "OK", count, flush=True)
    finally:
        for proc in children:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(5)


if __name__ == "__main__":
    gui, terminal, calculator = sys.argv[1:]
    role("Calculator", calculator, [], [], 1)
    role("Finder", gui, ["--finder"], ["--finder", os.environ["HOME"]], 2)
    role("Settings", gui, ["--settings"], ["--settings-network"], 1)
    role("Terminal", terminal, [], [], 2)
    role("Notes", gui, ["--notes"], ["--notes"], 1)
