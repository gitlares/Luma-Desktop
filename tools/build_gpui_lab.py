"""Build the shell or a native app from verified GPUI archives in a private tree."""
import hashlib
import os
from pathlib import Path
import shutil
import sys
import subprocess
import tarfile
import tempfile
import tomllib

project = Path(__file__).resolve().parents[1] / "experiments/gpui"
target = project / "target"
cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
name = "gpui_renderer_wgpu"


def packages(lock):
    return {(p["name"], p["version"], p.get("checksum"))
            for p in tomllib.loads(lock.read_text())["package"]}


def change(path, old, new, count=1):
    text = path.read_text()
    if text.count(old) != count:
        raise ValueError(f"Review upstream change in {path.name}")
    notice = "#" if path.suffix == ".toml" else "//"
    path.write_text(f"{notice} Modified for Luma by tools/build_gpui_lab.py.\n"
                    + text.replace(old, new))


def lazy_faces(path):
    """Try an unambiguous normal face before GPUI loads every style in the family."""
    change(path, "        let candidates = if let Some(font_ids)", """
        // Luma lab. Leave user fallback chains, slanted and ambiguous faces
        // to the original matcher. Never cache a subset as a whole family.
        if font.fallbacks.is_none() && font.style == gpui::FontStyle::Normal {
            let exact = {
                let mut faces = state.font_system.db().faces().filter(|face| {
                    face.style == cosmic_text::Style::Normal
                        && face.stretch == cosmic_text::Stretch::Normal
                        && f32::from(face.weight.0) == font.weight.0
                        && face.families.iter().any(|family| family.0 == font.family.as_ref())
                });
                faces.next().map(|f| f.id).filter(|_| faces.next().is_none())
            };
            if let Some(id) = exact {
                if let std::result::Result::Ok(ids) = state.load_family(&font.family, &font.features, None, Some(id)) {
                    if let Some(&font_id) = ids.first() {
                        return Ok(font_id);
                    }
                }
            }
        }
        let candidates = if let Some(font_ids)""")
    change(path, "font.fallbacks.as_ref())?;", "font.fallbacks.as_ref(), None)?;")
    change(path, "load_family(fallback_name, features, None)?",
           "load_family(fallback_name, features, None, None)?")
    change(path, "        fallbacks: Option<&FontFallbacks>,",
           "        fallbacks: Option<&FontFallbacks>,\n        exact: Option<cosmic_text::fontdb::ID>,")
    change(path, "            .filter(|face| face.families.iter()",
           "            .filter(|face| exact.is_none_or(|id| id == face.id))\n"
           "            .filter(|face| face.families.iter()")


def unpack(root, locked, name):
    (_, version, digest), = [p for p in locked if p[0] == name]
    if version != "0.3.0":
        raise ValueError("Review the patch against the new GPUI version")
    package = f"{name}-{version}"
    archive = next(p for p in cache.glob(f"*/{package}.crate")
                   if hashlib.sha256(p.read_bytes()).hexdigest() == digest)
    with tarfile.open(archive) as source:
        source.extractall(root, filter="data")
    return root / package


def wayland(root, locked):
    platform = unpack(root, locked, "gpui_platform_linux")
    client = platform / "src/linux/wayland/client.rs"
    # An unconfigured virtual seat can send modifiers before its first keymap.
    change(client, "let keymap_state = state.keymap_state.as_mut().unwrap();",
           "let Some(keymap_state) = state.keymap_state.as_mut() else { return };", 2)
    change(client, "let keymap_state = state.keymap_state.as_ref().unwrap();",
           "let Some(keymap_state) = state.keymap_state.as_ref() else { return };")
    change(client, '.expect("Failed to create keymap")\n                };',
           '};\n                let Some(keymap) = keymap else { state.keymap_state = None; return };')
    return platform


def build(root, project=project, target=target, profile="compact", tune=True):
    locked = packages(project / "Cargo.lock")
    patches = {"gpui_platform_linux": wayland(root, locked)}
    shell = project.name == "gpui"
    if tune or shell:
        renderer = unpack(root, locked, name)
        patches[name] = renderer
        tune_renderer(renderer, shell)
    for directory in ["src", "locales", "tests"]:
        if (project / directory).is_dir():
            (root / directory).symlink_to(project / directory, target_is_directory=True)
    shutil.copy(project / "Cargo.lock", root)
    manifest = (project / "Cargo.toml").read_text()
    crates = project.parents[1] / "crates"
    (root / "Cargo.toml").write_text(manifest.replace('../../crates/', str(crates) + '/')
        + '\n[patch.crates-io]\n' + ''.join(f'{key} = {{ path = "{path.name}" }}\n'
                                              for key, path in patches.items()))
    subprocess.run(["cargo", "tree", "--offline"], cwd=root, stdout=subprocess.DEVNULL, check=True)
    added = packages(root / "Cargo.lock") - locked
    if added != {(key, "0.3.0", None) for key in patches}:
        raise ValueError(f"Unexpected packages in build: {added}")
    features = ["--features", "notifications"] if shell and os.getenv("LUMA_NOTIFICATIONS") == "1" else []
    subprocess.run(["cargo", "build", *features, "--profile", profile, "--offline", "--locked",
                    "-j4", "--target-dir", str(target)], cwd=root, check=True)
    if shell:
        shutil.copy2(target / "compact/luma-gpui", target / "luma-gpui-vulkan")


def tune_renderer(renderer, shell):
    if shell:
        change(renderer / "Cargo.toml", '    "gles",\n', "")
        change(renderer / "src/wgpu_context.rs",
           "wgpu::Backends::VULKAN | wgpu::Backends::GL", "wgpu::Backends::VULKAN")
    # Preserve GPUI's automatic growth, dedicated textures, sampling and color formats.
    change(renderer / "src/wgpu_renderer.rs",
           "let initial_capacity = (2 * 1024 * 1024)", "let initial_capacity = (256 * 1024)", 2)
    change(renderer / "src/wgpu_atlas.rs", "DevicePixels(1024)", "DevicePixels(512)", 2)
    if os.environ.get("LUMA_LAZY_FONTS") == "1":
        lazy_faces(renderer / "src/cosmic_text_system.rs")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        project = Path(sys.argv[1]).resolve()
        target = Path(os.getenv("CARGO_TARGET_DIR", project / "target"))
    target.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=target) as directory:
        build(Path(directory), project, target, os.getenv("LUMA_PROFILE", "compact"),
              os.getenv("LUMA_TUNE") == "1")
