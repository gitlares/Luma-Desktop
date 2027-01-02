"""Check resolved native client boundaries on Linux. Requires primed Cargo caches."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
UI = ROOT / "crates/luma-ui/Cargo.toml"
APP = ROOT / "crates/luma-app/Cargo.toml"
STACK = ("gpui", "gpui_platform", "gpui_platform_linux", "gpui_renderer_wgpu")
SHELL = ROOT / "experiments/gpui/Cargo.toml"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


def require(condition, reason):
    if not condition:
        raise SystemExit(reason)


def inspect(data, manifest):
    packages = {pkg["id"]: pkg for pkg in data["packages"]}
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    root = data["resolve"]["root"]
    name = packages[root]["name"]
    require(Path(packages[root]["manifest_path"]).resolve() == manifest.resolve(),
            f"Unexpected Cargo root for {manifest}")

    def direct(key, normal=True):
        return {edge["pkg"] for edge in nodes[key]["deps"]
                if not normal or any(d["kind"] is None for d in edge["dep_kinds"])}

    def walk(normal):
        seen = {root}
        todo = [root]
        while todo:
            key = todo.pop()
            for child in direct(key, normal) - seen:
                seen.add(child)
                todo.append(child)
                yield child

    # Include local build and test edges, even for CLI tools. Ignore unrelated
    # workspace members. Only normal edges count toward the runtime inventory.
    for key in walk(normal=False):
        package = packages[key]
        if package["source"] is None:
            path = Path(package["manifest_path"]).resolve()
            require(not path.is_relative_to(ROOT / "apps") and
                    not path.is_relative_to(ROOT / "experiments"),
                    f"{name} imports another application or experiment via {package['name']}")

    versions = {}
    for key in walk(normal=True):
        versions.setdefault(packages[key]["name"], set()).add(key)
    if "gpui" not in versions:
        require(manifest != SHELL and not list(manifest.parent.glob("*.desktop")),
                f"{name} lost GPUI. Review the toolkit exception for this desktop client")
        return None

    clients = {Path(packages[k]["manifest_path"]).resolve(): k for k in direct(root)}
    for path in (UI, APP):
        require(path in clients, f"{name} must depend on the local {path.parent.name} crate")
    ui = clients[UI]
    require({d["name"] for d in packages[ui]["dependencies"]} == {"gpui"},
            "Review additional luma-ui dependencies, including optional features")

    # A patch may retain the version number and even be shared by both roots.
    # Check origin as well as identity, including the Linux backend and renderer.
    pins = {}
    for crate in STACK:
        ids = versions.get(crate, set())
        require(len(ids) == 1, f"{name} needs one resolved {crate}, got {ids}")
        key = next(iter(ids))
        require(packages[key]["source"] == CRATES_IO,
                f"{name} overrides {crate}. Keep patched toolkits in an isolated build")
        pins[crate] = key
    require(pins["gpui"] in direct(ui), "UI toolkit mismatch")
    require("wayland" in nodes[pins["gpui_platform"]]["features"], f"{name} lacks Wayland")
    print(name, sum(map(len, versions.values())), "normal dependencies,",
          sum(len(ids) > 1 for ids in versions.values()), "multi-version names")
    return pins


def resolve(manifest, all_features):
    print(manifest.relative_to(ROOT), "all features" if all_features else "default", flush=True)
    data = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--filter-platform", "x86_64-unknown-linux-gnu",
        *(["--all-features"] if all_features else []),
        "--manifest-path", str(manifest),
    ]))
    return inspect(data, manifest)


def check(manifest, expected=None):
    default = resolve(manifest, False)
    complete = resolve(manifest, True)
    require(complete == default, f"Optional features change the toolkit in {manifest}")
    if complete is None:
        print("No GPUI runtime. Review CLI or toolkit exception", manifest.parent.name)
    elif expected is not None:
        require(expected == complete, f"GPUI source/version drift in {manifest.parent.name}")
    return complete


def check_clients():
    expected = check(SHELL)
    clients = [SHELL.parent]
    for path in sorted((ROOT / "apps").glob("*/Cargo.toml")):
        if check(path, expected) is not None:
            clients.append(path.parent)
    return clients


if __name__ == "__main__":
    check_clients()
