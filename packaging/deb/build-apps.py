"""Reuse a verified compact binary across fresh worktrees in the Ubuntu builder."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

PROFILE = "compact"
BUILD = ["cargo", "build", "--locked", "--profile", PROFILE, "-j4"]


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def inputs(app, image):
    # The immutable builder selects the CPU architecture, compiler and system libraries.
    key = hashlib.sha256(image.encode())
    key.update(digest(Path(__file__)).encode())
    for name in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET"):
        key.update(repr((name, os.getenv(name))).encode())
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    files = [home / "config", home / "config.toml", Path("rust-toolchain.toml"),
             Path("rust-toolchain"), Path(".cargo/config"), Path(".cargo/config.toml")]
    for root in (app, Path("crates/luma-ui")):
        for folder, dirs, names in os.walk(root):
            dirs[:] = [d for d in dirs if d not in ("target", ".git")]
            for name in names:
                # The package installs launchers and application icons separately.
                if Path(folder) == root and name.endswith((".md", ".desktop", ".svg")):
                    continue
                files.append(Path(folder) / name)
    for path in sorted(files):
        if path.is_file():
            key.update(os.fsencode(path) + b"\0" + digest(path).encode())
    return key.hexdigest()


def build(name):
    app = Path("apps") / name
    binary = app / "target" / PROFILE / f"luma-{name}"
    stamp = binary.with_suffix(".sha256")
    image = os.environ.get("LUMA_BUILD_IMAGE")
    command = [*BUILD, "--manifest-path", str(app / "Cargo.toml")]
    if not image:
        subprocess.run(command, check=True)
        return
    key = inputs(app, image)
    if stamp.is_file() and binary.is_file():
        if stamp.read_bytes() == f"{key} {digest(binary)}".encode():
            print(f"Reusing verified {binary.name}", flush=True)
            return
    if stamp.exists():
        # A restored source tree can be older than the binary. Invalidate only
        # local crates. Leave Cargo's third-party dependencies in place.
        subprocess.run(["cargo", "clean", "--locked", "--profile", PROFILE,
                        "--manifest-path", str(app / "Cargo.toml"),
                        "-p", binary.name, "-p", "luma-ui"], check=True)
        stamp.unlink(missing_ok=True)
    subprocess.run(command, check=True)
    if inputs(app, image) != key:
        raise RuntimeError(f"{name} inputs changed during compilation")
    with tempfile.NamedTemporaryFile(dir=stamp.parent, delete=False) as tmp:
        tmp.write(f"{key} {digest(binary)}".encode())
    os.replace(tmp.name, stamp)


if __name__ == "__main__":
    for app_name in sys.argv[1:]:
        build(app_name)
