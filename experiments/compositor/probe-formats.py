"""Exercise MIME transfers on a disposable Wayland seat with two GTK 4 processes."""
import base64
import contextlib
import os
from pathlib import Path
import socket
import sys
import tempfile
import time

from latency import BINARY, child

PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aHh8AAAAASUVORK5CYII=")
FORMATS = {
    "png": ("image/png", PNG, True),
    "files": ("text/uri-list", b"file:///tmp/Luma%20demo.txt\r\nfile:///tmp/second.png\r\n", True),
    "large": ("text/plain", b"abc" * 400000, False),
    "private": ("text/plain", b"synthetic private marker", False),
}


def fixture(root, name, action):
    import gi
    gi.require_version("Gtk", "4.0")
    gi.require_version("Gdk", "4.0")
    from gi.repository import Gdk, GLib, Gtk
    GLib.set_prgname("clipboard-fixture")
    Gtk.init()
    window = Gtk.Window()
    clipboard = window.get_clipboard()
    mime, payload, retain = FORMATS[name]
    loop = GLib.MainLoop()

    def publish(*_):
        providers = [Gdk.ContentProvider.new_for_bytes(mime, GLib.Bytes.new(payload))]
        if name == "private":
            providers.append(Gdk.ContentProvider.new_for_bytes(
                "x-kde-passwordManagerHint", GLib.Bytes.new(b"secret")))
        assert clipboard.set_content(Gdk.ContentProvider.new_union(providers))
        (root / "copied").touch()
        return True

    def received(obj, result):
        stream, fmt = obj.read_finish(result)
        chunks = []
        while block := stream.read_bytes(65536, None).get_data():
            chunks.append(block)
        assert fmt == mime and b"".join(chunks) == payload
        (root / "match").touch()
        loop.quit()

    def ready():
        if action == "source":
            (root / "ready").touch()
        elif action == "later" and not retain:
            assert not clipboard.get_formats().contain_mime_type(mime)
            (root / "match").touch()
            loop.quit()
        else:
            clipboard.read_async([mime], 0, None, received)
        return False

    keys = Gtk.EventControllerKey()
    keys.connect("key-pressed", lambda _, key, *args: key == Gdk.KEY_c and publish())
    window.add_controller(keys)
    window.present()
    GLib.timeout_add(300, ready)
    loop.run()


def main(root, stack):
    env = {k: v for k, v in os.environ.items() if not k.startswith(("LUMA_", "XKB_", "XDG_"))
           and k not in ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS")}
    env.update(XDG_RUNTIME_DIR=str(root), HOME=str(root), WAYLAND_DISPLAY="wayland-luma",
               GDK_BACKEND="wayland", GTK_A11Y="none", GSETTINGS_BACKEND="memory")
    apps = root / ".local/share/applications"
    apps.mkdir(parents=True)
    (apps / "clipboard-fixture.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=Fixture\nCategories=TextEditor;\n")
    server = stack.enter_context(child([BINARY], env))

    def wait(name):
        for _ in range(150):
            if (root / name).exists():
                return
            assert server.poll() is None
            time.sleep(.04)
        raise AssertionError(name)

    wait("luma-control")
    ctl = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
    ctl.connect(str(root / "luma-control"))

    def read(action):
        with child([sys.executable, "-B", __file__, str(root), name, action], env) as app:
            assert app.wait(timeout=6) == 0
            (root / "match").unlink()

    for name in FORMATS:
        with child([sys.executable, "-B", __file__, str(root), name, "source"], env):
            wait("ready")
            (root / "ready").unlink()
            for code, state in [(133, 1), (54, 1), (54, 0), (133, 0)]:
                ctl.send(f"key {code} {state}".encode())
                time.sleep(.04)
            wait("copied")
            (root / "copied").unlink()
            read("live")
        read("later")
        print("ok", name, "live transfer and exit policy", flush=True)


if __name__ == "__main__":
    if len(sys.argv) == 4:
        fixture(Path(sys.argv[1]), *sys.argv[2:])
    else:
        with tempfile.TemporaryDirectory(prefix="luma-mime-") as tmp, contextlib.ExitStack() as stack:
            main(Path(tmp), stack)
