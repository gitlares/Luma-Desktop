"""Check that Luma's terminal uses the Terminal icon and that the icon activates an open window.
Requires the release binary only.
"""
import contextlib
import importlib
import os
from pathlib import Path
import socket
import tempfile
import time

from latency import BINARY, child

focus = importlib.import_module("probe-focus")
dialogs = importlib.import_module("probe-dialogs")


def main():
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp, contextlib.ExitStack() as stack:
        env = {k: v for k, v in os.environ.items() if not k.startswith("LUMA_") and k not in
               ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS")}
        env.update(XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma")
        panel = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        panel.bind(str(Path(tmp) / "luma-panel"))
        panel.settimeout(.2)
        server = stack.enter_context(child([BINARY], env))
        path = Path(tmp) / "luma-control"
        for _ in range(200):
            if path.is_socket():
                break
            assert server.poll() is None, "Luma did not start"
            time.sleep(.01)
        control = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
        control.connect(str(path))

        def ask(verb):
            """Send a command and return what the panel hears, ending with the current state."""
            control.send(verb.encode())
            control.send(b"status")
            heard = []
            with contextlib.suppress(TimeoutError):
                while True:
                    heard.append(panel.recv(4096).decode())
            states = [m for m in heard if m.startswith("state ")]
            return heard, states[-1].split()

        def window(app_id):
            client = dialogs.Window(Path(tmp) / "wayland-luma")
            client.send(client.top, 3, focus.text(app_id))
            client.sync()
            return client

        def check(name, good, detail):
            print("PASS" if good else "FAIL", name, "" if good else detail)
            return good

        results = []
        heard, state = ask("terminal")
        results.append(check("closed: the icon launches", "launch-terminal" in heard, heard))
        app_id = "org.luma.Terminal"
        terminal = window(app_id)
        heard, state = ask("status")
        # state, desktop, desktops, focus, -opened, front, others
        results.append(check(f"{app_id}: one open Terminal icon, focused",
                             state[3:] == ["terminal", "-T", "-"], state))
        other = window("org.example.Editor")
        heard, state = ask("status")
        results.append(check(f"{app_id}: another app takes the front",
                             state[3:] == ["other", "-T", "org.example.Editor", "org.example.Editor"], state))
        heard, state = ask("terminal")
        results.append(check(f"{app_id}: the icon activates it without a launch",
                             state[3] == "terminal" and "launch-terminal" not in heard, heard))
        for client in (terminal, other):
            client.sock.close()
        time.sleep(.2)
        external = window("org.gnome.Ptyxis")
        heard, state = ask("terminal")
        results.append(check("an external terminal does not take the native pin",
                             "launch-terminal" in heard and "T" not in state[4]
                             and "org.gnome.Ptyxis" in state[5:], (heard, state)))
        external.sock.close()
        time.sleep(.2)
        heard, state = ask("terminal")
        results.append(check("closed again: the icon launches", "launch-terminal" in heard, heard))
        raise SystemExit(not all(results))


if __name__ == "__main__":
    main()
