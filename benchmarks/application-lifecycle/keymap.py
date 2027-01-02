"""Deliver one synthetic modifiers event ahead of a disposable client's initial keymap."""
import array
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time
import threading

if os.getenv("LUMA_DISPOSABLE") != "1" or not os.getenv("LUMA_PREVIEW"):
    sys.exit("Run only inside a private Luma preview")

injected = threading.Event()
ready = threading.Event()


def relay(src, dst, server, seats, keyboards):
    pending = b""
    try:
        while True:
            data, ancillary, flags, _ = src.recvmsg(65536, socket.CMSG_SPACE(1024))
            if not data:
                break
            pending += data
            output = bytearray()
            while len(pending) >= 8:
                obj, opcode, size = struct.unpack_from("=IHH", pending)
                if size < 8:
                    raise ValueError("Invalid Wayland frame")
                if len(pending) < size:
                    break
                msg, pending = pending[:size], pending[size:]
                if not server:
                    if b"wl_seat\0" in msg and opcode == 0:
                        seats.add(int.from_bytes(msg[-4:], sys.byteorder))
                    if obj in seats and opcode == 1 and size == 12:
                        keyboards.add(int.from_bytes(msg[-4:], sys.byteorder))
                    if b"org.luma." in msg and injected.is_set():
                        ready.set()
                elif obj in keyboards and opcode == 0 and not injected.is_set():
                    output += struct.pack("=IHHIIIII", obj, 4, 28, 1, 0, 0, 0, 0)
                    injected.set()
                output += msg
            if output:
                n = dst.sendmsg([output], ancillary)
                dst.sendall(output[n:])
            elif ancillary:
                raise RuntimeError("Fragmented descriptor message")
            for level, kind, payload in ancillary:
                if level == socket.SOL_SOCKET and kind == socket.SCM_RIGHTS:
                    for fd in array.array("i", payload):
                        os.close(fd)
    except ConnectionError:
        pass
    finally:
        dst.shutdown(socket.SHUT_WR)


with tempfile.TemporaryDirectory() as tmp, socket.socket(socket.AF_UNIX) as listener:
    addr = tmp + "/display"
    listener.bind(addr)
    listener.listen(10)
    listener.settimeout(.1)
    env = dict(os.environ, XDG_RUNTIME_DIR=tmp, WAYLAND_DISPLAY=addr, XDG_STATE_HOME=tmp)
    child = subprocess.Popen([sys.argv[1], "--new"], env=env, stderr=subprocess.PIPE)
    try:
        until = time.monotonic() + 10
        while child.poll() is None and time.monotonic() < until:
            try:
                client, _ = listener.accept()
            except socket.timeout:
                if ready.is_set():
                    break
                continue
            backend = socket.socket(socket.AF_UNIX)
            backend.connect(str(Path(os.environ["XDG_RUNTIME_DIR"]) / "wayland-luma"))
            seats, keyboards = set(), set()
            for args in [(client, backend, False), (backend, client, True)]:
                threading.Thread(target=relay, args=(*args, seats, keyboards), daemon=True).start()
        if ready.is_set():
            try:
                child.wait(timeout=1)
            except subprocess.TimeoutExpired:
                pass
        print("early modifiers", injected.is_set(), "application identity", ready.is_set(),
              "alive", child.poll() is None)
        assert injected.is_set() and ready.is_set() and child.poll() is None
    finally:
        if child.poll() is None:
            child.terminate()
        _, errors = child.communicate(timeout=5)
        if b"client.rs:2122" in errors:
            raise AssertionError("GPUI panic at client.rs:2122")
