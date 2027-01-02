"""Review the isolated Terminal graph, including upstream git sources."""
import json
from pathlib import Path
import subprocess
import sys

here = Path(__file__).resolve().parent
packages = json.loads(subprocess.check_output([
    "cargo", "metadata", "--offline", "--locked", "--all-features",
    "--format-version", "1", "--filter-platform", "x86_64-unknown-linux-gnu",
], cwd=here))["packages"]
rows = []
for package in packages:
    source = package["source"]
    if source is None:
        if package["name"] not in {"luma-terminal", "luma-ui", "luma-app"} or package["license"] != "MIT":
            raise SystemExit("Review local package")
        continue
    if not package["license"]:
        raise SystemExit(f"Missing license for {package['name']}")
    if source == "registry+https://github.com/rust-lang/crates.io-index":
        source = "crates.io"
    rows.append((package["name"], package["version"], package["license"], source))
report = "package\tversion\tlicense\tsource\n" + "".join("\t".join(row) + "\n" for row in sorted(rows))
if sys.argv[1:] == ["--print"]:
    print(report, end="")
elif (here / "linux.tsv").read_text() != report:
    raise SystemExit("Review changes with python3 review.py --print")
else:
    print(f"Matched {len(rows)} external Terminal entries.")
