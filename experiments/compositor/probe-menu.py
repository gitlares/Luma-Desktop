"""Drive an application's global menu in a private virtual desktop.

Usage: probe-menu.py OUTDIR "APP COMMAND" STEP...
Steps: shot:NAME, click:X:Y, move:X:Y, type:TEXT, key:Return|Down|BackSpace|Escape,
wait:SECONDS. Build both crates first. Needs dbus-run-session and ImageMagick.

Check with the GTK fixture (1280x800, prints "RAN deep"):
  probe-menu.py /tmp/menu "python3 menu-fixture.py" click:387:16 type:dee key:Return
"""
import os, socket, struct, subprocess, sys, tempfile, time, shlex
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
out, command, steps = sys.argv[1], sys.argv[2], sys.argv[3:]
if not os.environ.get("LUMA_PRIVATE_BUS"):
    tmp = tempfile.mkdtemp(prefix="luma-menu-")
    env = {k: v for k, v in os.environ.items() if not k.startswith("LUMA_") and k not in
           ("DISPLAY", "WAYLAND_SOCKET", "WAYLAND_DEBUG", "DBUS_SESSION_BUS_ADDRESS")}
    env.update(XDG_RUNTIME_DIR=tmp, XDG_CONFIG_HOME=tmp + "/config", XDG_CACHE_HOME=tmp + "/cache",
               XDG_DATA_HOME=tmp + "/data", HOME=tmp,
                GSETTINGS_BACKEND="memory", WAYLAND_DISPLAY="wayland-luma",
               LUMA_CONTROL=tmp + "/luma-control", LUMA_PREVIEW="1", LUMA_PRIVATE_BUS="1",
               LUMA_KEYBOARD="pc", WGPU_BACKEND="vulkan", LUMA_MODE="1280x800", LUMA_SCALE="1",
               XDG_CURRENT_DESKTOP="Luma", XDG_SESSION_TYPE="wayland", NO_AT_BRIDGE="1", LANG="en_US.UTF-8")
    os.execvpe("dbus-run-session", ["dbus-run-session", "--", sys.executable, __file__] + sys.argv[1:], env)
rt = os.environ["XDG_RUNTIME_DIR"]
os.makedirs(out, exist_ok=True)
log = open(out + "/session.log", "w")
def run(args): return subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
children = [run([root + "/compositor/target/release/luma-compositor"])]
try:
    for _ in range(200):
        if os.path.exists(rt + "/preview.sock"): break
        time.sleep(.05)
    children.append(run([root + "/gpui/target/luma-gpui-vulkan", "--panel"]))
    time.sleep(2)
    s = socket.socket(socket.AF_UNIX); s.settimeout(8); s.connect(rt + "/preview.sock")
    stream = s.makefile("rb")
    get = stream.read
    s.sendall(get(12)); get(2); s.sendall(b"\1"); get(4); s.sendall(b"\1")
    w, h = struct.unpack("!HH", get(4)); get(16); get(int.from_bytes(get(4), "big"))
    def shot(name):
        time.sleep(.6)
        s.sendall(struct.pack("!BBHHHH", 3, 0, 0, 0, w, h)); get(4); get(12)
        data = get(w * h * 4)
        subprocess.run(["magick", "-size", f"{w}x{h}", "-depth", "8", "bgra:-", "-alpha", "off", f"{out}/{name}.png"], input=data, check=True)
    def mouse(x, y, mask): s.sendall(struct.pack("!BBHH", 5, mask, x, y))
    children.append(run(shlex.split(command)))
    time.sleep(6)
    for step in steps:
        kind, *args = step.split(":")
        if kind == "shot": shot(args[0])
        elif kind == "click":
            x, y = map(int, args)
            for mask in (0, 1, 0): mouse(x, y, mask); time.sleep(.1)
            time.sleep(.6)
        elif kind == "move": mouse(int(args[0]), int(args[1]), 0); time.sleep(.6)
        elif kind in ("type", "key"):
            keys = [ord(c) for c in args[0]] if kind == "type" else [{"Return": 0xff0d, "Down": 0xff54, "BackSpace": 0xff08, "Escape": 0xff1b}[args[0]]]
            for k in keys:
                for down in (1, 0): s.sendall(struct.pack("!BBHI", 4, down, 0, k))
                time.sleep(.05)
            time.sleep(.5)
        elif kind == "wait": time.sleep(float(args[0]))
finally:
    import signal
    for c in reversed(children):
        try: os.killpg(c.pid, signal.SIGTERM)
        except ProcessLookupError: pass
