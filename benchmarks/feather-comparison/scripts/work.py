"""Workload driver. Only children of the runner and its disposable login are in scope."""

import os, sys, time, subprocess as sp, json, signal, shutil, contextlib, math, struct
from pathlib import Path as P
from concurrent.futures import ThreadPoolExecutor
from input import Seat
from meter import measure

clock = time.monotonic
sleep = time.sleep
root = P.cwd()


def record(out, name, **fields):
    with (out / "activity.jsonl").open("a") as f:
        print(json.dumps(dict(t=clock(), name=name, **fields)), file=f)


def descendants(p):
    yield p
    for f in P("/proc", str(p), "task").glob("*/children"):
        try:
            for child in f.read_text().split():
                yield from descendants(int(child))
        except (FileNotFoundError, ProcessLookupError):
            pass


def safe():
    free = int(
        next(
            s for s in P("/proc/meminfo").read_text().splitlines() if s.startswith("MemAvailable:")
        ).split()[1]
    )
    vram = P("/sys/class/drm/card1/device")
    return (
        free > 2200 * 1024
        and int((vram / "mem_info_vram_used").read_text())
        < 0.72 * int((vram / "mem_info_vram_total").read_text())
        and shutil.disk_usage(root).free > 8 * 2**30
    )


class Driver:
    def __init__(self, ns):
        self.out = ns["out"]
        self.e = ns["e"].copy()
        self.e.update(
            PATH=str(root / "bin") + ":" + self.e["PATH"],
            XDG_SESSION_TYPE="wayland",
            LANG="C.UTF-8",
            LC_ALL="C.UTF-8",
        )
        self.home = P(self.e["HOME"])
        self.capture = ns["capture"]
        self.pids = ns["pids"]
        self.core = {ns["server"], ns["panel"]}
        self.tty = ns["tty"]
        self.tag = ns["tag"]
        self.children = []
        self.seat = None
        self.idx = 0

    def check(self):
        self.tty()
        if not self.core.issubset(self.pids()):
            raise RuntimeError("Desktop restarted")

    def mark(self, name, **fields):
        record(self.out, name, **fields)

    def open(self, args, custom=None):
        self.check()
        if not safe():
            raise RuntimeError("Resource guard")
        self.idx += 1
        with (self.out / f"client-{self.idx}.log").open("wb") as f:
            start = clock()
            p = sp.Popen(
                list(map(str, args)),
                env={**self.e, **(custom or {})},
                cwd=self.home,
                stdin=sp.DEVNULL,
                stdout=f,
                stderr=sp.STDOUT,
                start_new_session=True,
            )
        self.children.append(p)
        self.mark("spawn", index=self.idx, pid=p.pid, start=start, binary=P(args[0]).name)
        return p

    def close(self):
        for p in reversed(self.children):
            if p.poll() is None:
                with contextlib.suppress(ProcessLookupError):
                    os.killpg(p.pid, signal.SIGTERM)
                try:
                    p.wait(timeout=1)
                except sp.TimeoutExpired:
                    with contextlib.suppress(ProcessLookupError):
                        os.killpg(p.pid, signal.SIGKILL)
                    p.wait(timeout=2)
        self.children.clear()

    def sample(self, scene, sec=2, action=None, trace=True):
        clients = [p.pid for p in self.children]

        def allids():
            return sorted(
                set(self.pids()).union(
                    *(descendants(p.pid) for p in self.children if p.poll() is None)
                )
            )

        self.mark("start", scene=scene)
        item = measure(self.out, scene, allids, self.check, sec, self.core, clients, action, trace)
        self.mark(
            "end", scene=scene, exits=[p.returncode for p in self.children if p.poll() is not None]
        )
        return item

    def probe(self, k, scene="ui", rate=0, n=1, w=800, h=600, windows=1, exe=None):
        return self.open([exe or "probe-" + k, scene, w, h, rate, n, windows])

    def pair(self):
        return ["gpui", "tiny"] if self.tag[0] == "l" else ["tiny", "gpui"]

    def micro(self, quick=False):
        self.sample("baseline")
        cases = [
            ("empty", 0, 1, w, h) for w, h in [(400, 300), (800, 600), (1280, 720), (1920, 1080)]
        ]
        cases += [
            ("ui", 0, 1),
            ("ui", 30, 1),
            ("text", 0, 1),
            ("text", 30, 1),
            ("images", 0, 1),
            ("images", 30, 48),
        ]
        cases += [("list", 60, n) for n in (100, 1000, 10000)]
        cases += [("damage", 60, n) for n in (1, 10, 25, 50, 100)]
        cases += [("anim", r, 1) for r in (0, 1, 10, 30, 60, 75)]
        if quick:
            cases = [("ui", 0, 1), ("text", 30, 1), ("anim", 75, 1)]
        for ix, case in enumerate(cases):
            for k in self.pair()[:: 1 if ix % 2 == 0 else -1]:
                key = "-".join(map(str, (k, *case)))
                p = self.probe(k, *case)
                sleep(0.85)
                if p.poll() is None:
                    self.sample(key, 4 if case[1] else 2)
                    if (
                        quick
                        or case[:2]
                        in [("ui", 0), ("text", 30), ("images", 30), ("anim", 75), ("list", 60)]
                        or case[0] == "empty"
                    ):
                        self.capture(key)
                else:
                    self.mark("failed", scene=key, code=p.returncode)
                self.close()
                sleep(0.35)
        self.sample("retained")

    def tuned_scale(self):
        self.scale(("process", "window"), ["tuned"])

    def scale(self, modes=("process", "window", "binary"), kinds=None):
        from memory import maps

        for pid in self.core:
            self.mark("mappings", scene="desktop", pid=pid, kib=maps(pid))

        for mode in modes:
            for k in kinds or self.pair():
                key = k + "-" + mode
                self.sample(key + "-0", 1, trace=False)
                last = 0
                copies = []
                try:
                    for n in (1, 2, 5, 10, 20):
                        if not safe():
                            break
                        if mode == "window":
                            self.close()
                            sleep(0.4)
                            self.probe(k, w=800, h=600, windows=n)
                        else:
                            for i in range(last, n):
                                if not safe():
                                    break
                                exe = None
                                if mode == "binary":
                                    exe = self.out / f"copy-{k}-{i}"
                                    shutil.copy2(root / "bin" / ("probe-" + k), exe)
                                    copies.append(exe)
                                self.probe(k, exe=exe)
                                sleep(0.24)
                            if len(self.children) != n:
                                break
                        sleep(1.3 if n < 10 else 2.5)
                        if any(p.poll() != None for p in self.children):
                            break
                        self.sample(key + "-" + str(n), 2, trace=False)
                        if n in (1, 10, 20):
                            pid = self.children[0].pid
                            self.mark("mappings", scene=f"{key}-{n}", pid=pid, kib=maps(pid))
                        if n in (2, 10, 20):
                            self.capture(key + "-" + str(n))
                        last = n
                finally:
                    self.close()
                    for path in copies:
                        path.unlink(missing_ok=True)
                sleep(2)
                self.sample(key + "-closed", 1, trace=False)

    def cross(self):
        cases = {
            "lterm": ["luma-terminal"],
            "fterm": ["feather-terminal"],
            "gtk": ["/usr/bin/python3", root / "scripts/gtk.py"],
            "qt": ["qt"],
            "gpui": ["probe-gpui", "ui", 800, 600, 0, 1, 1],
            "tiny": ["probe-tiny", "ui", 800, 600, 0, 1, 1],
            "video": [
                "gst-launch-1.0",
                "-q",
                "playbin",
                "uri=" + (root / "bin/clip.mp4").as_uri(),
                "video-sink=waylandsink",
                "audio-sink=fakesink",
            ],
        }
        self.sample("baseline")
        for key in list(cases)[:: 1 if self.tag[0] == "l" else -1]:

            def launch(start):
                sleep(0.25)
                self.open(cases[key])

            self.sample(key + "-open", 1.6, launch)
            if self.children[0].poll() is None:
                self.sample(key + "-live", 4)
                self.capture(key)
            self.close()
            sleep(1)
            self.sample(key + "-closed", 1, trace=False)

    def desktop(self):
        self.seat = Seat(self.check)
        s = self.seat
        self.sample("base")

        def search(start):
            sleep(0.3)
            self.mark("search-key")
            s.key(125, 57)
            sleep(0.65)
            for key in [20, 18, 19, 50]:
                self.mark("type", key=key)
                s.key(key)
                sleep(0.25)

        self.sample("search", 3, search)
        self.capture("search")
        self.sample("results", 3)
        s.key(1)
        sleep(0.5)
        s.key(1)
        sleep(0.6)
        self.sample("search-closed", 2)
        # Anchor against a screen edge before each controlled traversal.
        for _ in range(16):
            s.move(0, 120)
        sleep(0.3)
        for _ in range(16):
            s.move(0, -2)
            sleep(0.018)

        def sweep(start):
            sleep(0.2)
            self.mark("pointer")
            for i in range(400):
                s.move(3 if i % 100 < 50 else -3, 0)
                sleep(max(0, start + 0.2 + (i + 1) / 75 - clock()))

        for i in range(5):
            self.sample("dock" + str(i), 6, sweep)
        self.capture("dock")
        s.click(273)
        sleep(0.5)
        self.capture("menu")
        s.key(1)
        s.move(0, -280)
        sleep(1)
        self.sample("dock-closed")

    def execute(self, kind):
        try:
            if kind == "quick":
                self.micro(True)
            else:
                getattr(self, kind)()
        finally:
            self.close()
            if self.seat:
                self.seat.close()

    def windows(self):
        self.seat = Seat(self.check)
        s = self.seat
        self.open(["/usr/bin/python3", root / "scripts/gtk.py"])
        sleep(0.9)
        self.open(["qt"])
        sleep(1)
        self.capture("overlap")

        def command(key, keys):
            def action(t):
                sleep(0.2)
                self.mark("command", operation=key)
                s.key(*keys)

            self.sample(key, 1.4, action)
            self.capture(key)

        command("focus", [125, 15])
        command("maximize", [125, 29, 33] if self.tag[0] == "l" else [125, 33])
        command("restore", [125, 29, 33] if self.tag[0] == "l" else [125, 33])
        command("minimize", [125, 50])
        command("activate", [125, 15])
        command("away", [29, 106] if self.tag[0] == "l" else [125, 3])
        command("return", [29, 105] if self.tag[0] == "l" else [125, 2])
        self.close()
        sleep(1)
        self.drag()

    def drag(self):
        if not self.seat:
            self.seat = Seat(self.check)
        s = self.seat
        self.open(["/usr/bin/python3", root / "scripts/gtk.py", "drag"])
        sleep(1)
        if self.tag.startswith("ldrag"):
            for _ in range(145):
                s.move(-3, -1)
                sleep(0.008)
            sleep(0.35)
        self.capture("before-move")
        for i, button in enumerate([272, 273]):

            def drag(t):
                sleep(0.2)
                s.send(s.mouse, (1, button, 1))
                for j in range(80):
                    s.move(2, 1)
                    sleep(0.015)
                s.send(s.mouse, (1, button, 0))

            name = ["move", "resize"][i]
            self.sample(name, 2, drag)
            self.capture(name)
        self.close()

    def density(self):
        for k in self.pair():
            self.probe(k, "text", 30, 1, 400, 300)
            sleep(1)
            self.sample(k, 3)
            self.capture(k)
            self.close()
            sleep(0.5)

    def terminals(self):
        from native import terminals

        terminals(self)

    def documents(self):
        from native import documents

        documents(self)

    def startup(self):
        for n in range(5):
            for k in self.pair()[:: 1 if n % 2 else -1]:

                def start(t):
                    sleep(0.45)
                    self.probe(k)

                self.sample("launch-" + k + "-" + str(n), 1.5, start)
                self.close()
                sleep(0.45)

    def paced(self):
        for n in range(5):
            for k in self.pair()[:: 1 if n % 2 else -1]:
                self.probe(k, "anim", 75)
                sleep(0.75)
                self.sample("paced-" + k + "-" + str(n), 4)
                self.close()
                sleep(0.35)

    def variants(self):
        for i in range(5):
            for k in ["gpui", "tiny", "speed", "cached"][:: 1 if i % 2 else -1]:
                self.probe(k, "list", 60, 10000)
                sleep(0.8)
                self.sample(k + "-rows-" + str(i), 4)
                if i == 0:
                    self.capture(k + "-rows")
                self.close()
                sleep(0.35)
        for scene, n in [("text", 1), ("images", 48)]:
            self.probe("speed", scene, 30, n)
            sleep(0.85)
            self.sample("speed-" + scene, 4)
            self.close()
            sleep(0.35)

    def tuned(self):
        for i in range(5):
            for label in ["gpui", "tuned"][:: 1 if i % 2 else -1]:
                self.probe(label, "ui")
                sleep(0.95)
                self.sample(label + "-static-" + str(i), 1.5)
                if i == 0:
                    self.capture(label + "-static")
                self.close()
                sleep(0.35)
                self.probe(label, "list", 60, 10000)
                sleep(0.85)
                self.sample(label + "-load-" + str(i), 4)
                self.close()
                sleep(0.35)

    def effects(self):
        for k in self.pair():
            self.probe(k, "anim", 75)
            sleep(1)
            self.sample(k, 4)
            self.capture(k)
            self.close()

    def allocator(self):
        for i in range(5):
            for label in ["stock", "arenas"][:: 1 if i % 2 else -1]:
                opts = (
                    {}
                    if label == "stock"
                    else dict(
                        MALLOC_ARENA_MAX="2",
                        MALLOC_MMAP_THRESHOLD_="4194304",
                        MALLOC_TRIM_THRESHOLD_="8388608",
                    )
                )
                self.open(["probe-gpui", "list", 800, 600, 60, 10000, 1], opts)
                sleep(0.85)
                self.sample(label + "-" + str(i), 4)
                if i == 0:
                    self.capture(label)
                self.close()
                sleep(0.35)

    def visibility(self):
        self.seat = Seat(self.check)
        s = self.seat
        for k in self.pair():
            self.sample(k + "-base", 1, trace=False)
            for i in range(5):
                self.probe(k, w=400, h=300)
                sleep(0.55)
            sleep(0.5)

            def state(name):
                self.sample(k + "-" + name, 2)
                self.capture(k + "-" + name)

            state("overlap")
            s.key(*([29, 106] if self.tag[0] == "l" else [125, 3]))
            sleep(0.85)
            state("away")
            s.key(*([29, 105] if self.tag[0] == "l" else [125, 2]))
            sleep(0.85)
            for i in range(5):
                s.key(125, 50)
                sleep(0.38)
            state("hidden")
            self.close()
            sleep(1)
            self.sample(k + "-closed", 1, trace=False)

    def browser(self):
        browser = P("/opt/brave.com/brave/brave")
        # Do not use the distribution firefox wrapper, which can change the user's defaults.
        if not browser.is_file():
            self.mark("missing-browser")
            return
        site = self.home / "index.html"
        site.write_text(
            "<!doctype html><meta charset=utf-8><style>body{font:20px monospace;margin:8%;"
            "color:#122743}p:nth-child(odd){background:#dfebf6}</style>"
            "<title>Graphics lab</title><h1>Graphics lab</h1>"
            + "".join(f"<p>Project {i} — Café, mañana, Ελληνικά</p>" for i in range(1000))
        )
        args = [
            browser,
            "--ozone-platform=wayland",
            "--disable-background-networking",
            "--disable-sync",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-component-update",
            "--disable-extensions",
            "--user-data-dir=" + str(self.home / "disposable-browser"),
            "--window-size=800,600",
            site.as_uri(),
        ]
        self.open(args)
        sleep(4)
        if self.children[0].poll() is not None:
            self.mark("unavailable-browser")
            return
        self.capture("site")
        self.sample("steady", 4)
        self.seat = Seat(self.check)
        self.sample("scroll", 3, lambda _: self.seat.scroll(120))
        self.capture("scroll")
        self.close()
        sleep(1)
        self.sample("closed", 2)

    def lenses(self):
        import socket

        assert self.tag[0] == "l"
        self.open(["luma-gpui", "--notes"])
        sleep(1.5)
        path = P(self.e["LUMA_CONTROL"])
        assert path.is_socket() and self.out in path.resolve().parents
        with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as control:
            control.connect(str(path))

            def move(start):
                for n in range(150):
                    sleep(max(0, start + 0.15 + n / 75 - clock()))
                    a = n * math.pi / 75
                    x = round(538 + 360 * math.sin(a))
                    y = round(465 + 45 * math.cos(a))
                    control.send(f"bench-move {x} {y}".encode())

            modes = ["off", "glass", "shadows", "both"]
            for i in range(5):
                for mode in modes[i % 4 :] + modes[: i % 4]:
                    self.check()
                    control.send(("effects " + mode).encode())
                    control.send(b"bench-move 538 510")
                    sleep(0.6)
                    if not i:
                        self.capture(mode)
                    self.sample(mode + "-" + str(i), 2.35, move)

    def terminal_actions(self):
        self.seat = Seat(self.check)
        s = self.seat
        if self.tag[0] == "l":
            for _ in range(145):
                s.move(-3, -1)
                sleep(0.008)
        for key in ["luma", "feather"]:
            home = self.out / key
            home.mkdir()
            os.mkfifo(home / "trigger")
            self.open(
                [key + "-terminal"],
                dict(
                    HOME=str(home),
                    SHELL=str(root / "scripts/shell"),
                    LAB_RC=str(root / "scripts/bashrc"),
                ),
            )
            sleep(1)
            if not (home / "connected").is_file():
                self.close()
                continue
            fd = os.open(home / "trigger", os.O_RDWR | os.O_NONBLOCK)
            try:
                os.write(fd, b"1000\nstop\n")
            finally:
                os.close(fd)
            sleep(0.65)
            self.sample(key + "-scroll", 3, lambda _: s.scroll(96))
            s.send(s.mouse, (1, 272, 1))
            for _ in range(35):
                s.move(3, 0)
                sleep(0.012)
            s.send(s.mouse, (1, 272, 0))
            sleep(0.25)
            self.capture(key + "-selected")
            s.key(*([125, 46] if key == "luma" else [29, 42, 46]))
            sleep(0.25)
            s.key(*([125, 47] if key == "luma" else [29, 42, 47]))
            sleep(0.3)
            self.capture(key + "-paste")
            s.key(29, 22)
            toggle = [125, 29, 33] if self.tag[0] == "l" else [125, 33]
            self.sample(key + "-resize", 1.25, lambda _: s.key(*toggle))
            self.capture(key + "-resized")
            s.key(*toggle)
            for _ in range(35):
                s.move(-3, 0)
                sleep(0.012)
            self.close()
            sleep(0.5)
