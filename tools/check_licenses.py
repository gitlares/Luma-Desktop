"""Compare the locked Linux dependency inventory with the last reviewed set."""
import argparse
import difflib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
REPORT = ROOT / "docs/licenses/linux.tsv"


def inventory():
    rows = set()
    for name in ("experiments/compositor", "experiments/gpui", "apps/trazo", "crates/luma-pdf"):
        manifest = ROOT / name / "Cargo.toml"
        data = json.loads(subprocess.check_output([
            "cargo", "metadata", "--locked", "--offline", "--all-features",
            "--format-version", "1", "--filter-platform", "x86_64-unknown-linux-gnu",
            "--manifest-path", str(manifest),
        ]))
        for package in data["packages"]:
            if package["id"] in data["workspace_members"] or (
                package["name"] in {"luma-ui", "luma-app", "luma-pdf"} and package["source"] is None
                and Path(package["manifest_path"]) == ROOT / "crates" / package["name"] / "Cargo.toml"
            ):
                if package["license"] != "MIT":
                    raise ValueError("Expected MIT for the Luma packages")
                continue
            if not package["license"] or package["source"] != "registry+https://github.com/rust-lang/crates.io-index":
                raise ValueError(f"Manual source or license review required for {package['name']}")
            rows.add((package["name"], package["version"], package["license"]))
    return ["package\tversion\tlicense\n"] + ["\t".join(row) + "\n" for row in sorted(rows)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--print", action="store_true", dest="print_inventory",
                        help="print current metadata without approving the changes")
    args = parser.parse_args()
    current = inventory()
    if args.print_inventory:
        sys.stdout.writelines(current)
        return 0
    expected = REPORT.read_text().splitlines(keepends=True)
    if current != expected:
        sys.stderr.writelines(difflib.unified_diff(expected, current, "reviewed", "current"))
        print("Dependency review required. See THIRD_PARTY.md.", file=sys.stderr)
        return 1
    print(f"Matched {len(current)-1} Rust package versions for Linux x86-64.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
