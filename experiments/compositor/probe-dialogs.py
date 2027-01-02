"""Check that dialogs stay above their parent and that the group behaves as one.
Uses the Wayland client of probe-focus.py in a private virtual session. Requires the release binary only.
"""
import contextlib
import importlib
import os
from pathlib import Path
import socket
import struct
import tempfile
import time

from latency import BINARY, child

focus = importlib.import_module("probe-focus")
OWNER, DIALOG = (50, 80), (142, 170)


class Window(focus.Client):
    """A 200 x 200 window that can open 100 x 100 dialogs on its own connection."""
    def __init__(self, path):
        self.under = self.keyboard = None
        super().__init__(path)
        self.send(self.kind("wl_seat"), 0, struct.pack("I", self.new("pointer")))
        self.show()

    def kind(self, name):
        return next(k for k, v in self.kinds.items() if v == name)

    def event(self, target, opcode, body):
        kind = self.kinds.get(target)
        if kind == "dialog-xdg":
            self.send(target, 4, body)
        elif kind == "pointer" and opcode in (0, 1):
            self.under = struct.unpack_from("II", body)[1] if opcode == 0 else None
        elif kind == "keyboard" and opcode in (1, 2):
            self.keyboard = struct.unpack_from("II", body)[1] if opcode == 1 else None
        else:
            super().event(target, opcode, body)

    def dialog(self, parent=None, modal=False, late=None):
        surface, xdg, top = self.new("surface"), self.new("dialog-xdg"), self.new("toplevel")
        self.send(self.kind("wl_compositor"), 0, struct.pack("I", surface))
        self.send(self.base, 2, struct.pack("II", xdg, surface))
        self.send(xdg, 1, struct.pack("I", top))
        self.send(top, 1, struct.pack("I", parent or self.top))
        if modal:
            manager, hint = self.new("dialogs"), self.new("hint")
            self.send(self.kind("registry"), 0,
                      struct.pack("I", self.globals["xdg_wm_dialog_v1"]) + focus.text("xdg_wm_dialog_v1")
                      + struct.pack("II", 1, manager))
            self.send(manager, 1, struct.pack("II", hint, top))
            self.send(hint, 1)
        self.send(surface, 6)
        self.sync()
        if late:
            late()
        buffer = self.new("buffer")
        self.send(self.kind("pool"), 0, struct.pack("IiiiiI", buffer, 0, 100, 100, 800, 1))
        self.send(surface, 1, struct.pack("Iii", buffer, 0, 0))
        self.send(surface, 2, struct.pack("iiii", 0, 0, 100, 100))
        self.send(surface, 6)
        self.sync()
        return surface, xdg, top

    def close(self, dialog):
        surface, xdg, top = dialog
        self.send(top, 0)
        self.send(xdg, 0)
        self.send(surface, 0)
        self.sync()


def main():
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp, contextlib.ExitStack() as stack:
        env = {k: v for k, v in os.environ.items() if not k.startswith("LUMA_") and k not in
               ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS")}
        env.update(XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma")
        server = stack.enter_context(child([BINARY], env))
        path, display = Path(tmp) / "luma-control", Path(tmp) / "wayland-luma"
        for _ in range(200):
            if path.is_socket():
                break
            assert server.poll() is None, "Luma did not start"
            time.sleep(.01)
        control = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        control.connect(str(path))
        failures, windows = [], []

        def send(*messages):
            for message in messages:
                control.send(message.encode())
            time.sleep(.04)

        def at(point, mask=0):
            send(f"pointer {point[0]} {point[1]} {mask}")

        def click(point):
            at(point)
            at(point, 1)
            at(point)

        def expect(name, got, want):
            print("ok  " if got == want else "FAIL", name)
            if got != want:
                failures.append(f"{name}: {got} instead of {want}")

        def check(name, keyboard, *points):
            """The surface that owns the keyboard, then the one under each point."""
            def state():
                for w in windows:
                    w.sync()
                return (next(((w, w.keyboard) for w in windows if w.keyboard), None),
                        next(((w, w.under) for w in windows if w.under), None))
            expect(f"{name}: keyboard", state()[0], keyboard)
            for point, owner in points:
                at(point)
                expect(f"{name}: surface at {point}", state()[1], owner)

        a = Window(display)
        windows.append(a)
        main_a = (a, a.surface)
        d = a.dialog()
        top_d = (a, d[0])
        check("new dialog", top_d, (DIALOG, top_d), (OWNER, main_a))
        click(OWNER)
        check("clicking the parent", main_a, (DIALOG, top_d))
        a.send(d[2], 13)  # set_minimized
        check("minimizing the dialog hides the group", None, (DIALOG, None), (OWNER, None))
        b = Window(display)
        windows.append(b)
        check("another app", (b, b.surface), (DIALOG, (b, b.surface)))
        b.send(b.top, 13)
        b.sync()
        a.close(d)
        b.sock.close()
        windows.remove(b)
        a.sock.close()
        windows.remove(a)

        a = Window(display)
        windows.append(a)
        main_a = (a, a.surface)
        m = a.dialog(modal=True)
        top_m = (a, m[0])
        click(OWNER)
        check("clicking under a modal dialog", top_m, (DIALOG, top_m), (OWNER, main_a))
        nested = a.dialog(parent=m[2])
        check("dialog of a dialog", (a, nested[0]), (DIALOG, (a, nested[0])))
        a.close(nested)
        check("closing it", top_m, (DIALOG, top_m))
        a.close(m)
        check("closing the modal dialog", main_a, (DIALOG, main_a))

        a.send(a.top, 11, struct.pack("I", 0))
        a.sync()
        d = a.dialog()
        top_d = (a, d[0])
        check("dialog over a full-screen window", top_d, ((50, 50), top_d), ((150, 150), main_a))
        a.close(d)
        check("closing it keeps full screen", main_a, ((50, 50), main_a))
        a.send(a.top, 12)
        a.sync()

        d = a.dialog(late=lambda: send("desktop 2"))
        top_d = (a, d[0])
        check("dialog while on another desktop", None, (DIALOG, None))
        send("desktop 1")
        check("back with its parent", top_d, (DIALOG, top_d), (OWNER, main_a))
        send("move-right")
        check("moving to another desktop", top_d, (DIALOG, top_d), (OWNER, main_a))
        send("desktop 1")
        check("nothing stays behind", None, (DIALOG, None), (OWNER, None))
        assert server.poll() is None
        if failures:
            raise SystemExit("\n".join(failures))
        print("Dialogs stayed with their parent")


if __name__ == "__main__":
    main()
