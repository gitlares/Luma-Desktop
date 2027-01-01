"""Check that the keyboard always belongs to the window in front.
Speaks the Wayland wire protocol directly to control when each window gets a buffer.
Runs a private virtual session. Requires the release binary only.
"""
import array
import contextlib
import os
from pathlib import Path
import socket
import struct
import tempfile
import time

from latency import BINARY, child

KEY = 54  # C


def text(value):
    data = value.encode() + b"\0"
    return struct.pack("I", len(data)) + data + b"\0" * (-len(data) % 4)


class Client:
    """One connection with one toplevel. Records keyboard focus and keys."""
    def __init__(self, path):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.connect(str(path))
        self.next, self.data, self.globals, self.kinds = 2, b"", {}, {}
        self.focused, self.keys, self.serial, self.synced = False, 0, None, set()
        registry = self.new("registry")
        self.send(1, 1, struct.pack("I", registry))
        self.sync()
        bound = {}
        for name, version in (("wl_compositor", 4), ("wl_shm", 1), ("xdg_wm_base", 1), ("wl_seat", 5)):
            bound[name] = self.new(name)
            self.send(registry, 0, struct.pack("I", self.globals[name]) + text(name)
                      + struct.pack("II", version, bound[name]))
        self.base = bound["xdg_wm_base"]
        self.send(bound["wl_seat"], 1, struct.pack("I", self.new("keyboard")))
        self.surface, self.xdg, self.top = self.new("surface"), self.new("xdg"), self.new("toplevel")
        self.send(bound["wl_compositor"], 0, struct.pack("I", self.surface))
        self.send(self.base, 2, struct.pack("II", self.xdg, self.surface))
        self.send(self.xdg, 1, struct.pack("I", self.top))
        fd = os.memfd_create("luma-probe")
        os.ftruncate(fd, 200 * 200 * 4)
        pool, self.buffer = self.new("pool"), self.new("buffer")
        self.sock.sendmsg([struct.pack("IHHIi", bound["wl_shm"], 0, 16, pool, 200 * 200 * 4)],
                          [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", [fd]))])
        os.close(fd)
        self.send(pool, 0, struct.pack("IiiiiI", self.buffer, 0, 200, 200, 800, 1))
        self.commit()
        self.sync()

    def new(self, kind):
        value, self.next = self.next, self.next + 1
        self.kinds[value] = kind
        return value

    def send(self, target, opcode, body=b""):
        self.sock.sendall(struct.pack("IHH", target, opcode, 8 + len(body)) + body)

    def commit(self):
        self.send(self.surface, 6)

    def sync(self):
        """Process events until the compositor has handled everything sent so far."""
        callback = self.new("callback")
        self.send(1, 0, struct.pack("I", callback))
        end = time.monotonic() + 5
        while callback not in self.synced:
            self.sock.settimeout(max(.01, end - time.monotonic()))
            chunk, _, _, _ = self.sock.recvmsg(65536, socket.CMSG_SPACE(64))
            if not chunk:
                raise AssertionError("The compositor closed the connection")
            self.data += chunk
            while len(self.data) >= 8:
                target, opcode, size = struct.unpack_from("IHH", self.data)
                if len(self.data) < size:
                    break
                self.event(target, opcode, self.data[8:size])
                self.data = self.data[size:]

    def event(self, target, opcode, body):
        kind = self.kinds.get(target)
        if target == 1 and opcode == 0:
            raise AssertionError(f"Protocol error {body!r}")
        if kind == "callback":
            self.synced.add(target)
        elif kind == "registry" and opcode == 0:
            name, size = struct.unpack_from("II", body)
            self.globals[body[8:7 + size].decode()] = name
        elif kind == "xdg_wm_base":
            self.send(self.base, 3, body)
        elif kind == "xdg":
            self.send(self.xdg, 4, body)
        elif kind == "keyboard" and opcode in (1, 2):
            self.focused = opcode == 1
        elif kind == "keyboard" and opcode == 3:
            self.keys += struct.unpack("IIII", body)[3]

    def show(self):
        self.send(self.surface, 1, struct.pack("Iii", self.buffer, 0, 0))
        self.send(self.surface, 2, struct.pack("iiii", 0, 0, 200, 200))
        self.commit()
        self.sync()

    def withdraw(self):
        """Unmap without destroying the window, as toolkits may do."""
        self.send(self.surface, 1, struct.pack("Iii", 0, 0, 0))
        self.commit()
        self.sync()


def main():
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp, contextlib.ExitStack() as stack:
        env = {k: v for k, v in os.environ.items() if not k.startswith("LUMA_") and k not in
               ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS")}
        env.update(XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma")
        server = stack.enter_context(child([BINARY], env))
        path = Path(tmp) / "luma-control"
        for _ in range(200):
            if path.is_socket():
                break
            assert server.poll() is None, "Luma did not start"
            time.sleep(.01)
        control = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        control.connect(str(path))
        display = Path(tmp) / "wayland-luma"
        failures = []

        def owner(name, expected, *others):
            """Type one key and check that only the expected window receives it."""
            clients = [c for c in (expected, *others) if c]
            before = [c.keys for c in clients]
            for state in (1, 0):
                control.send(f"key {KEY} {state}".encode())
            time.sleep(.05)
            for c in clients:
                c.sync()
            got = [c.keys - b for c, b in zip(clients, before)]
            want = [int(c is expected) for c in clients]
            print("ok  " if got == want else "FAIL", name, got)
            if got != want:
                failures.append(name)

        a = Client(display)
        a.show()
        owner("first window", a)
        b = Client(display)
        owner("starting app without a window does not take the keyboard", a, b)
        b.show()
        owner("new window takes it once visible", b, a)
        b.withdraw()
        owner("withdrawn window gives it back", a, b)
        b.commit()
        b.sync()
        b.show()
        owner("window shown again", b, a)
        a.send(a.top, 11, struct.pack("I", 0))  # set_fullscreen
        a.sync()
        owner("background window entering full screen", a, b)
        a.send(a.top, 12)
        a.sync()
        owner("leaving full screen", a, b)
        a.send(a.top, 13)  # set_minimized
        a.sync()
        owner("minimized window", b, a)
        c = Client(display)
        control.send(b"desktop 2")
        time.sleep(.05)
        owner("empty desktop", None, a, b, c)
        c.show()
        owner("app that appears on another desktop", None, a, b, c)
        control.send(b"desktop 1")
        time.sleep(.05)
        owner("back to the first desktop", c, a, b)
        c.show()
        c.sock.close()
        time.sleep(.05)
        owner("crashed front app", b, a)
        assert server.poll() is None
        if failures:
            raise SystemExit(f"{len(failures)} focus failures")
        print("The keyboard always followed the front window")


if __name__ == "__main__":
    main()
