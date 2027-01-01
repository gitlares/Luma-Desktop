"""Minimal KDE AppMenu v2 client for an isolated Luma menu-lab preview."""
import os
from pathlib import Path
import socket
import struct

runtime = Path(os.environ["XDG_RUNTIME_DIR"])
assert (runtime / "preview.sock").is_socket()
s = socket.socket(socket.AF_UNIX)
s.settimeout(3)
s.connect(str(runtime / "wayland-luma"))
stream = s.makefile("rb")


def number(n):
    return struct.pack("=I", n)


def string(value):
    raw = value.encode() + bytes(1)
    return number(len(raw)) + raw + bytes(-len(raw) % 4)


def send(target, opcode, *args):
    body = b"".join(args)
    s.sendall(number(target) + number(((8 + len(body)) << 16) | opcode) + body)


def roundtrip(callback):
    send(1, 0, number(callback))
    while True:
        target, header = struct.unpack("=II", stream.read(8))
        opcode = header & 0xffff
        data = stream.read((header >> 16) - 8)
        if target == 1 and opcode == 0:
            raise RuntimeError(data)
        if target == callback:
            return
        if target == 2 and opcode == 0:
            name, length = struct.unpack_from("=II", data)
            globals_by_name[data[8:7 + length].decode()] = name


globals_by_name = {}
send(1, 1, number(2))
roundtrip(3)
for interface, version, obj in [("wl_compositor", 1, 4), ("org_kde_kwin_appmenu_manager", 2, 5)]:
    send(2, 0, number(globals_by_name[interface]), string(interface), number(version), number(obj))
send(4, 0, number(6))  # wl_surface
send(5, 0, number(7), number(6))
send(7, 0, string("org.luma.Test"), string("/Test/Menu"))
roundtrip(8)
send(7, 1)  # release menu
send(5, 1)  # release manager
send(6, 0)  # destroy surface
roundtrip(9)
print("AppMenu create, set_address and release round trips completed")
