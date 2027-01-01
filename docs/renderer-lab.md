# Comparing Vulkan renderers on Magnolia

On 1 January 2027 we ran six standalone builds on the same Radeon RX 6500 XT, Ubuntu 26.04.1 LTS, HDMI 1920 × 1080 at 75 Hz, scale 1. The full desktop uses Smithay and GLES by default. The two experimental compositors can run the panel, Dock and one Notes window. They **end the test session on unsupported content**. Never use them for real work or as a login default.

## Method

We stopped the three stale test processes and kept the GNOME session available on a different VT. The reference was the original db3dceb runtime. Each variant started a fresh, unprivileged session on tty8 with the same English catalog, default sky, cursor, effects, clock and on-demand launcher. All builds used GPUI 0.3.0 with RADV. No preview, viewer, compiler or screenshot capture ran during a sample.

For each build we took three consecutive 20-second idle intervals at startup and three with Notes open. Motion alternated five seconds of window movement at 60 requests/s and five seconds of Dock hover at four targets/s, three times each. The [sampler](../experiments/gpui/measurements/sample.py) reads process counters once per second. Sum the per-process medians within each interval, then take the median across the three intervals. Include the compositor, the GPUI panel with Dock and the waiting shell that becomes Notes. Exclude session supervision, private D-Bus, portals, accessibility services, the display manager, the kernel and unrelated programs. This measures the named processes, not a full login or a GNOME comparison.

PSS divides shared pages among processes. VRAM is the sum of per-process DRM reports and may count shared allocations more than once. It excludes GTT. CPU is percent of one core, including waited-for children. Zero indicates the resolution of the sample. GPU time is the sum of reported graphics-engine milliseconds per interval and can overlap across processes. Presentation intervals come from KMS flips, which measure cadence rather than input latency. The main series used one measured launch per build. Separate restarts below test sensitivity to launch history. These observations need alternating fresh launches before making a permanent backend choice.

## What changed

- **GPUI trial.** The compact Cargo profile uses size optimization and thin LTO. A glibc-only task returns unused startup pages once, off the UI thread. GPUI 0.3.0 requests GL and Vulkan even with WGPU_BACKEND set. The [isolated build](../tools/build_gpui_lab.py) checks the locked crate checksum, disables the GL backend, changes the initial instance buffer from 2 MiB to 256 KiB and reduces each initial atlas side from 1024 to 512. Growth remains available. Font size, sampling, scale and effect parameters stay fixed. This is a combined result. The experiment does not isolate each change.
- **Vulkan trial.** Both paths use the same GPUI trial binary, [WGSL](../experiments/compositor/src/vulkan.wgsl), real linear Wayland DMA-BUFs, two explicit linear GBM scanout buffers and the existing KMS flip loop. They import each allocation once, track damage against the actual back buffer, wait for producer readiness, transfer ownership and finish a dispatch before presentation. GPU completion is synchronous. The code is deliberately limited to native 1× surfaces and a trusted benchmark scene. There is no normal-frame CPU readback.
- **ash.** Build-time Naga generates SPIR-V. A dedicated compute pipeline reuses its descriptor set, command pool and fence.
- **wgpu.** The compositor uses wgpu 31.0.1 on Vulkan. Low-level buffer import and ownership synchronization still use ash through the HAL. Version 31 requires separate raw and managed encoders, submitted together. The two processes can share source and shader conventions. They own separate devices and caches. Merging the panel with the compositor would also merge their failure domains.

## First round

These build IDs also identify the raw observations in [the sample table](renderer-samples.csv). Times are medians across the three windows. CPU and graphics-engine time below refer to moving Notes with shadows and glass, not idle. The Dock figures include panel animation.

