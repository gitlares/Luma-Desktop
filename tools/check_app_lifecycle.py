"""Deterministic checks for Linux builders with the locked sources available."""
from pathlib import Path
import subprocess
import tomllib

root = Path(__file__).resolve().parents[1]
apps = ["apps/trazo", "apps/calculator", "apps/terminal", "experiments/gpui"]
components = ["gpui", "gpui_platform", "gpui_platform_linux", "gpui_renderer_wgpu"]
reference = None
for app in apps:
    work = root / app
    packages = tomllib.loads((work / "Cargo.lock").read_text())["package"]
    versions = {key: [(p["version"], p.get("checksum")) for p in packages if p["name"] == key]
                for key in components}
    if any(len(values) != 1 for values in versions.values()):
        raise SystemExit(f"{app} has missing or duplicated GPUI components")
    if reference is None:
        reference = versions
    if versions != reference:
        raise SystemExit(f"{app} has a different GPUI stack")
    manifest = tomllib.loads((work / "Cargo.toml").read_text())
    if not {"luma-ui", "luma-app"}.issubset(manifest["dependencies"]):
        raise SystemExit(f"Review the application boundary of {app}")

if __name__ == "__main__":
    for app in apps + ["crates/luma-app"]:
        subprocess.run(["cargo", "test", "--offline", "--locked", "-j4"], cwd=root / app, check=True)
