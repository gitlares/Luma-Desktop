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
# The lock files also name crates for other systems. The inventory lists those of Linux.
inventory = [line.split("\t") for line in Path("docs/licenses/linux.tsv").read_text().splitlines()[1:]]
licenses = {(name, version): declared for name, version, declared in inventory}
packages &= licenses.keys()
missing = []
for name, version in sorted(packages):
    source = next(registry.glob(f"*/{name}-{version}"), None)
    if not source:
        sys.exit(f"{name} {version} is not in the local registry")
    files = sorted(f for f in source.iterdir() if f.is_file() and f.name.upper().startswith(
        ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")))
    if not files:
        missing.append((name, version, source))
    for file in files:
        print(f"===== {name} {version}: {file.name}\n{file.read_text(errors='replace')}")
print("===== Crates published without a license file, with the terms and authors they declare.")
for name, version, source in missing:
    package = tomllib.loads((source / "Cargo.toml").read_text())["package"]
    authors = ", ".join(package.get("authors", [])) or "the project's contributors"
    print(f"{name} {version}\n  License: {licenses[name, version]}\n  Copyright: {authors}"
          f"\n  Source: {package.get('repository', f'https://crates.io/crates/{name}/{version}')}")
# Luma uses each of them under one of these two licenses.
for title, path in (("MIT", "packaging/deb/MIT.txt"), ("Apache-2.0", "/usr/share/common-licenses/Apache-2.0")):
    print(f"===== {title}\n{Path(path).read_text()}")
print("===== option-ext is under MPL-2.0 and unmodified. Source: https://crates.io/crates/option-ext/0.2.0")
print(f"{len(packages) - len(missing)} crates with notices, {len(missing)} described", file=sys.stderr)
