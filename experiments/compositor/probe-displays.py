"""Check that displays can be plugged in, arranged, mirrored and given another mode.
Simulates a laptop and a monitor in a private virtual session. Requires the release binary only.
"""
import contextlib
import importlib
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

from latency import BINARY, child

focus = importlib.import_module("probe-focus")
LAPTOP, MONITOR = "eDP-1", "HDMI-A-1"
WIDE, FAST, SMALL = "1920x1080@60000", "1920x1080@74973", "1280x720@60000"
RETINA = "2560x1600@60000"


def read(path):
    """Displays by name, and whether a change waits for confirmation."""
    found, trial = {}, False
    for line in path.read_text().splitlines():
        kind, *words = line.split(" ")
        if kind == "display":
            last = found[words[0]] = {"role": words[2], "at": words[3], "modes": []}
        elif kind == "now":
            last["mode"], last["scale"] = words[0], words[1]
        elif kind == "mode":
            last["modes"].append(words[0])
        elif kind == "trial":
            trial = True
    return found, trial


def main():
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp, contextlib.ExitStack() as stack:
        env = {k: v for k, v in os.environ.items() if not k.startswith("LUMA_") and k not in
               ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS", "XDG_CONFIG_HOME")}
        env.update(XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma",
                   LUMA_VIRTUAL_DISPLAYS="2", LUMA_PREVIEW="1")
        root = Path(tmp)
        server = stack.enter_context(child([BINARY], env))
        for _ in range(300):
            if (root / "luma-control").is_socket() and (root / "displays").exists():
                break
            assert server.poll() is None, "Luma did not start"
            time.sleep(.01)
        else:
            raise AssertionError(f"Luma published no displays in 3 s, only {sorted(p.name for p in root.iterdir())}")
        control = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        control.connect(str(root / "luma-control"))
        settings = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        settings.bind(str(root / "luma-settings"))
        settings.setblocking(False)
        failures = []

        def send(message):
            control.send(message.encode())
            time.sleep(.15)
            assert server.poll() is None, f"Luma stopped after {message}"

        def expect(name, got, want):
            print("ok  " if got == want else "FAIL", name)
            if got != want:
                failures.append(f"{name}: {got} instead of {want}")

        def heard():
            """Messages that Settings received since the last call."""
            found = []
            with contextlib.suppress(BlockingIOError):
                while True:
                    found.append(settings.recv(64).decode())
            return found

        def state(name, want, trial=False):
            found, waiting = read(root / "displays")
            got = {n: (d["role"], d["at"], d["mode"]) for n, d in found.items()}
            expect(name, (got, waiting), (want, trial))

        def saved():
            path = root / ".config/luma/displays"
            return path.read_text() if path.exists() else ""

        def picture(view):
            """Size and pixels that one display shows."""
            send(f"view {view}")
            out = root / "frame"
            with out.open("wb") as f:
                subprocess.run([sys.executable, "probe.py", "--capture"], env=env, stdout=f,
                               check=True, timeout=15)
            return out.read_bytes()

        extended = {LAPTOP: ("extended", "-1280,0", RETINA), MONITOR: ("main", "0,0", WIDE)}
        state("the monitor becomes the main display", extended)
        modes = read(root / "displays")[0][MONITOR]["modes"]
        expect("all refresh rates are offered",
               [m for m in modes if m.startswith("1920x")], [FAST, WIDE, "1920x1080@50000"])
        expect("the wallpaper follows the main display", (root / "output-size").read_text(), "1920x1080")
        expect("the monitor has its own picture", len(picture(0)), 1920 * 1080 * 4)
        expect("the laptop has its own picture", len(picture(1)), 2560 * 1600 * 4)

        window = focus.Client(root / "wayland-luma")
        window.show()
        send("display unplug")
        window.sync()
        state("unplugging leaves the laptop", {LAPTOP: ("main", "0,0", RETINA)})
        expect("the laptop takes over", (root / "output-size").read_text(), "2560x1600")
        send("display plug")
        window.sync()
        state("plugging in again", extended)
        heard()

        send(f"display set {MONITOR} main 0,0 {FAST} auto;{LAPTOP} extended -1280,0 {RETINA} auto")
        state("another refresh rate waits for confirmation",
              {**extended, MONITOR: ("main", "0,0", FAST)}, True)
        expect("Settings hears about it", "displays" in heard(), True)
        expect("nothing saved before confirming", saved(), "")
        send("display revert")
        state("reverting", extended)

        send(f"display set {MONITOR} main 0,0 {SMALL} auto;{LAPTOP} extended 1280,0 {RETINA} auto")
        send("display keep")
        kept = {LAPTOP: ("extended", "1280,0", RETINA), MONITOR: ("main", "0,0", SMALL)}
        state("keeping another resolution on the other side", kept)
        expect("the new size is drawn", len(picture(0)), 1280 * 720 * 4)
        send("display unplug")
        send("display plug")
        state("the layout is remembered", kept)

        send(f"display set {LAPTOP} main 0,0 {RETINA} auto;{MONITOR} extended 1280,0 {SMALL} auto")
        state("another main display needs no confirmation",
              {LAPTOP: ("main", "0,0", RETINA), MONITOR: ("extended", "1280,0", SMALL)})
        send(f"display set {LAPTOP} main 0,0 {RETINA} auto;{MONITOR} mirror 0,0 {SMALL} auto")
        expect("mirroring", read(root / "displays")[0][MONITOR]["role"], "mirror")
        mirror = picture(1)
        expect("the mirror keeps its own size", len(mirror), 1280 * 720 * 4)
        # 16:10 on 16:9 leaves black bars of 64 pixels at the sides.
        row = mirror[360 * 1280 * 4:361 * 1280 * 4]
        dark = [not any(row[x * 4:x * 4 + 3]) for x in (10, 1270)]
        expect("the mirror keeps the shape of the main display", dark, [True, True])

        heard()
        before = read(root / "displays")
        send(f"display set {MONITOR} main 0,0 800x600@60000 auto")
        expect("an unsupported mode is refused", "display-failed" in heard(), True)
        expect("and changes nothing", read(root / "displays"), before)
        for bad in ("display set", "display set ;", "display nonsense", "display set a b c d e"):
            send(bad)
        expect("malformed requests change nothing", read(root / "displays"), before)

        send(f"display set {LAPTOP} main 0,0 {RETINA} auto;{MONITOR} extended 1280,0 {WIDE} auto")
        expect("the trial starts", read(root / "displays")[1], True)
        time.sleep(15.6)
        expect("nobody confirmed, so the change is undone",
               read(root / "displays")[0][MONITOR]["mode"], SMALL)
        window.sync()
        expect("apps survive every change", server.poll(), None)
        assert not failures, "\n".join(failures)
        print("Displays OK")


if __name__ == "__main__":
    main()