| ID | Configuration | Empty PSS MiB | Notes PSS MiB | Empty reported VRAM MiB | Notes reported VRAM MiB | Move CPU % | Move GPU ms | Dock CPU % | Dock GPU ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| vkref | db3dceb control | 90.44 | 116.55 | 105.19 | 139.17 | 3.393 | 147.38 | 2.994 | 58.34 |
| vkgp | 695e281 GPUI trial, original compositor | 85.62 | 105.71 | 85.19 | 115.17 | 3.394 | 148.27 | 2.994 | 57.68 |
| vka4 | 46c33cc ash | 76.79 | 96.35 | 35.68 | 59.05 | 1.997 | 330.17 | 2.796 | 71.45 |
| vkw5 | 46c33cc wgpu | 76.40 | 96.18 | 179.23 | 203.07 | 2.595 | 327.55 | 3.195 | 77.22 |

Using the same GPUI trial reduced the panel executable from 44.75 to 24.93 MiB and eliminated its EGL and Gallium mappings on Magnolia. The full startup PSS reduction was 4.82 MiB. Some shared pages were then charged entirely to the compositor. The compact build took 148 s and the cached variant rebuild took 73 s. These builds had different cache states. The second overlapped a compositor dependency build. The default compositor executable was 4.96 MiB. ash and wgpu trial executables were 4.05 and 9.85 MiB respectively.

