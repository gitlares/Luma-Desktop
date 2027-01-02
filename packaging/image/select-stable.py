"""Select the newest matched pair from an authenticated flat APT index."""
from pathlib import Path
from hashlib import file_digest
from subprocess import check_output, run

packages = {}
for entry in Path("Packages").read_text().strip().split("\n\n"):
    fields = dict(line.split(": ", 1) for line in entry.splitlines()
                  if not line.startswith(" ") and ": " in line)
    packages[fields["Package"], fields["Version"]] = fields

latest = "0"
for package, version in packages:
    if package == "luma-desktop" and run(["dpkg", "--compare-versions", version, "gt", latest]).returncode == 0:
        latest = version

Path("repo").mkdir()
for name, arch in (("luma-desktop", "amd64"), ("luma-os", "all")):
    item = packages[name, latest]
    path = Path(Path(item["Filename"]).name)
    with path.open("rb") as source:
        if file_digest(source, "sha256").hexdigest() != item["SHA256"]:
            raise SystemExit(f"Digest mismatch for {path}")
    for field, expected in (("Package", name), ("Version", latest), ("Architecture", arch)):
        if check_output(["dpkg-deb", "-f", path, field], text=True).strip() != expected:
            raise SystemExit(f"Unexpected {field} in {path}")
    path.rename(Path("repo") / f"{name}_{latest}_{arch}.deb")
