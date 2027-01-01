"""Build an isolated Vulkan Terminal without changing Cargo.lock or the registry."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

project = Path(__file__).resolve().parent
sys.path.insert(0, str(project.parents[2] / "tools"))
import build_gpui_lab as lab


def build(root, target):
    locked = lab.packages(project / "Cargo.lock")
    (_, version, checksum), = [p for p in locked if p[0] == lab.name]
    if version != "0.3.0":
        raise ValueError("Review the renderer trial for this GPUI version")
    package = f"{lab.name}-{version}"
    archive = next(p for p in lab.cache.glob(f"*/{package}.crate")
                   if hashlib.sha256(p.read_bytes()).hexdigest() == checksum)
    with tarfile.open(archive) as source:
        source.extractall(root, filter="data")
    renderer = root / package
    src = renderer / "src"
    lab.change(renderer / "Cargo.toml", '    "gles",\n', "")
    lab.change(src / "wgpu_context.rs",
               "wgpu::Backends::VULKAN | wgpu::Backends::GL", "wgpu::Backends::VULKAN")
    lab.change(src / "wgpu_renderer.rs", "let initial_capacity = (2 * 1024 * 1024)",
               "let initial_capacity = (256 * 1024)", 2)
    lab.change(src / "wgpu_atlas.rs", "DevicePixels(1024)", "DevicePixels(512)", 2)
    lab.lazy_faces(src / "cosmic_text_system.rs")
    # Change allocation granularity only. Larger textures still get dedicated blocks.
    lab.change(src / "wgpu_context.rs", "wgpu::MemoryHints::MemoryUsage",
               "wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: (4 << 20)..(8 << 20) }")

    app = root / "terminal"
    app.mkdir()
    (app / "src").symlink_to(project / "src", target_is_directory=True)
    (root / "src").symlink_to(project.parent / "src", target_is_directory=True)
    shutil.copy(project / "Cargo.lock", app)
    (app / "Cargo.toml").write_text((project / "Cargo.toml").read_text()
        + f'\n[patch.crates-io]\n{lab.name} = {{ path = "../{package}" }}\n')
    subprocess.run(["cargo", "tree", "--offline"], cwd=app, check=True, stdout=subprocess.DEVNULL)
    if lab.packages(app / "Cargo.lock") - locked != {(lab.name, version, None)}:
        raise ValueError("Unexpected dependency change")
    for command in ("test", "build"):
        subprocess.run(["cargo", command, "--offline", "--locked", "-j4",
                        "--profile", "compact", "--target-dir", str(target)], cwd=app, check=True)


if __name__ == "__main__":
    target = Path(os.environ.get("CARGO_TARGET_DIR", project / "target" / "lab")).resolve()
    target.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target) as tmp:
        build(Path(tmp), target)
    print(target / "compact" / "luma-terminal")
