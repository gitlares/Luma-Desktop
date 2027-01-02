"""Exercise the real compositor and PAM inside a disposable Linux mount namespace.
Never send credentials to a developer's account. Run via probe-lock.sh only.
"""
import importlib
import os
from pathlib import Path
import pwd
import signal
import socket
import subprocess
import sys
import tempfile
import time
from latency import BINARY, child

Client = importlib.import_module("probe-focus").Client


def wait(test):
    for _ in range(500):
        if test():
            return
        time.sleep(.02)
    raise AssertionError("Timed out waiting for lock transition")


def probe(recovery):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        env = {k: v for k, v in os.environ.items() if not k.startswith(("LUMA_", "XKB_"))}
        env.update(XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma",
                   LUMA_LANGUAGE=os.environ.get("LUMA_LANGUAGE", "en"),
                   LUMA_PREVIEW="1", LUMA_VIRTUAL_DISPLAYS="2", XKB_DEFAULT_LAYOUT="us")
        subprocess.run(["rsvg-convert", "-w", "1920", "-h", "1080", "../extensions/wallpaper.svg",
                        "-o", root / "wall.png"], check=True)
        subprocess.run(["magick", root / "wall.png", "-depth", "8", "rgba:" + str(root / "wall.rgba")], check=True)
        env.update(LUMA_BACKGROUND_RGBA=str(root / "wall.rgba"))
        if recovery:
            env["LUMA_RECOVERY"] = "1"
        with child([BINARY], env) as proc, socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as sock:
            wait(lambda: (root / "displays").exists())
            sock.connect(str(root / "luma-control"))

            def send(s):
                sock.send(s.encode())

            def type_keys(*codes):
                for code in codes:
                    send(f"key {code} 1")
                    send(f"key {code} 0")

            def picture(index):
                send(f"view {index}")
                time.sleep(.1)
                return subprocess.check_output([sys.executable, "-B", "probe.py", "--capture"],
                                               env=env, timeout=10)

            def helper():
                children = Path(f"/proc/{proc.pid}/task/{proc.pid}/children").read_text()
                for pid in children.split():
                    try:
                        if b"--lock-auth" in Path(f"/proc/{pid}/cmdline").read_bytes():
                            return int(pid)
                    except FileNotFoundError:
                        continue
                return None

            window = Client(root / "wayland-luma")
            window.show()
            window.sync()
            if not recovery:
                assert window.focused
                unlocked = picture(0)
                for code in (37, 133, 24):
                    send(f"key {code} 1")
                for code in (24, 133, 37):
                    send(f"key {code} 0")
                time.sleep(.4)
                locked = picture(0)
                assert locked != unlocked and len(set(locked)) > 64
                # The client's black rectangle must be completely gone.
                assert b"\0\0\0\xff" * 150 in unlocked
                assert b"\0\0\0\xff" * 150 not in locked
                assert len(set(picture(1))) > 64
                if len(sys.argv) == 2:
                    Path(sys.argv[1]).write_bytes(locked)
            window.sync()
            assert not window.focused
            count = window.keys
            other = Client(root / "wayland-luma")
            other.show()
            send("unlock")
            send("desktop 2")
            send("pointer 80 170 1")
            type_keys(38)
            wait(helper)
            os.kill(helper(), signal.SIGKILL)
            time.sleep(1.3)
            assert not helper()
            type_keys(38, 36)
            wait(helper)
            wait(lambda: not helper())
            time.sleep(1.1)
            window.sync()
            other.sync()
            assert not other.focused and not window.focused
            assert window.keys == count and not other.keys
            type_keys(38, 56, 54, 40, 26, 41, 36)

            def unlocked_again():
                window.sync()
                other.sync()
                return window.focused or other.focused

            wait(unlocked_again)
            assert window.keys == count and not other.keys
            type_keys(40)
            time.sleep(.1)
            window.sync()
            other.sync()
            assert window.keys + other.keys == count + 1
            print("PASS", "recovery" if recovery else "manual", "crash, rejection, focus, authentication, typing")


if __name__ == "__main__":
    if pwd.getpwuid(os.getuid()).pw_name != "tester" or not Path("/etc/pam.d/luma-test-only").exists():
        sys.exit("Use probe-lock.sh with disposable accounts")
    probe(False)
    probe(True)
