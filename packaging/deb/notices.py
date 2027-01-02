"""Collect the license and notice files of every locked crate from the local Cargo registry."""
import os
from pathlib import Path
import sys
import tomllib

cargo = Path(os.environ["CARGO_HOME"])
# The lock files also name crates for other systems. The inventories list those of Linux.
inventories = ("docs/licenses/linux.tsv", "apps/terminal/linux.tsv")
licenses = {}
for inventory in inventories:
    for line in Path(inventory).read_text().splitlines()[1:]:
        name, version, declared = line.split("\t")[:3]
        licenses[name, version] = declared
# Crates from Git live inside larger repositories, which hold some of the license files.
checkouts = {}
for manifest in (cargo / "git/checkouts").glob("**/Cargo.toml"):
    package = tomllib.loads(manifest.read_text()).get("package", {})
    checkouts[package.get("name")] = manifest.parent


def texts(folder):
    return sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(
        ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")))


missing = []
for name, version in sorted(licenses):
    source = next((cargo / "registry/src").glob(f"*/{name}-{version}"), None)
    files = []
    if source:
        files = texts(source)
    elif source := checkouts.get(name):
        repository = (cargo / "git/checkouts").joinpath(*source.relative_to(cargo / "git/checkouts").parts[:2])
        files = texts(source) + (texts(repository) if source != repository else [])
    else:
        sys.exit(f"{name} {version} is not in the local Cargo sources")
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
print(f"{len(licenses) - len(missing)} crates with notices, {len(missing)} described", file=sys.stderr)
