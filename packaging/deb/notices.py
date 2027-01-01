"""Collect the license and notice files of every locked crate from the local Cargo registry."""
import os
from pathlib import Path
import sys
import tomllib

registry = Path(os.environ["CARGO_HOME"]) / "registry/src"
packages = set()
for project in ("compositor", "gpui"):
    lock = tomllib.loads(Path(f"experiments/{project}/Cargo.lock").read_text())
    packages |= {(p["name"], p["version"]) for p in lock["package"] if "source" in p}
missing = []
for name, version in sorted(packages):
    source = next(registry.glob(f"*/{name}-{version}"), None)
    files = sorted(f for f in source.iterdir() if f.is_file() and f.name.upper().startswith(
        ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE"))) if source else []
    if not files:
        missing.append(f"{name} {version}")
    for file in files:
        print(f"===== {name} {version}: {file.name}\n{file.read_text(errors='replace')}")
print("===== No license file in the crate. See linux.tsv for the declared license.")
print("\n".join(missing))
print(f"{len(packages) - len(missing)} crates with notices, {len(missing)} without", file=sys.stderr)
