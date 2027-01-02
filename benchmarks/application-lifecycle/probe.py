"""Run only inside a disposable, empty Luma preview session with private HOME and state."""
import collections
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import socket
import threading
import re
import tempfile
import time

app = os.getenv("PROBE_ID", "org.luma.Trazo")
clock = time.monotonic


live = {}


def trace(child):
    # Never persist protocol messages, titles or input.
    owned = set()
    for line in child.stderr:
        match = re.search(rb"xdg_toplevel[#@](\d+)\.(set_app_id|destroy)", line)
        if match:
            key = (child.pid, match[1])
            if match[2] == b"destroy":
                live.pop(key, None)
            elif app.encode() in line:
                owned.add(key)
                live[key] = {"pid": child.pid, "id": key}
    for key in owned:
        live.pop(key, None)


def windows():
    return list(live.values())


def wait(n):
    until = clock() + 45
    while clock() < until:
        ws = windows()
        if len(ws) == n:
            return ws
        time.sleep(.025)
    raise TimeoutError(n)


def ticks(pids):
    return sum(sum(map(int, Path(f"/proc/{p}/stat").read_text().split()[13:15])) for p in pids)


def metrics(pids):
    m = collections.Counter()
    seen = set()
    for p in pids:
        root = Path(f"/proc/{p}")
        for line in (root / "smaps_rollup").read_text().splitlines()[1:]:
            key, val, *_ = line.split()
            if key in ("Pss:", "Rss:", "Pss_Anon:", "Pss_File:", "Pss_Shmem:"):
                m[key[:-1]] += int(val)
            if key in ("Private_Clean:", "Private_Dirty:"):
                m["USS"] += int(val)
        m["threads"] += len(list((root / "task").iterdir()))
        for fd in (root / "fdinfo").iterdir():
            m["fds"] += 1
            try:
                fields = dict(l.split(":", 1) for l in fd.read_text().splitlines() if ":" in l)
            except FileNotFoundError:
                continue
            client = fields.get("drm-client-id")
            if client and client not in seen:
                seen.add(client)
                for k in ("vram", "gtt"):
                    m[k] += int(fields["drm-memory-" + k].split()[0])
    return dict(m, drm_clients=len(seen), processes=len(pids))


def sample(label, n, pids, elapsed):
    time.sleep(1)
    t = clock()
    start = ticks(pids)
    time.sleep(2)
    cpu = (ticks(pids) - start) * 100 / os.sysconf("SC_CLK_TCK") / (clock() - t)
    compositor = int(os.environ["COMPOSITOR_PID"])
    print(json.dumps(dict(run=label, windows=n, cpu=round(cpu, 3),
                          app_id_ms=round(elapsed * 1000), client=metrics(pids),
                          compositor=metrics([compositor]))), flush=True)


def run(label, folder):
    assert not windows()
    children = []
    exe = str(Path(label).resolve())
    def launch(*args):
        child = sp.Popen([exe, *args], stdout=sp.DEVNULL, stderr=sp.PIPE,
                         env=dict(os.environ, WAYLAND_DEBUG="client"))
        children.append(child)
        threading.Thread(target=trace, args=(child,), daemon=True).start()
    def close(ws):
        assert ws["pid"] in {c.pid for c in children}
        time.sleep(.2)
        with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as control:
            control.sendto(f"focused close {app}".encode(), os.environ["LUMA_CONTROL"])
    try:
        count = int(os.getenv("COUNT", "20"))
        for i in range(1, count + 1):
            if i % 2:
                path = folder / f"{i}.txt"
                path.write_bytes("Luma 🌎 café\r\n".encode("utf-8-sig"))
            else:
                path = folder / f"{i}.rtf"
                path.write_text(r"{\rtf1\ansi {\b Luma} {\i demo}}")
            t = clock()
            launch(path)
            ws = wait(i)
            elapsed = clock() - t
            if label != "baseline" and i > 1:
                assert children[-1].wait(8) == 0
            pids = {w["pid"] for w in ws}
            assert len(pids) == (i if label == "baseline" else 1)
            if i in (1, 2, 5, 10, 20):
                sample(label, i, pids, elapsed)
        if label != "baseline":
            alias = folder / "alias.txt"
            alias.symlink_to(folder / "1.txt")
            launch(alias)
            assert children[-1].wait(5) == 0
            time.sleep(.25)
            assert len(windows()) == count
        while len(ws) > 1:
            close(ws[-1])
            ws = wait(len(ws) - 1)
        for _ in range(int(os.getenv("CYCLES", "0"))):
            launch("--new")
            pair = wait(2)
            assert children[-1].wait(8) == 0
            assert len({w["pid"] for w in pair}) == 1
            close(next(w for w in pair if w["id"] != ws[0]["id"]))
            ws = wait(1)
        sample(label, "retained", {ws[0]["pid"]}, 0)
        close(ws[0])
        wait(0)
        assert all(c.wait(8) == 0 for c in children)
        sample(label, 0, [], 0)
    finally:
        for c in children:
            if c.poll() is None:
                c.terminate()
                c.wait(5)


if __name__ == "__main__":
    if os.getenv("LUMA_DISPOSABLE") != "1":
        sys.exit("Set LUMA_DISPOSABLE=1 only in a private test session")
    for binary in sys.argv[1:]:
        with tempfile.TemporaryDirectory() as folder:
            run(binary, Path(folder))
