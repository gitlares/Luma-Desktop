"""Run the Ubuntu check with fake package tools and a disposable rollback store."""
from pathlib import Path
from tempfile import TemporaryDirectory
import shutil
import subprocess


def check():
    with TemporaryDirectory() as sandbox:
        root = Path(sandbox)
        script = (Path(__file__).parent / "os/files/usr/bin/luma-update").read_text()
        for real, fake in [
            ("/var/lib/luma", "state"),
            ("/run/luma-update.lock", "lock"),
            ("/proc/cmdline", "cmdline"),
            ("/etc/apt/sources.list.d/luma.sources", "source"),
        ]:
            script = script.replace(real, str(root / fake))
        tools = {
            "id": "echo 0", "flock": ":", "blkid": "exit 1",
            "dpkg-query": "echo 1", "dpkg-deb": "exit 1",
            "dpkg": 'test "$1" = --compare-versions && test "$2" -gt "$4"',
            "apt-get": 'test "${!#}" = update && test "$MODE" != offline',
            "apt-cache": 'echo "  Candidate: $VERSION"',
        }
        for name, body in tools.items():
            path = root / name
            path.write_text(f'#!/bin/bash\necho "{name} $*" >> "$LOG"\n{body}\n')
            path.chmod(0o700)
        for name in ["mkdir", "mv", "rm", "grep", "sed"]:
            (root / name).symlink_to(shutil.which(name))
        pending = root / "state/packages/new"
        pending.mkdir(parents=True)
        marker = root / "state/update-available"
        log = root / "trace"
        for mode, version, expected in [
            ("installed", "2", "2"), ("offline", "2", "2"),
            ("installed", "1", None), ("volatile", "2", None),
        ]:
            (root / "cmdline").write_text("boot=casper" if mode == "volatile" else "")
            log.write_text("")
            result = subprocess.run(
                ["/bin/bash", "-s", "--", "--check"], input=script, text=True, cwd=root,
                env=dict(PATH=sandbox, LOG=str(log), MODE=mode, VERSION=version),
            )
            assert result.returncode == int(mode == "offline")
            assert (marker.read_text().strip() if marker.exists() else None) == expected
            assert pending.is_dir() and not marker.with_suffix(".tmp").exists()
            assert "dpkg --configure" not in log.read_text()
            assert ("apt-get " in log.read_text()) == (mode != "volatile")


if __name__ == "__main__":
    check()
