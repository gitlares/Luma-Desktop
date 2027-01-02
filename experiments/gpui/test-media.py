"""Exercise the compositor-to-panel contract without touching any real devices."""
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time


def run(binary, directory):
    root = Path(directory)
    env = dict(os.environ, XDG_RUNTIME_DIR=directory, LUMA_MODE="1280x800", LUMA_KEYBOARD="mac")
    for variable in ("LUMA_DIRECT", "LUMA_SOCKET", "LUMA_PREVIEW", "LUMA_BACKGROUND_RGBA"):
        env.pop(variable, None)
    with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as panel:
        panel.bind(str(root / "luma-panel"))
        panel.settimeout(1)
        control = str(root / "luma-control")

        def send(message):
            panel.sendto(message.encode(), control)

        def receive():
            deadline = time.monotonic() + 1
            while time.monotonic() < deadline:
                data = panel.recv(256)
                if data.startswith(b"media "):
                    return data
            raise TimeoutError("missing media message")

        with subprocess.Popen([binary], env=env) as child:
            try:
                for _ in range(200):
                    if Path(control).is_socket():
                        break
                    time.sleep(0.01)
                for code, action in [(224, "brightness-down"), (225, "brightness-up"),
                                     (229, "keyboard-down"), (230, "keyboard-up"),
                                     (113, "mute"), (114, "volume-down"), (115, "volume-up")]:
                    send(f"key {code + 8} 1")
                    send(f"key {code + 8} 0")
                    assert receive() == f"media {action}".encode()
                for stop in ("seat-pause", "reset", "key 123 0"):
                    send("key 123 1")
                    assert receive() == receive() == b"media volume-up"
                    send(stop)
                    panel.settimeout(0.2)
                    try:
                        unexpected = receive()
                    except TimeoutError:
                        pass
                    else:
                        raise AssertionError(unexpected)
                    panel.settimeout(1)
                    if stop == "seat-pause":
                        send("seat-resume")
                assert child.poll() is None
            finally:
                child.terminate()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        run(sys.argv[1], directory)
