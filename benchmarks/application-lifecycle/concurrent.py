"""Race fresh external launches against one another on a private Luma preview."""
from pathlib import Path
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time
from probe import trace, wait

if os.getenv("LUMA_DISPOSABLE") != "1" or not os.getenv("LUMA_PREVIEW"):
    raise SystemExit("Use an isolated Luma preview")
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    env = dict(os.environ, XDG_STATE_HOME=tmp, WAYLAND_DEBUG="client")
    docs = [root / f"test{i}.txt" for i in range(10)]
    for p in docs:
        p.write_text("Demo • café")
    children = []
    try:
        for file in docs:
            child = subprocess.Popen([sys.argv[1], file], env=env, stderr=subprocess.PIPE)
            children.append(child)
            threading.Thread(target=trace, args=(child,), daemon=True).start()
        owners = {w["pid"] for w in wait(10)}
        assert len(owners) == 1
        for child in children:
            if child.pid not in owners:
                assert child.wait(8) == 0
        time.sleep(.4)
        ctrl = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        ctrl.connect(os.environ["LUMA_CONTROL"])
        ctrl.send(b"focused close org.luma.Trazo")
        assert {w["pid"] for w in wait(9)} == owners
        ctrl.send(b"focused quit org.luma.Trazo")
        wait(0)
        assert all(child.wait(5) == 0 for child in children)
        print("10 concurrent launches, one owner, 10 then 9 then 0 windows, clean exits")
    finally:
        for child in children:
            if child.poll() is None:
                child.terminate()
                child.wait(5)
