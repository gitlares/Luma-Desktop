"""Kill the compositor and check that the session comes back with Luma's apps and notes.
Runs disposable private virtual sessions. Requires both release binaries.
Note text is checked only if the Notes build writes notes-text. The output says which.
"""
import os
from pathlib import Path
import signal
import socket
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
H, O, L, A, X, Y = 43, 32, 46, 38, 53, 29


def wait(what, test, limit=8):
    end = time.monotonic() + limit
    while time.monotonic() < end:
        value = test()
        if value:
            return value
        time.sleep(.02)
    raise AssertionError(f"Timed out: {what}")


class Session:
    def __init__(self, log, *args):
        env = {k: v for k, v in os.environ.items()
               if not k.startswith("LUMA_") and k not in ("DISPLAY", "WAYLAND_DISPLAY")}
        env["LUMA_LANGUAGE"] = "en"
        self.log = log
        with open(log, "w") as out:
            self.proc = subprocess.Popen(["./lab.sh", *args], cwd=HERE, env=env, stdout=out,
                                         stderr=out, stdin=subprocess.DEVNULL, start_new_session=True)
        self.runtime = Path(wait("runtime", lambda: self.lines("Runtime "))[0])
        self.server()

    def lines(self, prefix):
        return [v[len(prefix):] for v in self.log.read_text(errors="replace").splitlines()
                if v.startswith(prefix)]

    def server(self, count=1):
        """PID of the nth compositor of this session."""
        pids = lambda: [v for v in self.lines("Compositor ") if v.isdigit()]
        return int(wait(f"compositor {count}", lambda: pids()[count - 1:])[0])

    def send(self, message):
        with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as s:
            s.sendto(message.encode(), str(self.runtime / "luma-control"))

    def read(self, name):
        try:
            return (self.runtime / name).read_text()
        except FileNotFoundError:
            return ""

    def apps(self, *codes):
        wait(f"apps {codes}", lambda: set(codes) <= set(self.read("open-apps")))

    def type(self, *keys):
        for key in keys:
            self.send(f"key {key} 1")
            self.send(f"key {key} 0")

    def text(self, value):
        wait(f"notes contain {value}", lambda: value in self.read("notes-text"))

    def clients(self):
        """Command lines of Luma's clients that belong to this session."""
        found = []
        for path in Path("/proc").glob("[0-9]*"):
            try:
                args = (path / "cmdline").read_bytes().split(b"\0")
                if (args[0].endswith(b"luma-gpui")
                        and f"XDG_RUNTIME_DIR={self.runtime}\0".encode() in (path / "environ").read_bytes()):
                    found.append(args[1].decode())
            except (OSError, IndexError):
                pass
        return sorted(found)

    def stop(self):
        if self.proc.poll() is None:
            os.killpg(self.proc.pid, signal.SIGTERM)
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                os.killpg(self.proc.pid, signal.SIGKILL)
                self.proc.wait()


def crash(s, count):
    began = time.monotonic()
    os.kill(s.server(count), signal.SIGKILL)
    s.server(count + 1)
    wait("panel", lambda: (s.runtime / "open-apps").exists())
    return time.monotonic() - began


def limits(log):
    began = time.monotonic()
    s = Session(log, "--notes")
    try:
        s.apps("N")
        s.send("finder")
        s.apps("N", "F")
        s.send("show")
        time.sleep(.3)
        s.type(H, O, L, A)
        time.sleep(.3)
        keeps = (s.runtime / "notes-text").exists()
        if keeps:
            s.text("hola")
            mode = (s.runtime / "notes-text").stat().st_mode & 0o777
            assert mode == 0o600, oct(mode)
        else:
            print("NOT CHECKED: this Notes build does not keep its text")
        time.sleep(max(0, 11.5 - (time.monotonic() - began)))
        print(f"restart after a failure: {crash(s, 1):.2f} s")
        s.apps("N", "F")
        assert s.clients() == ["--finder", "--notes", "--panel"], s.clients()
        s.send("show")
        time.sleep(.3)
        if keeps:
            s.type(X)
            s.text("holax")
            print("typing continues the recovered note")
        print("apps reopened")
        crash(s, 2)
        time.sleep(1)
        assert s.clients() == ["--panel"], s.clients()
        s.send("show")
        s.apps("N")
        time.sleep(.3)
        if keeps:
            s.type(Y)
            s.text("holaxy")
        print("an early failure skips the apps, and Notes still opens on demand")
        crash(s, 3)
        os.kill(s.server(4), signal.SIGKILL)
        assert s.proc.wait(8) != 0
        assert not s.runtime.joinpath("notes-text").exists()
        wait("clients gone", lambda: not s.clients())
        print("the fourth failure in a row ends the session and leaves nothing running")
    finally:
        s.stop()


def requested_end(log):
    s = Session(log, "--on-demand")
    try:
        wait("panel", lambda: (s.runtime / "open-apps").exists())
        os.kill(s.server(), signal.SIGTERM)
        s.proc.wait(5)
        assert "Restart" not in log.read_text()
        print("a request to stop ends the session without a restart")
    finally:
        s.stop()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="luma-test-") as tmp:
        try:
            limits(Path(tmp) / "limits.log")
            requested_end(Path(tmp) / "end.log")
        except BaseException:
            for log in Path(tmp).glob("*.log"):
                print(f"--- {log.name}\n{log.read_text(errors='replace')[-3000:]}")
            raise
