# Reference machine and builds

Physical tests began on 1 January 2027, local time in Magnolia. The upstream checkouts are [Feather](https://github.com/Zumka1991/feather-de/tree/6b5f6d291046f0c5006c6f3fc20bfce24442a67c) and [Luma](https://github.com/gitlares/Luma-Desktop). The Luma snapshot includes local platform work. Fetching the public main branch may produce different code. Use the pinned local object.

| Property | Luma | Feather |
|---|---|---|
| Source branch | chatgpt/dock-ui-platform | master |
| Commit | `858d456b41bce2b61cf48a9c4ed2011eeab27653` | `6b5f6d291046f0c5006c6f3fc20bfce24442a67c` |
| Commit date | 2027-01-01 18:49:24 −06 | 2026-11-27 01:41:07 +07 |
| Versions | 0.1.0 lab, Smithay 0.7.1, GPUI 0.3.0 | 0.26.9, Smithay 0.7.0, tiny-skia 0.12.0 |
| Licensing | MIT for original code | GPL-3.0-or-later for the desktop |
| Compositor build | release with monitor | release, locked workspace |
| Clients | compact, notifications on panel | release, locked workspace |
| Build options | default release for server. Compact uses size optimization, thin LTO, eight codegen units and stripped symbols. Terminal also overrides individual packages. | optimization level 3, thin LTO, one codegen unit, stripped symbols |
| Source changes | none, including the compositor and GPUI crates | none, empty tracked diff |

Both use native x86_64 GNU/Linux Rust 1.101.0 (4fe83d837), no target-cpu override, no injected allocator and at most four Cargo jobs. Feather calls mallopt inside its own process. Standard profiles preserve each application's choices. Independent probes isolate the toolkit question under the same compact profile. Profile sensitivity uses the same tiny-skia source with Feather's release settings. The optional row cache belongs exclusively to the lab.

Ubuntu 26.04.1 LTS, Linux 7.0.0-56-generic, Mesa 26.2.4-1ubuntu1~26.04.1, Ryzen 5 5500 with 12 logical CPUs, 7,913,860 KiB MemTotal and AMD Radeon RX 6500 XT (PCI 1002:743f). Card1, renderD128 and one connected HDMI-A-1. Display timing is 174.5 MHz divided by 2080 and 1119 pixels, or 74.9725 Hz. The monitor advertises no modes above 1920 × 1080. CPU governor and energy performance preference both reported performance. Luma logged RADV NAVI24 with software emulation false. Feather logged radeonsi on navi24. Both used EGL and Mesa Gallium on the KMS path. The lab compositor's optional Vulkan experiment stayed off. No X11 desktop session was started.

## Build cost and licensing boundaries

The Feather workspace build took 257.32 s wall time. The Luma compositor took 5.74 s, panel 61.81 s and Terminal 51.40 s, using a primed cache. The GPUI client linked in 40.91 s after compilation fixes. Caches, workspace sizes and earlier work differ. These are operator timings only. No clean-build ranking follows.

[Binary inventory](inventory/binaries.txt) gives bytes and SHA-256 for each measured executable. The text inventories list normal-edge packages, license expressions and resolved features from Cargo. Cargo can output a package multiple times under different features. Count unique name/version pairs. The standalone probe closure includes the root in each inventory. Build scripts, optional and target-specific edges, dynamic system libraries and the 541-entry all-feature inventory are different populations. Luma's native UI contract and the 541-package license check passed against the unchanged source.

The GPUI probe directly uses GPUI and its Wayland platform crate (Apache-2.0), plus the same image crate used for frame construction. The CPU client uses tiny-skia (BSD-3-Clause), wayland-client, wayland-protocols, memmap2 and ttf-parser. License expressions are preserved in the two [GPU](inventory/microbench-gpui.txt) and [CPU](inventory/microbench-tiny-skia.txt) inventories. Both clients are original MIT laboratory code. They read the system DejaVu Sans Mono installation. No fonts, third-party executables, Feather source files or external toolkit assets are vendored. No redistribution approval is implied for binary bundles or screenshots showing third-party branding.

## Additional trials

The [host inventory](inventory/host.txt) includes the package revisions, Cargo lock hashes, display modes, CPU policy and input asset hashes. The normal dependency trees include 411 distinct name/version pairs for the GPUI probe, 27 for the tiny-skia probe, 429 for the Luma panel, 501 for Luma Terminal, 83 for the Luma compositor and 246 for the selected Feather tree. Roots and scopes differ. These counts do not measure resident processes. The two minimal binaries occupy 24,031,064 and 1,072,008 bytes. The corresponding Luma and Feather Terminal builds occupy 27,069,048 and 2,456,592 bytes.

Run `bash scripts/variants.sh` for the [speed and cache builds](inventory/variants.txt). For the separate [GPUI tuning build](inventory/tuned.txt), copy the private compact cache with `mkdir tuning-target && cp -a --reflink=auto ../repo/experiments/gpui/target/compact tuning-target/`, then run `python3 -B scripts/tuned.py`. Re-audit the helper if its digest changes. This reuses Luma's existing experimental patch in a temporary copy of the locked renderer. It disables the GLES fallback of the trial client, reduces two initial buffer capacities from 2 MiB to 256 KiB, starts atlas dimensions at 512 instead of 1024, and defers loading some font faces. The production compositor remains unchanged. This bundle tests a direction. It cannot attribute a benefit to one flag. A deployable variant needs the usual fallback and font coverage. No system allocator or graphics setting was modified.
