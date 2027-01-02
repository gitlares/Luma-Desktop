"""Private Wayland clipboard round trip. Requires GTK 4, PyGObject and Brave."""
import contextlib
import importlib
import os
import struct
from pathlib import Path
import socket
import signal
import subprocess
import sys
import tempfile
import time

from latency import BINARY, child


def editor(root):
    import gi
    gi.require_version("Gtk", "4.0")
    from gi.repository import Gtk, GLib
    GLib.set_prgname("clipboard-fixture")
    Gtk.init()
    win = Gtk.Window()
    view = Gtk.TextView()
    win.set_title("Clipboard · GTK")
    view.set_left_margin(24)
    view.set_top_margin(24)
    win.set_child(view)
    win.set_default_size(400, 300)
    buf = view.get_buffer()
    buf.set_text("Luma-ñ-42")
    win.present()
    view.grab_focus()

    def update():
        text = buf.get_text(*buf.get_bounds(), False)
        if text == "Luma-ñ-42":
            (root / "ready").touch()
        if not text:
            (root / "empty").touch()
        if text == "Luma-ñ-42-okz":
            (root / "native").touch()
        if text == "Luma-ñ-42-ok":
            (root / "returned").touch()
        return True

    GLib.timeout_add(40, update)
    GLib.MainLoop().run()


def check_keys(root, chord):
    focus = importlib.import_module("probe-focus")

    class Keys(focus.Client):
        mask = 0

        def event(self, target, opcode, body):
            super().event(target, opcode, body)
            if self.kinds.get(target) != "keyboard":
                return
            if opcode == 4:
                self.mask = struct.unpack_from("II", body)[1]
            elif opcode == 3:
                _, _, key, state = struct.unpack("IIII", body)
                if key in (46, 47):
                    events.append((key, state, self.mask))

    for name, mask in (("fixture-term", 5), ("fixture-game", 64), ("fixture-remote", 64),
                       ("org.luma.Test", 64), ("unclassified", 64), ("clipboard-fixture", 4)):
        events = []
        client = Keys(root / "wayland-luma")
        client.send(client.top, 3, focus.text(name))
        client.show()
        chord(125, 46)
        chord(125, 47)
        chord(29, 46)
        client.sync()
        assert events == [(code, state, mods) for code, mods in ((46, mask), (47, mask), (46, 4))
                          for state in (1, 0)], (name, events)
        assert client.mask == 0, name
        client.sock.close()
    print("ok contextual shortcuts, balanced releases and physical Control")


