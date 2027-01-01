"""Check that an automatically hidden Dock stays while the pointer is on its raised icons.
A plain window covers the screen and reports when the pointer reaches it instead of the Dock.
Runs a private virtual session. Requires both release binaries built from the same tree.
"""
import importlib
from pathlib import Path
import re
import struct
import tempfile
import time

focus = importlib.import_module("probe-focus")
Session = importlib.import_module("probe-recovery").Session
SIZE, WIDTH, HEIGHT = 54, 1280, 800
layout = (Path(__file__).resolve().parent.parent / "dock_layout.rs").read_text()
number = lambda name: int(re.search(rf"const {name}: i32 = (\d+);", layout)[1])
SHELF = SIZE + number("DEPTH_INSET") + number("GUTTER")


class Backdrop(focus.Client):
    """A window stretched over the whole screen that tracks the pointer."""
    def __init__(self, path):
        self.inside = False
        super().__init__(path)
        kind = lambda name: next(k for k, v in self.kinds.items() if v == name)
        self.send(kind("wl_seat"), 0, struct.pack("I", self.new("pointer")))
        manager, view = self.new("viewporter"), self.new("view")
        self.send(kind("registry"), 0, struct.pack("I", self.globals["wp_viewporter"])
                  + focus.text("wp_viewporter") + struct.pack("II", 1, manager))
        self.send(manager, 1, struct.pack("II", view, self.surface))
        self.send(view, 2, struct.pack("ii", WIDTH, HEIGHT))
        self.show()

    def event(self, target, opcode, body):
        if self.kinds.get(target) == "pointer":
            if opcode in (0, 1):
                self.inside = opcode == 0
        else:
            super().event(target, opcode, body)


def main(log):
    s = Session(log, "--shell-only")
    try:
        config = s.runtime / "config/luma/settings.toml"
        config.parent.mkdir(parents=True, exist_ok=True)

        def preferences(hide):
            config.write_text(f'edge="Bottom"\ncustom_size={SIZE}\npeak=96\nautohide={hide}\n')
            s.send("preferences")
            time.sleep(1)

        time.sleep(1.5)
        preferences("false")
        window = Backdrop(s.runtime / "wayland-luma")

        def dock(y, x=WIDTH // 2 + 28):
            """Whether the Dock, rather than the window, has the pointer."""
            s.send(f"pointer {x} {y} 0")
            time.sleep(.35)
            s.send(f"pointer {x + 1} {y} 0")
            time.sleep(.05)
            window.sync()
            return not window.inside

        def climb():
            """Height above the shelf where the pointer leaves the raised icon."""
            y = HEIGHT - 20
            while dock(y):
                y -= 2
            return HEIGHT - SHELF - y

        fixed = climb()
        assert fixed > 16, f"no raised icon to test: {fixed}"
        preferences("true")
        assert not dock(400), "starts away from the Dock"
        assert not dock(HEIGHT - 20), "a hidden Dock must not take the pointer"
        dock(HEIGHT - 1)  # The gap under the shelf belongs to no surface.
        assert dock(HEIGHT - 20), "the edge reveals it"
        hiding = climb()
        print(f"pointer leaves {fixed} px above the shelf, {hiding} px with automatic hiding")
        assert hiding == fixed
        assert not dock(HEIGHT - 20), "once left it must hide"
        dock(HEIGHT - 1)
        assert dock(HEIGHT - 20) and not dock(300), "a quick exit hides it"
        assert not dock(HEIGHT - 20), "and it stays hidden"
        print("automatic hiding follows the Dock's own input region")
    finally:
        s.stop()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp:
        main(Path(tmp) / "log")
