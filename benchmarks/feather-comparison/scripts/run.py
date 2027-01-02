"""Physical session collector. Run outside the measured login scope."""

import sys, os, json, time, subprocess as sp, re, statistics
from pathlib import Path as P

tag, test = sys.argv[1:]
out = P("runs", tag).resolve()
clock = time.monotonic
sleep = time.sleep


def tty():
    assert P("/sys/class/tty/tty0/active").read_text().strip() == "tty8"
    assert P("/sys/class/drm/card1-HDMI-A-1/enabled").read_text().strip() == "enabled"


def sudo(*args):
    return sp.check_output(["sudo", "-n", *args], text=True)


def pids():
    return [int(p) for p in (scope / "cgroup.procs").read_text().split()]


def proc(p):
    return P("/proc", str(p))


def env(p):
    return dict(
        v.split("=", 1) for v in sudo("cat", str(proc(p) / "environ")).split("\0") if "=" in v
    )


def capture(name):
    tty()
    state = sudo("cat", "/sys/kernel/debug/dri/1/state")
    formats = re.findall(r"format=([A-Z0-9]{4})", state)
    print("planes", formats, flush=True)
    fmt = {
        "XR24": "bgr0",
        "AR24": "bgra",
        "AB24": "rgba",
        "XB24": "rgb0",
        "XR30": "x2rgb10le",
        "AR30": "x2rgb10le",
    }.get(next(iter(formats), ""), "bgr0")
    for vf in dict.fromkeys(
        [
            "hwmap=derive_device=vaapi,hwdownload,format=" + fmt,
            "hwdownload,format=" + fmt,
            "hwmap=derive_device=vaapi,hwdownload,format=bgra",
            "hwmap=derive_device=vaapi,hwdownload,format=x2rgb10le",
            "hwdownload,format=bgra",
        ]
    ):
        tty()
        r = sp.run(
            [
                "sudo",
                "-n",
                "timeout",
                "10",
                "ffmpeg",
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-device",
                "/dev/dri/card1",
                "-f",
                "kmsgrab",
                "-i",
                "-",
                "-vf",
                vf,
                "-frames:v",
                "1",
                "-c:v",
                "png",
                "-f",
                "image2pipe",
                "-",
            ],
            capture_output=True,
        )
        if not r.returncode and r.stdout.startswith(b"\x89PNG"):
            (out / (name + ".png")).write_bytes(r.stdout)
            return
    print("capture failed", r.stderr[:120])


def find():
    for i in range(300):
        try:
            group = (out / "group").read_text().strip()
            if "::" not in group:
                sleep(0.05)
                continue
            scope = P("/sys/fs/cgroup" + group.split("::")[1])
            assert scope.name == "session-" + (out / "session").read_text().strip() + ".scope"
            rows = {
                int(p): (proc(p) / "comm").read_text().strip()
                for p in (scope / "cgroup.procs").read_text().split()
            }
            server = next(
                p
                for p, n in rows.items()
                if n == ("luma-compositor" if tag[0] == "l" else "feather-de")
            )
            panel = (
                next(p for p, n in rows.items() if n == "luma-gpui") if tag[0] == "l" else server
            )
            e = env(panel)
            assert e["HOME"] == str(out / "home")
            rt = P(e["XDG_RUNTIME_DIR"])
            display = next(f.name for f in rt.glob("wayland-*") if f.is_socket())
            e.update(WAYLAND_DISPLAY=display, GDK_BACKEND="wayland", QT_QPA_PLATFORM="wayland")
            return scope, server, panel, e
        except (FileNotFoundError, StopIteration, ProcessLookupError):
            sleep(0.05)
    raise RuntimeError("Session did not start")


scope, server, panel, e = find()
ready = clock() - float((out / "started").read_text())
sleep(3)
tty()
mode = [
    s.strip() for s in sudo("cat", "/sys/kernel/debug/dri/1/state").splitlines() if 'mode: "' in s
]
print(mode, server, panel, e["WAYLAND_DISPLAY"], flush=True)
drivers = {}
for pid in {server, panel}:
    drivers[str(pid)] = sorted(
        set(
            s.split("/")[-1]
            for s in sudo("cat", str(proc(pid) / "maps")).splitlines()
            if any(
                k in s
                for k in ["vulkan", "gallium", "libEGL", "radeonsi", "swrast", "libGL", "llvmpipe"]
            )
        )
    )
print(drivers, flush=True)
(out / "hardware.json").write_text(
    json.dumps(dict(mode=mode, drivers=drivers, socket_ready_s=ready))
)
if test == "smoke":
    capture("screen")
    print([(p, (proc(p) / "comm").read_text().strip()) for p in pids()])
    from meter import measure

    measure(out, "smoke", pids, tty, 2, {server, panel})
    sys.exit(0)
assert any('"1920x1080": 75 ' in m for m in mode), mode
from meter import measure


def run(scene, seconds, clients=(), action=None, trace=True):
    return measure(out, scene, pids, tty, seconds, {server, panel}, clients, action, trace)


if test in ("idle", "long"):
    sleep(30)
    for k in range(15 if test == "long" else 1):
        run("idle" + str(k), 60)
    capture("idle")
    sys.exit(0)

from work import Driver

Driver(globals()).execute(test)