The first two direct Vulkan builds had nearly identical PSS and used less CPU than the control while moving Notes. Both spent over twice as much GPU time on the same trace. The wgpu trial used the default [performance allocation policy](https://docs.rs/wgpu/31.0.1/wgpu/enum.MemoryHints.html). In the pinned [HAL source](https://docs.rs/wgpu-hal/31.0.1/src/wgpu_hal/lib.rs.html#470-483), the first device block is 128 MiB for Performance and 8 MiB for MemoryUsage. GPUI already uses the latter. This motivated a second round.

## Second round

Both variants at a08e1ea avoid reading the wallpaper and calculating a shadow under fully opaque Notes pixels. They prefer CPU-visible, device-local memory for the one-time wallpaper and cursor uploads. The wgpu variant also requests MemoryUsage. This is a bundle of changes. Compare the two engines within a round.

| ID | Configuration | Empty PSS MiB | Notes PSS MiB | Empty reported VRAM MiB | Notes reported VRAM MiB | Move CPU % | Move GPU ms | Dock CPU % | Dock GPU ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| vkw6 | wgpu | 83.03 | 102.34 | 55.15 | 78.98 | 2.995 | 135.29 | 3.194 | 72.50 |
| vka6 | ash | 76.54 | 96.52 | 43.13 | 66.96 | 1.997 | 134.66 | 2.796 | 69.34 |

For both tuned paths, median motion was 300 flips in five seconds (13.34 ms p50, 26.68 ms p95). Dock hover gave 121 flips (40.01 ms p50, 80.03 ms p95). These matched the control medians. The median idle CPU was 0.00% for ash in both scenes and 0.05% empty and 0.00% with Notes for wgpu. Timed updates can still cause flips in idle intervals.

**Restart check.** We restarted wgpu and then ash with the identical tuned binaries after both completed their main series. A single additional 15-second interval per scene gave 76.29 MiB empty and 94.91 MiB with Notes for wgpu, 70.82 MiB empty and 89.57 MiB with Notes for ash. These checks are separate from the three-window results. Driver and shader cache history and PSS sharing can affect results. The lowest observation was 20.82 MiB above the former 50 MiB estimate. All four tuned Notes captures agreed outside the clock.

| Restart | Compositor | Panel | Launcher or Notes | Total PSS MiB |
|---|---:|---:|---:|---:|
| wgpu empty | 29.57 | 46.38 | 0.34 | 76.29 |
| wgpu Notes | 27.36 | 34.20 | 33.35 | 94.91 |
| ash empty | 23.51 | 46.97 | 0.34 | 70.82 |
| ash Notes | 21.37 | 35.79 | 32.41 | 89.57 |

**Build cost.** Locked normal Linux dependency graphs excluding the compositor itself, build scripts and proc macros reached 70 package versions for monitor, 71 for ash and 106 for wgpu. Three, three and four names respectively had multiple versions. The all-features Linux inventory remained at 541 versions. The tuned compositor builds took 3.46 seconds (ash) and 3.91 seconds (wgpu) with dependencies cached. These are incremental builds.

**Recommendation.** Keep the general-purpose GLES path with the GPUI trial for the [GNOME comparison](roadmap.md#efficiency-on-magnolia). If profiling warrants another Vulkan experiment, ash is the leading candidate for this workload. It used about one percentage point less CPU than wgpu during movement, and both tuned paths reported similar GPU time. On disk the tuned ash compositor was 4.06 MiB versus 9.84 MiB for wgpu. The managed version still requires HAL ownership code. Revisit this choice if a common image-based path demonstrably reduces maintenance and handles real client formats and fences at comparable cost.

**Historical budget.** The tuned ash run used 13.90 MiB less PSS at startup than the control. It was 26.54 MiB above the former target. With 46.11 MiB in the panel and 0.32 MiB in the launcher, a compositor-only fix would have to fit in 3.57 MiB. Inspect font loading, mapped driver pages and GPUI code residency before any redesign. The tuned ash Dock trace used 69.34 ms of GPU time compared with 58.34 ms on the control. Investigate caching the static lens behind the animated icons and measure it separately. Avoid assuming an identical output or lower overall cost from one API alone.

The GPUI-only trial matches both control captures exactly outside the live date and time. The Vulkan paths agree with each other. Against the GLES control, 22,106 pixels in the empty scene and 45,293 in the Notes scene differed. In each case 179 pixels differed by more than one channel level and the maximum absolute difference was 14/255. Check [the originals](screenshots/README.md) at native resolution. The lab does not certify animation quality, color management, international text or other scales.

## Reproduction

Use an isolated working copy and disposable test data. Build the ordinary [monitor session](../experiments/compositor/README.md#physical-experiment) first. Keep an immutable copy of each build and its launch scripts until its session ends. GPUI starts workers from the current executable. The following build commands require a populated Cargo cache, Python 3.12 or later and the Linux development packages.

```sh
python3 tools/build_gpui_lab.py
cd experiments/compositor
cargo build --offline --locked --release --features vulkan-lab --target-dir target/ash
cargo build --offline --locked --release --features wgpu-lab --target-dir target/wgpu
```

In each disposable copy, stage the chosen compositor as `experiments/compositor/target/release/luma-compositor` and the selected panel as `experiments/gpui/target/release/luma-gpui`. The patched GPUI output is `experiments/gpui/target/luma-gpui-vulkan`. Keep the regular release binary in the control. The launcher requires a private runtime, a single matching render node and seat access. Use the same Radeon ICD throughout. Set `LUMA_VULKAN_LAB=1` only for the two experimental compositors. It prevents Mesa device selection from connecting to the Wayland socket before the server is ready.

```sh
LUMA_LANGUAGE=en LUMA_SCALE=1 LUMA_WALLPAPER_NAME=default LUMA_TIMING=1 \
  LUMA_EFFECTS_LAB=1 ./standalone.sh > "$HOME/luma-run.log" 2>&1
```

From a separate terminal with read access to DRM counters and permission to capture the disposable HDMI display, use [measure-renderer.sh](../experiments/compositor/measure-renderer.sh) with that log, a fresh output directory and the lab DRM card. The helper assumes tty8 and uses noninteractive sudo for the existing sampler and ffmpeg. Keep the same VT active. Review original screenshots before publication. [compare_hdmi.py](../tools/compare_hdmi.py) uses ImageMagick to compare two 1080p captures, excluding only the rightmost 186 × 36 date/time region.

## External experiment to revisit

The [Niri discussion 4721](https://github.com/niri-wm/niri/discussions/4721) describes an external proof of concept. The [renderer manifest](https://github.com/123llyrr/smithay-renderer-vulkan/blob/main/Cargo.toml) uses ash and declares MIT OR Apache-2.0. No code or dependencies were imported. Study DMA-BUF modifier negotiation and explicit synchronization before spending time on HDR. Compare frame pacing, GPU work, failure recovery and memory on the Radeon with the full shell. Results on different GPUs and applications cannot select a renderer for Magnolia.
