# Reusing native applications in Debian builds

Run `./packaging/build-deb.sh` as usual. The script passes the exact amd64 builder image ID to the same container it runs. Terminal, Calculator and Trazo each keep one small verification record next to the compact binary in their own target volume. No installed service, additional runtime dependency or remote cache is involved. Use trusted local volumes and run one packaging job at a time, as the staging volume is shared.

The first build fetches locked dependencies and runs the compact build through `tools/build_gpui_lab.py` for the Wayland keyboard fix. Trazo also tracks crates/luma-pdf. Later builds compare the contents of the application, `crates/luma-app` and `crates/luma-ui`, including both manifests and the application lockfile. They also check the builder image, build helper, Cargo configuration and compiler flags, then verify the executable's SHA-256. Checkout times, version labels, unrelated apps, the compositor, and separately installed top-level icons and launchers do not invalidate an application. Each package still receives the current desktop entries and icons. The compositor and GPUI shell keep their existing build paths.

If a recorded input changes or a binary is missing or damaged, the helper invalidates the three local packages in that application's target directory before calling Cargo. This handles restored files with old timestamps and preserves third-party dependency builds. A failed build cannot publish a new record. Without a builder image ID the helper always delegates to Cargo. The existing manual staging-only mode bypasses builds entirely and should never be used to validate cache hits.

## Maintaining the build

- Register a new app in the shell's application list and give it its own target volume. The same list drives compilation, installation and the shared library scan.
- The current applications depend on two local crates. Extend the input set before adding another local crate, a build script that reads external data, embedded top-level artwork or a new build environment override.
- Run `python3 packaging/test-app-cache.py` with Python 3.11+ and Rust supporting edition 2024. It builds three tiny offline Rust apps in a disposable directory. It verifies per-app and shared changes, backdated source, damaged and missing executables, changed lockfiles and builder IDs, and failed compilation followed by recovery.

## Local application-stage measurements

Source revision `c894b5e`, Ubuntu 26.04 amd64 builder on macOS, Rust 1.101.0, compact profile, four Cargo jobs, warm dependency volumes. Each reuse sample ran against an extracted source tree with fresh timestamps. Times span the build command inside the container and exclude startup, the compositor, shell, packaging and compression.

| Application | Compile (s) | Three verified hits (s) | Median hit (s) |
| --- | ---: | --- | ---: |
| Calculator | 127.85 | 0.303, 0.275, 0.294 | 0.294 |
| Terminal | 158.52 | 0.494, 0.385, 0.405 | 0.405 |

Calculator used the original Cargo command as its baseline. Terminal used the first run through the helper, which invoked that same Cargo command and recorded the result. Each compile rebuilt the local UI crate and application. Both executables matched their compiled SHA-256 after reuse and matched the prior desktop package. These are individual incremental build measurements. A complete cold build still needs to compile every missing binary.
