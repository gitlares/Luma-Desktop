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
sys.path.insert(0, str(project.parents[1] / "tools"))
import build_gpui_lab as lab


def unpack(root, locked, name, expected="0.3.0"):
    (_, version, checksum), = [p for p in locked if p[0] == name]
    if version != expected:
        raise ValueError(f"Review the Vulkan trial for {name} {version}")
    package = f"{name}-{version}"
    archive = next(p for p in lab.cache.glob(f"*/{package}.crate")
                   if hashlib.sha256(p.read_bytes()).hexdigest() == checksum)
    with tarfile.open(archive) as source:
        source.extractall(root, filter="data")
    return root / package, (name, version, None)


def build(root, target):
    locked = lab.packages(project / "Cargo.lock")
    renderer, renderer_key = unpack(root, locked, lab.name)
    platform, platform_key = unpack(root, locked, "gpui_platform_linux")
    # Single-window process. One worker can block on PTY input. Leave up
    # to three others for fonts, images and clipboard work.
    lab.change(platform / "src/linux/dispatcher.rs",
               "i.get().max(MIN_THREADS)", "i.get().clamp(MIN_THREADS, 4)")
    # The terminal paints a solid background with 15 px rounded corners.
    # Leave an extra logical pixel for fractional scaling and antialiasing.
    lab.change(platform / "src/linux/wayland/window.rs",
               """    } else {
        state.surface.set_opaque_region(None);""",
               """    } else if state.app_id.as_deref() == Some("org.luma.Terminal")
        && area.size.width > 32 && area.size.height > 32
    {
        region.add(area.origin.x + 16, area.origin.y + 16,
                   area.size.width - 32, area.size.height - 32);
        state.surface.set_opaque_region(Some(&region));
    } else {
        state.surface.set_opaque_region(None);""")
    src = renderer / "src"
    lab.change(renderer / "Cargo.toml", '    "gles",\n', "")
    lab.change(src / "wgpu_context.rs",
               "wgpu::Backends::VULKAN | wgpu::Backends::GL", "wgpu::Backends::VULKAN")
    lab.change(src / "wgpu_renderer.rs", "let initial_capacity = (2 * 1024 * 1024)",
               "let initial_capacity = (256 * 1024)", 2)
    lab.change(src / "wgpu_atlas.rs", "DevicePixels(1024)", "DevicePixels(512)", 2)
    lab.lazy_faces(src / "cosmic_text_system.rs")
    # The stock allocator rounds hints up to 4 MiB per memory type. Start
    # with 1 MiB for uploads and 2 MiB for device-only data. Subsequent
    # blocks use normal sizing, with dedicated storage for large resources.
    allocator, allocator_key = unpack(root, locked, "gpu-allocator", "0.28.0")
    block = "allocation_sizes.get_memblock_size(is_host, self.active_general_blocks)"
    lab.change(allocator / "src/vulkan/mod.rs", f"let memblock_size = {block};",
               f"""let memblock_size = if self.active_general_blocks == 0 {{
            if is_host {{ 1 << 20 }} else {{ 2 << 20 }}
        }} else {{
            {block}
        }};""")
    lab.change(src / "wgpu_context.rs", "wgpu::MemoryHints::MemoryUsage",
               "wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: (4 << 20)..(4 << 20) }")

    app = root / "apps" / "terminal"
    app.mkdir(parents=True)
    (app / "src").symlink_to(project / "src", target_is_directory=True)
    (root / "crates").symlink_to(project.parents[1] / "crates", target_is_directory=True)
    shutil.copy(project / "Cargo.lock", app)
    (app / "Cargo.toml").write_text((project / "Cargo.toml").read_text()
        + f'\n[patch.crates-io]\n{lab.name} = {{ path = "../../{renderer.name}" }}\n'
        + f'gpu-allocator = {{ path = "../../{allocator.name}" }}\n'
        + f'gpui_platform_linux = {{ path = "../../{platform.name}" }}\n')
    subprocess.run(["cargo", "tree", "--offline"], cwd=app, check=True, stdout=subprocess.DEVNULL)
    if lab.packages(app / "Cargo.lock") - locked != {renderer_key, platform_key, allocator_key}:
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
