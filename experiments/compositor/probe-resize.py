"""Exercise xdg resize serial validation and size constraints in a private seat."""
import contextlib
import importlib
import os
from pathlib import Path
import socket
import struct
import tempfile
import time

from latency import BINARY, child

Client = importlib.import_module("probe-focus").Client


class Window(Client):
    def event(self, target, opcode, body):
        super().event(target, opcode, body)
        kind = self.kinds.get(target)
        if kind == "pointer" and opcode == 3:
            self.serial, _, _, self.pressed = struct.unpack("IIII", body)
        if kind == "toplevel" and opcode == 0:
            width, height, length = struct.unpack_from("iiI", body)
            states = struct.unpack_from(f"{length // 4}I", body, 12)
            self.size = (width, height, 3 in states)


with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as stack:
    env = {k: v for k, v in os.environ.items() if not k.startswith("LUMA_")}
    env.update(XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma")
    server = stack.enter_context(child([BINARY], env))
    path = Path(tmp) / "luma-control"
    for _ in range(200):
        if path.is_socket():
            break
        assert server.poll() is None
        time.sleep(.01)
    control = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
    control.connect(str(path))
    win = Window(Path(tmp) / "wayland-luma")
    seat = next(k for k, v in win.kinds.items() if v == "wl_seat")
    win.send(seat, 0, struct.pack("I", win.new("pointer")))
    win.send(win.top, 7, struct.pack("ii", 240, 270))
    win.send(win.top, 8, struct.pack("ii", 160, 180))
    win.show()

    def point(x, y, mask):
        control.send(f"pointer {x} {y} {mask}".encode())
        time.sleep(.05)
        win.sync()

    point(125, 155, 1)
    assert win.pressed
    serial = win.serial
    win.send(win.top, 6, struct.pack("III", seat, serial - 1, 10))
    win.sync()
    point(135, 165, 1)
    assert not win.size[2], win.size
    win.send(win.top, 6, struct.pack("III", seat, serial, 10))
    win.sync()
    point(195, 245, 1)
    assert win.size == (240, 270, True), win.size
    point(65, 95, 1)
    assert win.size == (160, 180, True), win.size
    point(65, 95, 0)
    assert win.size == (160, 180, False) and not win.pressed, win.size
    point(160, 150, 0)
    assert win.size == (160, 180, False)
    win.sock.close()
    print("Stale serial rejected, client resize constrained and button released")