def main(root, stack):
    env = {k: v for k, v in os.environ.items() if not k.startswith(("LUMA_", "XKB_", "XDG_"))
           and k not in ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS")}
    env.update(XDG_RUNTIME_DIR=str(root), HOME=str(root), WAYLAND_DISPLAY="wayland-luma",
               GDK_BACKEND="wayland", GTK_A11Y="none", GSETTINGS_BACKEND="memory",
               LUMA_PREVIEW="1", LUMA_KEYBOARD="pc", XKB_DEFAULT_LAYOUT="latam")
    apps = root / ".local/share/applications"
    apps.mkdir(parents=True)
    (apps / "clipboard-fixture.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=Fixture\nCategories=TextEditor;\n")
    for name, role in (("term", "TerminalEmulator"), ("game", "Game"), ("remote", "RemoteAccess")):
        (apps / f"fixture-{name}.desktop").write_text(
            f"[Desktop Entry]\nType=Application\nName=Fixture\nCategories={role};\n")
    if os.environ.get("LUMA_SAVE_FRAMES") == "1":
        env.update(LUMA_MODE="1440x900", LUMA_LANGUAGE="en")
        if wall := os.environ.get("LUMA_TEST_WALL"):
            env["LUMA_BACKGROUND_RGBA"] = wall
    server = stack.enter_context(child([BINARY], env))

    def wait(test, what):
        for _ in range(160):
            assert server.poll() is None
            if test():
                print("ok", what, flush=True)
                return
            time.sleep(.05)
        raise AssertionError(what)

    wait(lambda: (root / "luma-control").is_socket(), "private compositor")
    ctl = stack.enter_context(socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM))
    ctl.connect(str(root / "luma-control"))

    def chord(*keys):
        for state in (1, 0):
            for key in keys if state else reversed(keys):
                ctl.send(f"key {key+8} {state}".encode())
                time.sleep(.035)
        time.sleep(.15)

    def capture(name):
        if os.environ.get("LUMA_SAVE_FRAMES") == "1":
            with open(name + ".rgba", "xb") as file:
                subprocess.run([sys.executable, "-B", Path(__file__).with_name("probe.py"), "--capture"],
                               env=env, stdout=file, check=True, timeout=8)

    ctrl, cmd, a, c, x, v = 29, 125, 30, 46, 45, 47
    check_keys(root, chord)
    if panel := os.environ.get("LUMA_TEST_PANEL"):
        stack.enter_context(child([panel, "--panel"], env))
        time.sleep(.7)
    gtk = stack.enter_context(child([sys.executable, "-B", __file__, str(root)], env))
    wait(lambda: (root / "ready").exists(), "GTK editor")
    time.sleep(.4)
    chord(ctrl, a)
    chord(ctrl, c)
    page = root / "test.html"
    page.write_text("""<!doctype html><meta charset="utf-8"><title>ClipboardReady</title>
    <style>
    body{background:#f5f5f8;color:#26262a;font:17px system-ui;margin:10%}
    h1{font-size:27px;letter-spacing:-.7px}
    textarea{font:24px system-ui;color:#222;background:white;padding:20px;
      width:85%;height:90px;border-radius:14px;border:1px solid #999}
    </style>
    <h1>Shared clipboard</h1>
    <p>Paste the sample from the GTK editor into this field.</p>
    <textarea autofocus></textarea><p id="result"></p><script>
    const box=document.querySelector('textarea');
    box.oninput=()=>{if(box.value==='Luma-ñ-42'){
        document.title='PasteVerified';document.querySelector('#result').textContent='Received the original text, including ñ.';
        box.value+='-ok';box.select();
    }};
    </script>""")
    log = root / "browser.log"
    out = stack.enter_context(log.open("wb"))
    # Chromium helpers can finish flushing their disposable profile after the parent exits.
    def finish_browser():
        with contextlib.suppress(ProcessLookupError):
            os.killpg(browser.pid, signal.SIGTERM)
            with contextlib.suppress(subprocess.TimeoutExpired):
                browser.wait(timeout=2)
            for _ in range(60):
                time.sleep(.05)
                os.killpg(browser.pid, 0)
            os.killpg(browser.pid, signal.SIGKILL)

    browser = stack.enter_context(child(["brave-browser", "--ozone-platform=wayland",
        "--user-data-dir=" + str(root / "profile"), "--no-first-run", "--no-default-browser-check",
        "--disable-background-networking", "--disable-sync", "--password-store=basic",
        page.as_uri()], env | {"WAYLAND_DEBUG": "client"}, stderr=out, start_new_session=True))
    stack.callback(finish_browser)

    def titled(name):
        return any("set_title(" in line and name in line for line in log.read_text(errors="replace").splitlines())

    wait(lambda: titled("ClipboardReady"), "Brave native Wayland")
    time.sleep(.6)
    chord(cmd, v)
    wait(lambda: titled("PasteVerified"), "GTK to Brave web input")
    capture("web-paste")
    chord(cmd, c)
    chord(ctrl, 38)  # address bar
    chord(cmd, v)
    capture("address-paste")
    chord(ctrl, a)
    chord(cmd, c)
    chord(cmd, 15)
    chord(ctrl, a)
    chord(cmd, x)
    wait(lambda: (root / "empty").exists(), "GTK cut")
    chord(cmd, 15)
    chord(ctrl, a)
    chord(cmd, c)
    chord(cmd, 15)
    chord(cmd, v)
    wait(lambda: (root / "returned").exists(), "Brave address bar to GTK")
    chord(ctrl, a)
    chord(cmd, c)
    time.sleep(.25)
    gtk.terminate()
    gtk.wait(timeout=3)
    time.sleep(.4)
    (root / "returned").unlink()
    (root / "ready").unlink()
    stack.enter_context(child([sys.executable, "-B", __file__, str(root)], env))
    wait(lambda: (root / "ready").exists(), "second GTK process")
    time.sleep(.3)
    chord(ctrl, a)
    chord(cmd, v)
    wait(lambda: (root / "returned").exists(), "paste after source exit")
    capture("after-exit")
    if panel:
        stack.enter_context(child([panel, "--notes"], env))
        time.sleep(1.2)
        chord(cmd, a)
        chord(cmd, v)
        chord(44)  # Append z so stale clipboard contents cannot pass this test.
        chord(cmd, a)
        chord(cmd, c)
        capture("notes")
        chord(cmd, 15)
        chord(ctrl, a)
        chord(cmd, v)
        wait(lambda: (root / "native").exists(), "native Notes round trip")


if __name__ == "__main__":
    if len(sys.argv) == 2:
        editor(Path(sys.argv[1]))
    else:
        with tempfile.TemporaryDirectory(prefix="luma-clipboard-") as tmp:
            with contextlib.ExitStack() as stack:
                main(Path(tmp), stack)
