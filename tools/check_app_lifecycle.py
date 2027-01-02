"""Deterministic checks for Linux builders with the locked sources available."""
import subprocess
import tomllib


from check_ui import ROOT, STACK, check_clients


def check_locks(clients):
    reference = None
    for work in clients:
        packages = tomllib.loads((work / "Cargo.lock").read_text())["package"]
        versions = {key: [(p["version"], p.get("checksum")) for p in packages if p["name"] == key]
                    for key in STACK}
        if any(len(values) != 1 for values in versions.values()):
            raise SystemExit(f"{work} has missing or duplicated GPUI components")
        if reference is None:
            reference = versions
        if versions != reference:
            raise SystemExit(f"{work} has a different GPUI stack")


if __name__ == "__main__":
    clients = check_clients()
    check_locks(clients)
    for work in clients + [ROOT / "crates/luma-app"]:
        subprocess.run(["cargo", "test", "--offline", "--locked", "-j4"], cwd=work, check=True)
