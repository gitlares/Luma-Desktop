"""Retain only a small whitelist of mapping classes. Never store a memory dump or full path."""

from pathlib import Path
from collections import Counter
import re, subprocess


def maps(pid):
    totals = Counter()
    bucket = "anonymous"
    data = subprocess.check_output(["sudo", "-n", "cat", f"/proc/{int(pid)}/smaps"], text=True)
    for line in data.splitlines():
        if re.match(r"^[0-9a-f]+-[0-9a-f]+ ", line):
            fields = line.split(None, 5)
            path = fields[5] if len(fields) > 5 else ""
            name = Path(path).name
            bucket = "other file"
            if not path or path.startswith("["):
                bucket = "anonymous"
            elif name.startswith(("probe-", "copy-", "feather-", "luma-")):
                bucket = "executable"
            elif "/fonts/" in path or "fontconfig" in path:
                bucket = "fonts"
            elif name.startswith(
                ("libLLVM", "libvulkan", "libgallium", "libEGL", "libGL", "libdrm")
            ):
                bucket = "driver"
            elif ".so" in name:
                bucket = "other libraries"
            elif "/dev/" in path or "memfd" in path:
                bucket = "devices and shared"
        elif line.startswith("Pss:"):
            totals[bucket] += int(line.split()[1])
    return dict(totals)
