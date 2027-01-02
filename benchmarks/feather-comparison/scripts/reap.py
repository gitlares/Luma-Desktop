"""Reap only detached private buses from our terminated PAM login."""

import os, signal, subprocess, sys, re
from pathlib import Path

for name in sys.argv[1:]:
    path = Path(name).resolve()
    assert path.parent == Path("runs").resolve()
    if not (path / "group").is_file():
        continue
    sid = (path / "session").read_text().strip()
    assert sid.isdigit()
    scope = (path / "group").read_text().strip().split("::")[1]
    assert scope == f"/user.slice/user-{os.getuid()}.slice/session-{sid}.scope"
    group = Path("/sys/fs/cgroup" + scope) / "cgroup.procs"
    if not group.exists():
        continue
    for pid in group.read_text().split():
        try:
            handle = os.pidfd_open(int(pid))
            p = Path("/proc") / pid
            if p.stat().st_uid != os.getuid() or (p / "comm").read_text().strip() != "dbus-daemon":
                continue
            if (p / "stat").read_text().rsplit(")", 1)[1].split()[1] != "1":
                continue
            env = subprocess.check_output(["sudo", "-n", "cat", str(p / "environ")])
            if ("HOME=" + str(path / "home")).encode() in env.split(b"\0"):
                signal.pidfd_send_signal(handle, signal.SIGTERM)
        except (FileNotFoundError, ProcessLookupError):
            pass
