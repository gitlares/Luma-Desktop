"""Exercise the packaging helper with small, offline Cargo projects and real builds."""
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HELPER = Path(__file__).resolve().parent / "deb/build-apps.py"
APPS = ("calculator", "terminal", "trazo")


def crate(root, name, source, extra=""):
    (root / "src").mkdir(parents=True)
    (root / "Cargo.toml").write_text(
        f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n{extra}'
    )
    (root / "src" / ("lib.rs" if name in {"luma-ui", "luma-app", "luma-pdf"} else "main.rs")).write_text(source)


def check(root):
    env = dict(os.environ, LUMA_BUILD_IMAGE="builder-a", CARGO_NET_OFFLINE="true")
    env.pop("CARGO_TARGET_DIR", None)
    builder = root / "tools/build_gpui_lab.py"
    builder.parent.mkdir()
    builder.write_text("""import os, subprocess, sys
subprocess.run(["cargo", "build", "--locked", "--offline", "--profile", os.environ["LUMA_PROFILE"],
                "--manifest-path", sys.argv[1] + "/Cargo.toml"], check=True)
""")
    lifecycle = root / "crates/luma-app"
    crate(lifecycle, "luma-app", "")
    ui = root / "crates/luma-ui"
    crate(ui, "luma-ui", 'pub const THEME: &str = "blue";')
    pdf = root / "crates/luma-pdf"
    crate(pdf, "luma-pdf", "")
    for name in APPS:
        app = root / "apps" / name
        crate(app, f"luma-{name}", 'fn main(){println!("{}", luma_ui::THEME);}', """
[dependencies]
luma-app = { path = "../../crates/luma-app" }
luma-ui = { path = "../../crates/luma-ui" }
[profile.compact]
inherits = "release"
[workspace]
""")
        if name == "trazo":
            with (app / "Cargo.toml").open("a") as manifest:
                manifest.write('\n[dependencies.luma-pdf]\npath = "../../crates/luma-pdf"\n')
        subprocess.run(["cargo", "generate-lockfile"], cwd=app, env=env, check=True)

    def build(*misses, fails=False):
        result = subprocess.run([sys.executable, HELPER, *APPS], cwd=root, env=env,
                                text=True, capture_output=True)
        assert bool(result.returncode) == fails, result.stderr
        if not fails:
            for name in APPS:
                reused = f"Reusing verified luma-{name}" in result.stdout
                assert reused == (name not in misses), (name, result.stdout, result.stderr)

    build(*APPS)
    (pdf / "src/lib.rs").write_text("pub struct Document;")
    build("trazo")
    calc = root / "apps/calculator"
    exe = calc / "target/compact/luma-calculator"
    source = calc / "src/main.rs"
    source.touch()
    (calc / "icon.svg").write_text("<svg/>")
    build()
    source.write_text('fn main(){println!("calc {}", luma_ui::THEME);}')
    os.utime(source, (1, 1))
    build("calculator")
    assert subprocess.check_output([exe]) == b"calc blue\n"
    (ui / "src/lib.rs").write_text('pub const THEME: &str = "green";')
    build(*APPS)
    assert subprocess.check_output([exe]) == b"calc green\n"
    (lifecycle / "src/lib.rs").write_text("pub struct Session;")
    build(*APPS)
    builder.write_text(builder.read_text() + "# Updated keyboard patch")
    build(*APPS)
    build()
    exe.write_bytes(b"damaged")
    build("calculator")
    assert subprocess.check_output([exe]) == b"calc green\n"
    exe.unlink()
    build("calculator")
    lock = calc / "Cargo.lock"
    lock.write_text(lock.read_text() + "\n")
    build("calculator")
    env["LUMA_BUILD_IMAGE"] = "builder-b"
    build(*APPS)
    source.write_text("compile_error!(\"invalid\");")
    build(fails=True)
    assert not exe.with_suffix(".sha256").exists()
    source.write_text("fn main() {}")
    build("calculator")
    build()
    print("PASS app reuse, old timestamps, shared crates, keyboard builder, damage, deletion, lockfile, image and failure")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        check(Path(tmp))
