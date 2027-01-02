"""Check pointer shapes, the waiting ball and idle cost in a private virtual lab.

Run inside lab.sh's runtime directory with LUMA_PREVIEW=1 LUMA_CURSOR=1. Usage:
probe-cursor.py COMPOSITOR_PID NOTES_PID OUTPUT_DIR. Only those two processes are touched.
"""
import os
from pathlib import Path
import signal
import socket
import struct
import sys
import threading
import time

server, notes = map(int, sys.argv[1:3])
out = Path(sys.argv[3])
out.mkdir(parents=True, exist_ok=True)


def get(n):
    data = stream.read(n)
    assert len(data) == n
    return data


def connect():
    global s, stream, w, h
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(5)
    s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], "preview.sock"))
    stream = s.makefile("rb")
    s.sendall(get(12)); get(2); s.sendall(b"\1"); get(4); s.sendall(b"\1")
    w, h = struct.unpack("!HH", get(4)); get(16); get(int.from_bytes(get(4), "big"))


def screen():
    s.sendall(struct.pack("!BBHHHH", 3, 0, 0, 0, w, h))
    get(4); get(12)
    return get(w * h * 4)


def move(x, y):
    s.sendall(struct.pack("!BBHH", 5, 0, x, y))


def shot(name, x, y, r=40):
    pixels = screen()
    left, top = max(0, x - r), max(0, y - r)
    rows = [pixels[(j * w + left) * 4:(j * w + left + 2 * r) * 4] for j in range(top, top + 2 * r)]
    (out / f"{name}-{2 * r}x{2 * r}.rgba").write_bytes(b"".join(rows))
    return b"".join(rows)


def cost(seconds):
    def read():
        cpu = Path(f"/proc/{server}/schedstat").read_text().split()[0]
        status = Path(f"/proc/{server}/status").read_text()
        switches = next(l for l in status.splitlines() if l.startswith("voluntary")).split()[1]
        return int(cpu) / 1e6, int(switches)
    a = read(); time.sleep(seconds); b = read()
    pss = next(l for l in Path(f"/proc/{server}/smaps_rollup").read_text().splitlines()
               if l.startswith("Pss:")).split()[1]
    return (f"{(b[0] - a[0]) / seconds:.2f} ms CPU/s, {(b[1] - a[1]) / seconds:.1f} wakeups/s, "
            f"PSS {int(pss) / 1024:.1f} MiB")


connect()
text = tuple(map(int, os.environ.get("TEXT_AT", f"{w // 2},{h // 2}").split(",")))
desk = (60, h // 2)
move(*desk); time.sleep(.6)
arrow = shot("desktop", *desk)
move(*text); time.sleep(.6)
before = shot("text", *text)
move(w // 2, h - 40); time.sleep(.8)
shot("dock", w // 2, h - 40)
move(*text); time.sleep(3)
print("idle over Notes   ", cost(4))
os.kill(notes, signal.SIGSTOP)
try:
    time.sleep(3)
    assert shot("stopped-untouched", *text) == before, "no input, so no ball"
    print("stopped, untouched", cost(3))
    started = time.monotonic()
    move(text[0] + 1, text[1]); move(*text)
    time.sleep(1.3)
    assert shot("patience", *text) == before, "ball came too early"
    while shot("ball", *text) == before:
        assert time.monotonic() - started < 4, "ball never came"
        time.sleep(.05)
    print(f"ball after {time.monotonic() - started:.2f} s")
    frames = {shot(f"ball-{i}", *text) for i in range(8) if not time.sleep(.11)}
    assert len(frames) > 5, "ball does not spin"
    print("ball visible      ", cost(4))
    move(*desk); time.sleep(.6)
    assert shot("stopped-desktop", *desk) == arrow, "ball must stay over the silent app"
    print("ball out of sight ", cost(4))
    move(*text); time.sleep(.3)
    assert shot("ball-again", *text) != before
    # Copying frames for a viewer costs more than drawing them. Measure without one.
    stream.close(); s.close(); time.sleep(.3)
    control = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
    control.connect(os.environ["XDG_RUNTIME_DIR"] + "/luma-control")
    control.send(f"pointer {text[0]} {text[1]} 0".encode()); time.sleep(.3)
    print("ball, no viewer   ", cost(4))
    control.send(f"pointer {desk[0]} {desk[1]} 0".encode()); time.sleep(.3)
    print("hidden, no viewer ", cost(4))
finally:
    os.kill(notes, signal.SIGCONT)
time.sleep(1)
connect()
move(*text); time.sleep(.6)
assert shot("recovered", *text) == before, "ball must leave as soon as the app answers"


def say(message):
    control.send(message.encode())


def shake(buttons=0):
    for i in range(14):
        say(f"pointer {desk[0] + 20 + 220 * (i % 2)} {desk[1]} {buttons}"); time.sleep(.06)
    say(f"pointer {desk[0] + 120} {desk[1]} {buttons}"); time.sleep(.05)


spot = (desk[0] + 120, desk[1])
move(*spot); time.sleep(.5)
rest = shot("size-100", *spot, r=100)
for percent in (150, 200, 400):
    say(f"cursor {percent} 1"); time.sleep(.8)
    assert shot(f"size-{percent}", *spot, r=100) != rest
say("cursor 100 1"); time.sleep(1.2)
assert shot("size-restored", *spot, r=100) == rest
shake()
assert shot("shaken", *spot, r=100) != rest, "shaking must enlarge"
time.sleep(1.4)
assert shot("shake-over", *spot, r=100) == rest, "must return to the chosen size"
say("cursor 100 0"); shake()
assert shot("shake-off", *spot, r=100) == rest
say("cursor 100 1")
stream.close(); s.close(); time.sleep(.5)
print("after shaking     ", cost(3))
threading.Thread(target=lambda: [shake() for _ in range(3)]).start()
print("while shaking     ", cost(2.5))
time.sleep(2)
print("at rest           ", cost(3))
connect()
print("OK")
