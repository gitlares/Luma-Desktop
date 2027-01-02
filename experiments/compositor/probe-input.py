"""Check scrolling, gestures, swiping between desktops and the input preferences.
Stands in for a trackpad and a wheel through the control socket of a private virtual session,
so it does not exercise libinput. probe-devices.py does. Requires the release binary only.
"""
import contextlib
import importlib
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time

from latency import BINARY, child

focus = importlib.import_module("probe-focus")
WIDTH, HEIGHT = 1280, 800


def fixed(value):
    return value / 256


class Client(focus.Client):
    """A window that also records what reaches its pointer and gestures."""
    def __init__(self, path):
        super().__init__(path)
        self.events = []
        registry = 2
        seat, gestures = self.new("seat9"), self.new("gestures")
        for name, kind, version, new in (("wl_seat", "seat9", 9, seat),
                                         ("zwp_pointer_gestures_v1", "gestures", 3, gestures)):
            self.send(registry, 0, struct.pack("I", self.globals[name]) + focus.text(name)
                      + struct.pack("II", version, new))
        pointer = self.new("pointer")
        self.send(seat, 0, struct.pack("I", pointer))
        for opcode, kind in ((0, "swipe"), (1, "pinch"), (3, "hold")):
            self.send(gestures, opcode, struct.pack("II", self.new(kind), pointer))
        self.sync()

    def event(self, target, opcode, body):
        kind = self.kinds.get(target)
        words = struct.unpack(f"{len(body) // 4}i", body[:len(body) // 4 * 4])
        if kind == "pointer":
            if opcode == 4:
                self.events.append(("axis", words[1], fixed(words[2])))
            elif opcode in (6, 7, 9, 10):
                name = {6: "source", 7: "stop", 9: "v120", 10: "direction"}[opcode]
                self.events.append((name, *words[1 if opcode == 7 else 0:]))
        elif kind in ("swipe", "pinch", "hold"):
            if opcode == 0:
                self.events.append((kind, "begin", words[3]))
            elif opcode == 1 and kind == "swipe":
                self.events.append((kind, "update", fixed(words[1]), fixed(words[2])))
            elif opcode == 1 and kind == "pinch":
                self.events.append((kind, "update", fixed(words[3]), fixed(words[4])))
            else:
                self.events.append((kind, "end", words[2]))
        else:
            super().event(target, opcode, body)


def main():
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp, contextlib.ExitStack() as stack:
        env = {k: v for k, v in os.environ.items() if not k.startswith("LUMA_") and k not in
               ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS", "XDG_CONFIG_HOME")}
        env.update(XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma",
                   LUMA_VIRTUAL_INPUT="trackpad mouse", LUMA_PREVIEW="1",
                   LUMA_MODE=f"{WIDTH}x{HEIGHT}")
        root = Path(tmp)
        settings = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        settings.bind(str(root / "luma-settings"))
        panel = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        panel.bind(str(root / "luma-panel"))
        settings.setblocking(False)
        panel.setblocking(False)
        server = stack.enter_context(child([BINARY], env))
        for _ in range(300):
            if (root / "luma-control").is_socket() and (root / "input").exists():
                break
            assert server.poll() is None, "Luma did not start"
            time.sleep(.01)
        control = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        control.connect(str(root / "luma-control"))
        failures, desktop = [], ["1"]

        def send(message, wait=.03):
            control.send(message.encode())
            time.sleep(wait)
            assert server.poll() is None, f"Luma stopped after {message}"

        def expect(name, got, want):
            print("ok  " if got == want else "FAIL", name)
            if got != want:
                failures.append(f"{name}: {got} instead of {want}")

        def heard(sock):
            found = []
            with contextlib.suppress(BlockingIOError):
                while True:
                    found.append(sock.recv(256).decode())
            return found

        def now():
            """The desktop in front, as the panel hears it."""
            for message in heard(panel):
                if message.startswith("state "):
                    desktop[0] = message.split()[1]
            return desktop[0]

        def got(client):
            client.sync()
            events, client.events = client.events, []
            return events

        def box():
            """Left and right edge of the black window in the picture, or None."""
            out = root / "frame"
            with out.open("wb") as f:
                subprocess.run([sys.executable, "probe.py", "--capture"], env=env, stdout=f,
                               check=True, timeout=15)
            data = out.read_bytes()
            row = data[170 * WIDTH * 4:171 * WIDTH * 4]
            dark = [x for x in range(WIDTH) if not any(row[x * 4:x * 4 + 3])]
            return (dark[0], dark[-1] + 1) if dark else None

        window = Client(root / "wayland-luma")
        window.show()
        send("desktop 2")
        other = Client(root / "wayland-luma")
        other.show()
        send("desktop 1", .2)
        home = box()
        expect("the window is drawn", home is not None and home[1] - home[0], 200)
        send(f"pointer {home[0] + 50} 170 0")
        got(window)

        send("scroll finger 0 12")
        expect("two fingers scroll vertically", got(window),
               [("source", 1), ("direction", 0, 1), ("axis", 0, 12.0)])
        send("scroll finger -7.5 0")
        expect("and horizontally", got(window),
               [("source", 1), ("direction", 1, 1), ("axis", 1, -7.5)])
        send("scroll stop")
        expect("lifting the fingers ends both axes",
               sorted(e for e in got(window) if e[0] == "stop"), [("stop", 0), ("stop", 1)])
        send("scroll wheel 0 1")
        expect("a wheel notch", [e for e in got(window) if e[0] != "direction"],
               [("source", 0), ("v120", 0, 120), ("axis", 0, 15.0)])
        send("scroll wheel 0 0.125")
        expect("a high resolution wheel step", [e for e in got(window) if e[0] == "v120"],
               [("v120", 0, 15)])
        send(f"pointer {home[0] + 50} 170 16")
        send(f"pointer {home[0] + 50} 170 0")
        expect("a viewer's notch is sent as it is",
               sorted(e for e in got(window) if e[0] in ("axis", "v120", "direction")),
               [("axis", 0, 15.0), ("direction", 0, 0), ("v120", 0, 120)])

        heard(settings)
        send("input mouse-scroll 6")
        send("scroll wheel 0 1")
        expect("scrolling speed applies to the wheel",
               [e for e in got(window) if e[0] in ("axis", "v120")],
               [("v120", 0, 360), ("axis", 0, 45.0)])
        send("input trackpad-scroll 0")
        send("scroll finger 0 20")
        expect("and separately to the trackpad",
               [e for e in got(window) if e[0] == "axis"], [("axis", 0, 5.0)])
        expect("Settings hears about it", "input" in heard(settings), True)
        written = (root / "input").read_text()
        expect("the devices are listed", written.splitlines()[0], "devices trackpad mouse")
        expect("the choice is published", "mouse-scroll 6\n" in written, True)
        saved = root / ".config/luma/input"
        expect("and saved", "mouse-scroll 6\n" in saved.read_text(), True)
        for bad in ("input", "input mouse-scroll 9", "input swipe-desktops 2", "input a b",
                    "scroll finger x y", "gesture swipe update 1", "gesture nonsense"):
            send(bad)
        expect("malformed requests change nothing", (root / "input").read_text(), written)
        got(window)

        send("gesture pinch begin 2")
        send("gesture pinch update 1.5 10")
        send("gesture pinch end")
        expect("pinching reaches the app", got(window),
               [("pinch", "begin", 2), ("pinch", "update", 1.5, 10.0), ("pinch", "end", 0)])
        send("input zoom 0")
        send("input rotate 0")
        send("gesture pinch begin 2")
        send("gesture pinch update 1.5 10")
        send("gesture pinch end cancel")
        expect("zoom and rotation can be turned off", got(window),
               [("pinch", "begin", 2), ("pinch", "update", 1.0, 0.0), ("pinch", "end", 1)])
        send("gesture hold begin 1")
        send("gesture hold end")
        expect("holding reaches the app", got(window),
               [("hold", "begin", 1), ("hold", "end", 0)])
        send("gesture swipe begin 4")
        send("gesture swipe update 5 -20")
        send("gesture swipe end")
        expect("a swipe that is not for desktops reaches the app", got(window),
               [("swipe", "begin", 4), ("swipe", "update", 5.0, -20.0), ("swipe", "end", 0)])

        send("gesture swipe begin 3")
        send("gesture swipe update -200 0", .2)
        expect("the desktops follow the fingers", box(), (home[0] + 640, home[1] + 640))
        send("gesture swipe end cancel", .5)
        expect("a cancelled swipe returns", (box(), now()), (home, "1"))

        def swipe(*steps, fingers=3, pause=.01):
            send(f"gesture swipe begin {fingers}", pause)
            for dx, dy in steps:
                send(f"gesture swipe update {dx} {dy}", pause)
            send("gesture swipe end", .5)

        swipe(*[(-25, 0)] * 4, pause=.1)
        expect("a short slow swipe returns", now(), "1")
        swipe((-300, 0), pause=.1)
        expect("past half way moves to the next desktop", now(), "2")
        swipe(*[(-100, 0)] * 3)
        expect("there is nothing beyond the last one", now(), "2")
        expect("and it settles in place", box(), home)
        swipe((50, 0), (60, 0))
        expect("a flick goes back", now(), "1")
        swipe((0, -40), (-300, -40))
        expect("a swipe that starts upwards is ignored", now(), "1")
        expect("apps never see the desktop swipes",
               [e for e in got(window) if e[0] == "swipe"], [])
        send("input swipe-desktops 4")
        swipe((-300, 0), fingers=4, pause=.1)
        expect("four fingers when chosen", now(), "2")
        send("input swipe-desktops off")
        got(other)
        send(f"pointer {home[0] + 50} 170 0")
        got(other)
        swipe((300, 0))
        expect("turned off, the app gets the swipe",
               (now(), [e[1] for e in got(other) if e[0] == "swipe"]),
               ("2", ["begin", "update", "end"]))

        (root / ".config/luma/settings.toml").write_text("reduce_motion = true\n")
        send("input swipe-desktops 3")
        send("gesture swipe begin 3")
        send("gesture swipe update 300 0", .1)
        send("gesture swipe end", .05)
        expect("reduced motion switches without sliding", (now(), box()), ("1", home))

        def ticks():
            stat = Path(f"/proc/{server.pid}/stat").read_text().rsplit(")", 1)[1].split()
            return int(stat[11]) + int(stat[12])

        time.sleep(.3)
        before = ticks()
        time.sleep(2)
        expect("nothing keeps running afterwards", ticks() - before <= 2, True)
        assert not failures, "\n".join(failures)
        print("Input OK")


if __name__ == "__main__":
    main()
