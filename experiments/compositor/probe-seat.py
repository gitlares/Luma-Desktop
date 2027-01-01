"""Lose and regain a virtual seat while input is held. Checks what a real client sees.
Requires the release binary and weston-eventdemo. Never attaches to a user's seat.
This covers input state only. DRM master, modesetting and libinput need a physical run.
"""
import contextlib
import os
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import threading
import time

from latency import BINARY, child

CONTROL, OPTION, COMMAND, C, M, F3 = 37, 64, 133, 54, 58, 69
INSIDE = "300 300"  # New windows open at (42, 70).


class Client:
    """Collects the events that weston-eventdemo receives, in order."""
    def __init__(self, stream):
        self.lines, self.more = [], threading.Condition()
        threading.Thread(target=self.read, args=(stream,), daemon=True).start()

    def read(self, stream):
        for raw in stream:
            line = raw.decode(errors="replace")
            if " -> " not in line and re.search(r"wl_(keyboard|pointer)[#@]", line):
                with self.more:
                    self.lines.append(re.sub(r"^.*wl_(\w+)[#@]\d+\.", r"\1.", line).strip())
                    self.more.notify_all()

    def until(self, pattern, start=0):
        """Returns events from start through the first match."""
        end = time.monotonic() + 5
        with self.more:
            while True:
                for i, line in enumerate(self.lines[start:], start):
                    if re.search(pattern, line):
                        return self.lines[start:i + 1]
                if not self.more.wait(end - time.monotonic()) and time.monotonic() >= end:
                    raise AssertionError(f"{pattern} missing after {self.lines[start:]}")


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
        demo = stack.enter_context(child(["weston-eventdemo", "--no-border"],
                                         dict(env, WAYLAND_DEBUG="client"), stderr=subprocess.PIPE))
        client = Client(demo.stderr)
        client.until(r"keyboard\.enter")
        time.sleep(.3)

        def send(*messages):
            start = len(client.lines)
            for message in messages:
                control.send(message.encode())
            return start

        def cycle():
            """Pause and resume. The client must see a leave, never a release."""
            start = send("seat-pause", "seat-resume")
            enter = len(client.until(r"keyboard\.enter", start)) - 1
            seen = client.until(r"keyboard\.modifiers", start + enter)
            seen = client.lines[start:start + enter] + seen
            assert any(line.startswith("keyboard.leave") for line in seen[:enter]), seen
            stray = [line for line in seen if re.match(r"(keyboard\.key|pointer\.button)\(.*, 0\)", line)]
            assert not stray, stray
            assert "array[0]" in seen[enter], seen[enter]
            assert re.search(r"\(\d+, 0, 0, 0, \d+\)", seen[-1]), seen[-1]

        def press(code):
            """A plain key must arrive exactly once per edge."""
            start = send(f"key {code} 1", f"key {code} 0")
            seen = client.until(rf"keyboard\.key\(\d+, \d+, {code - 8}, 0\)", start)
            assert sum(line.startswith("keyboard.key(") for line in seen) == 2, seen

        press(C)
        start = send(f"key {CONTROL} 1", f"key {C} 1")
        client.until(rf"keyboard\.key\(\d+, \d+, {C - 8}, 1\)", start)
        cycle()
        press(C)
        print("Held Control + C: released on leave, empty on return")

        send(f"key {COMMAND} 1")
        cycle()
        press(M)  # A stuck Command would minimize the window instead.
        print("Held Command: M types again after return")

        start = send(f"key {CONTROL} 1", f"key {OPTION} 1", f"key {F3} 1")
        time.sleep(.2)
        assert not any(f", {F3 - 8}, " in line for line in client.lines[start:]
                       if line.startswith("keyboard.key(")), client.lines[start:]
        cycle()
        press(C)
        press(F3)
        print("Control + Option + F3: kept from the client, F3 works alone afterwards")

        start = send(f"pointer {INSIDE} 0", f"pointer {INSIDE} 1")
        client.until(r"pointer\.button\(\d+, \d+, 272, 1\)", start)
        start = len(client.lines)
        cycle()
        client.until(r"pointer\.enter", start)
        start = send(f"pointer {INSIDE} 1", f"pointer {INSIDE} 0")
        client.until(r"pointer\.button\(\d+, \d+, 272, 0\)", start)
        print("Held button: no phantom click, next click is complete")

        for _ in range(100):
            send(f"key {CONTROL} 1", f"key {COMMAND} 1", f"key {C} 1")
            cycle()
        press(C)
        assert server.poll() is None and demo.poll() is None
        print("100 cycles with keys held: session and client alive, nothing stuck")


if __name__ == "__main__":
    main()
