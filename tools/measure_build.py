"""Report locked Linux release dependency graphs and binary sizes, without building."""
from collections import defaultdict
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
target = "x86_64-unknown-linux-gnu"


def packages(crate, flags, edges):
    lines = subprocess.check_output([
        "cargo", "tree", "--locked", "--offline", "--target", target,
        "--prefix", "none", "--format", "{p}", "--edges", edges,
        *flags,
    ], cwd=crate, text=True)
    return {(parts[0], parts[1]) for line in lines.splitlines()
            if len(parts := line.split()) >= 2 and parts[1].startswith("v")
            and not parts[0].startswith("luma-")}


def report(name, graph):
    versions = defaultdict(set)
    for package, version in graph:
        versions[package].add(version)
    repeated = sorted(k for k, v in versions.items() if len(v) > 1)
    print(f"{name} | {len(graph)} package versions | {len(repeated)} names with multiple versions")
    print("  " + ", ".join(repeated))


combined = set()
for name, flags in [("compositor", ["--features", "monitor"]), ("gpui", [])]:
    crate = ROOT / "experiments" / name
    path = crate / "target" / "release" / ("luma-" + name)
    normal = packages(crate, flags, "normal,no-proc-macro")
    combined.update(normal)
    report(name, normal)
    build = packages(crate, flags, "normal,build")
    print(f"  {len(build - normal)} additional build/proc-macro package versions")
    if path.is_file():
        print(f"  {path.name} release binary on disk {path.stat().st_size/2**20:.2f} MiB")
report("union", combined)
print("Graph reachability does not measure linked code, dynamic libraries or resident memory.")
