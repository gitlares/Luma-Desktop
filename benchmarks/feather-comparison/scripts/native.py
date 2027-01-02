"""Use only generated data in disposable per-app homes."""

from pathlib import Path as P
import os, time, shutil
from input import Seat

sleep = time.sleep
clock = time.monotonic
root = P.cwd()


def terminals(d):
    d.seat = Seat(d.check)
    s = d.seat
    for key in ["luma", "feather"] if d.tag[0] == "l" else ["feather", "luma"]:
        home = d.out / key
        home.mkdir()
        os.mkfifo(home / "trigger")
        args = [key + "-terminal"]
        env = dict(
            HOME=str(home), SHELL=str(root / "scripts/shell"), LAB_RC=str(root / "scripts/bashrc")
        )
        d.sample(key + "-base", 1)
        d.sample(key + "-cold", 1.8, lambda t: (sleep(0.2), d.open(args, env)))
        if not (home / "connected").exists():
            d.mark("missing-shell", client=key)
            d.close()
            continue
        fd = os.open(home / "trigger", os.O_RDWR | os.O_NONBLOCK)
        try:
            d.sample(key + "-idle", 4)
            for n in [1000, 10000, 20000, 100000]:

                def output(t):
                    sleep(0.2)
                    start = clock()
                    os.write(fd, f"{n}\n".encode())
                    while clock() - start < 7:
                        if (home / "done").exists() and (home / "done").read_text().splitlines()[
                            -1:
                        ] == [str(n)]:
                            d.mark(
                                "pty-drained",
                                client=key,
                                lines=n,
                                elapsed=clock() - start,
                                geometry=(home / "geometry").read_text().strip(),
                            )
                            return
                        sleep(0.005)
                    d.mark("pty-timeout", client=key, lines=n)

                d.sample(key + "-lines-" + str(n), 5 if n == 100000 else 2, output)
                if n in (1000, 100000):
                    d.capture(key + str(n))
            os.write(fd, b"stop\n")
            sleep(0.4)
            d.sample(key + "-scroll", 3, lambda _: s.scroll(120))

            def type_text(t):
                for i in range(12):
                    d.mark("keypress", client=key)
                    s.key(30 + i % 8)
                    sleep(0.14)

            d.sample(key + "-keys", 2.4, type_text)
            s.key(29, 22)
            s.send(s.mouse, (1, 272, 1))
            s.move(120, 0)
            s.send(s.mouse, (1, 272, 0))
            sleep(0.15)
            s.key(*([125, 46] if key == "luma" else [29, 42, 46]))
            s.key(*([125, 47] if key == "luma" else [29, 42, 47]))
            sleep(0.3)
            d.capture(key + "-selection")
            s.key(29, 22)
            s.key(*([125, 20] if key == "luma" else [29, 42, 20]))
            sleep(0.8)
            d.capture(key + "-tabs")
            d.sample(key + "-tabs", 2)
        finally:
            os.close(fd)
            d.close()
        sleep(0.5)
        d.sample(key + "-warm", 1.8, lambda t: (sleep(0.2), d.open(args, env)))
        d.close()
        sleep(1)
        d.sample(key + "-closed", 1, trace=False)


def documents(d):
    d.seat = Seat(d.check)
    s = d.seat
    cases = ["luma", "feather"] if d.tag[0] == "l" else ["feather", "luma"]
    home = d.out / "catalog"
    home.mkdir()
    previous = 0
    for n in (100, 1000, 10000):
        for i in range(previous, n):
            path = home / f"Project-{i:05d}"
            if i % 100 == 0:
                path.mkdir()
            elif i % 100 == 1:
                shutil.copyfile(root / "wall.png", path.with_suffix(".png"))
            else:
                path.with_suffix(".txt").write_text("Synthetic document\n")
        previous = n
        for key in cases:
            args = ["luma-gpui", "--finder"] if key == "luma" else ["feather-files", str(home)]
            name = f"{key}-files-{n}"
            d.sample(name + "-open", 2, lambda t: (sleep(0.2), d.open(args, dict(HOME=str(home)))))
            if d.children[0].poll() is None:
                d.capture(name)
                d.sample(name + "-scroll", 2, lambda _: s.scroll(80))
                s.key(108)
                sleep(0.25)
                d.capture(name + "-after")
                s.key(102)
                s.key(28)
                sleep(0.45)
                d.capture(name + "-enter")
            d.close()
            sleep(0.5)
    for key in cases:
        for size in [0] if key == "luma" else [0, 10000, 100000, 1000000]:
            name = f"{key}-notes-{size}"
            args = ["luma-gpui", "--notes"] if key == "luma" else ["feather-notes"]
            data = d.out / name / "data"
            data.mkdir(parents=True)
            if key == "feather":
                path = data / "feather-notes"
                path.mkdir()
                (path / "1.txt").write_bytes((b"Graphics lab     \n" * 60000)[:size])
            d.open(args, dict(XDG_DATA_HOME=str(data)))
            sleep(1)
            if d.children[0].poll() is None:
                ctrl = 125 if key == "luma" else 29
                if key == "luma":
                    s.key(ctrl, 30)
                    s.key(14)
                    sleep(0.4)
                d.capture(name)

                def edit(t):
                    for k in [20, 18, 31, 20]:
                        s.key(k)
                    s.key(ctrl, 30)
                    s.key(ctrl, 46)
                    s.key(ctrl, 47)
                    s.scroll(48)

                d.sample(name, 2, edit)
                d.capture(name + "-edit")
            d.close()
            sleep(0.5)
    d.sample("retained", 1)
