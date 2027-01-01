"""Check that the system keyboard layout reaches clients and that a wrong one does not stop the session.
Requires the release binary only.
"""
import array
import contextlib
import importlib
import mmap
import os
from pathlib import Path
import re
import socket
import struct
import subprocess
import tempfile
import time

from latency import BINARY, child

focus = importlib.import_module("probe-focus")


def system(tmp, *files, **env):
    """Return the names that keyboard.sh takes from the given files."""
    paths = []
    for i, body in enumerate(files):
        paths.append(str(Path(tmp) / f"keyboard-{i}"))
        Path(paths[-1]).write_text(body)
    script = '. ./keyboard.sh; luma_keyboard "$@"; env'
    clean = {k: v for k, v in os.environ.items() if not k.startswith("XKB")} | env
    out = subprocess.run(["bash", "-euc", script, "-", *paths, "/nonexistent"], env=clean,
                         cwd=Path(__file__).parent, capture_output=True, text=True, check=True).stdout
    return dict(line.split("=", 1) for line in out.splitlines() if line.startswith("XKB_DEFAULT_"))


def groups(names):
    """Start a session with these names and return the layouts in the keymap that clients receive."""
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp, contextlib.ExitStack() as stack:
        env = {k: v for k, v in os.environ.items() if not k.startswith(("LUMA_", "XKB")) and k not in
               ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS")}
        env.update(names, XDG_RUNTIME_DIR=tmp, HOME=tmp, WAYLAND_DISPLAY="wayland-luma")
        server = stack.enter_context(child([BINARY], env))
        path = Path(tmp) / "wayland-luma"
        for _ in range(200):
            if path.is_socket():
                break
            assert server.poll() is None, "Luma did not start"
            time.sleep(.01)
        sock = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_STREAM))
        sock.settimeout(5)
        sock.connect(str(path))

        def send(target, opcode, body):
            sock.sendall(struct.pack("IHH", target, opcode, 8 + len(body)) + body)

        send(1, 1, struct.pack("I", 2))
        data, bound, fds = b"", False, []
        while True:
            chunk, extra, _, _ = sock.recvmsg(65536, socket.CMSG_SPACE(64))
            assert chunk, "The compositor closed the connection"
            data += chunk
            for _, _, raw in extra:
                fds.extend(array.array("i", raw[:len(raw) // 4 * 4]))
            while len(data) >= 8:
                target, opcode, size = struct.unpack_from("IHH", data)
                if len(data) < size:
                    break
                body, data = data[8:size], data[size:]
                if target == 2 and not bound:
                    name, length = struct.unpack_from("II", body)
                    if body[8:7 + length] == b"wl_seat":
                        bound = True
                        send(2, 0, struct.pack("I", name) + focus.text("wl_seat") + struct.pack("II", 5, 3))
                        send(3, 1, struct.pack("I", 4))
                elif target == 4 and opcode == 0:
                    length = struct.unpack("II", body)[1]
                    with mmap.mmap(fds[0], length, mmap.MAP_PRIVATE, mmap.PROT_READ) as keymap:
                        found = re.findall(rb'name\[(?:Group)?\d+\]\s*=\s*"([^"]+)"', keymap[keymap.find(b"xkb_symbols"):])
                    return [g.decode() for g in found]


def main():
    good = True

    def check(name, value, expected):
        nonlocal good
        good &= value == expected
        print("PASS" if value == expected else "FAIL", name, value)

    latam = 'XKBMODEL="pc105"\nXKBLAYOUT="latam"\nXKBVARIANT=""\nXKBOPTIONS=""\n'
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp:
        names = system(tmp, latam)
        check("file", names.get("XKB_DEFAULT_LAYOUT"), "latam")
        check("second file", system(tmp, "KEYMAP=us\n", "XKBLAYOUT=es\nXKBVARIANT=mac\n").get("XKB_DEFAULT_VARIANT"), "mac")
        check("no file", system(tmp), {})
        check("environment wins", system(tmp, latam, XKB_DEFAULT_LAYOUT="de"), {"XKB_DEFAULT_LAYOUT": "de"})
    check("session with that file", groups(names), ["Spanish (Latin American)"])
    check("several layouts", groups({"XKB_DEFAULT_LAYOUT": "us,latam"}), ["English (US)", "Spanish (Latin American)"])
    check("session without a layout", groups({}), ["English (US)"])
    check("unknown layout", groups({"XKB_DEFAULT_LAYOUT": "missing"}), ["English (US)"])
    raise SystemExit(not good)


if __name__ == "__main__":
    main()
