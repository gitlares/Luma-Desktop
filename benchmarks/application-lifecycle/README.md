# Application lifecycle · Magnolia · 2027-01-02 UTC

This is an accelerated **virtual Luma preview** on physical Magnolia. No monitor takeover, seat replacement, deployment or changes to running apps. Ubuntu 26.04.1, Ryzen 5 5500, 7,728 MiB RAM, Navi 24 Radeon renderD128, 1920 × 1080 at 75 Hz, scale 1. The preview reports a nominal refresh rate. It does not measure scanout. An exploratory Sway harness was excluded. The reference [Feather series](../feather-comparison/gpui-vs-tiny-skia.md) used a different workload.

## Reproduction

Use a private empty Luma preview. See [the visual harness](../../experiments/compositor/visual.sh) for environment setup. Set a unique mode-0700 XDG_RUNTIME_DIR, private HOME and XDG_STATE_HOME, WAYLAND_DISPLAY=wayland-luma, LUMA_MODE=1920x1080, LUMA_PREVIEW=1, LUMA_KEYBOARD=pc, LUMA_CONTROL=$XDG_RUNTIME_DIR/luma-control and WGPU_BACKEND=vulkan. Unset DISPLAY, WAYLAND_SOCKET, LUMA_DIRECT and DBUS_SESSION_BUS_ADDRESS. Export COMPOSITOR_PID for the private luma-compositor child. The scaling compositor binary SHA-256 was 0e1ea8c9df53119657d1950c8b079296bfaf01cec9e1b89ee3ac8275a2c19201. Interaction and keyboard trials used a separate release compositor built with monitor support and application-directed Quit.

The inputs are synthetic. Build x86-64 Linux with Rust 1.101, cargo build --locked in apps/trazo, dev profile, strip each binary equally and copy outside the source tree. Build baseline from fb6b74a, including find and recovery. Multi was the first working a802fed development build before the final recovery keyboard and save/quit guards. It uses stock GPUI 0.3.0. Tuned includes those guards, the Wayland fix and smaller growable buffers and atlas. Rebuild with LUMA_PROFILE=dev LUMA_TUNE=1 python3 tools/build_gpui_lab.py apps/trazo after fetching locked sources. The shell's Vulkan-only and lazy font changes are excluded from app trials. The unoptimized profile, concurrent system activity and variation in shared mappings limit transfer to packaged builds.

```sh
export LUMA_DISPOSABLE=1
python3 probe.py baseline multi baseline multi baseline multi baseline multi baseline multi > scaling.jsonl
python3 probe.py tuned tuned tuned tuned tuned > tuned.jsonl
COUNT=2 CYCLES=100 python3 probe.py tuned > cycles.jsonl
python3 concurrent.py ./tuned
python3 keymap.py ./tuned
python3 interaction.py > interaction.jsonl
python3 summarize.py
```

The baseline ran first before source changes, then nine alternating runs. C ran as a separate series. Each step adds a window via external launch with alternating BOM/CRLF/Unicode TXT and bold/italic RTF. Record the application identity on a distinct xdg_toplevel, then settle one second and sample idle CPU for two seconds at each count. This is mapping intent, before guaranteed presentation. Repeat an open via symlink and expect no new window. Close one at a time, measure one retained window, then close and reap every child. The original collector waited for short-lived senders at the end. The current collector reaps them immediately. The concurrent probe requires ten simultaneous launches to share one PID, close to nine and quit to zero.

Memory units in JSON are KiB. smaps_rollup PSS includes proportional shared mappings. USS sums private clean and dirty. RSS includes shared pages in each process. Pss_Anon, Pss_File and Pss_Shmem separate backing. GPU memory uses amdgpu fdinfo, deduplicated by client ID within each sample. Do not add GPU and CPU memory or infer whole-session deltas from client sums. Compositor readings are separate. Zero CPU means no tick in that interval, insufficient resolution to certify 0.1%. The table shows medians, range for PSS and time from the last launch to an observed app ID in ms.


| Build | Windows | PSS | PSS range | USS | VRAM | GTT | CPU % | Threads | Last ID ms | Compositor PSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | 1 | 79.2 | 69.0–88.8 | 70.0 | 22.4 | 12.0 | 0.0 | 29 | 301 | 32.5 |
| multi | 1 | 80.9 | 73.6–84.0 | 72.1 | 22.4 | 12.0 | 0.0 | 30 | 277 | 34.9 |
| tuned | 1 | 87.3 | 80.2–87.6 | 78.6 | 22.4 | 12.0 | 0.0 | 30 | 302 | 34.9 |
| baseline | 2 | 110.5 | 97.8–119.3 | 47.9 | 44.7 | 23.9 | 0.0 | 58 | 277 | 31.8 |
| multi | 2 | 83.7 | 76.5–86.8 | 75.0 | 44.4 | 12.0 | 0.0 | 30 | 176 | 34.9 |
| tuned | 2 | 90.2 | 83.1–90.6 | 81.4 | 28.4 | 12.0 | 0.0 | 30 | 176 | 34.9 |
| baseline | 5 | 190.7 | 177.5–200.0 | 113.1 | 111.9 | 59.9 | 0.0 | 145 | 276 | 30.5 |
| multi | 5 | 88.1 | 82.0–92.4 | 80.5 | 94.5 | 12.0 | 0.0 | 30 | 176 | 33.0 |
| tuned | 5 | 95.7 | 93.2–96.1 | 87.0 | 62.6 | 12.0 | 0.0 | 30 | 201 | 34.9 |
| baseline | 10 | 314.0 | 300.2–321.6 | 225.1 | 223.7 | 119.8 | 0.0 | 290 | 277 | 29.2 |
| multi | 10 | 97.3 | 91.2–101.6 | 89.7 | 124.8 | 12.0 | 0.0 | 30 | 176 | 33.0 |
| tuned | 10 | 104.9 | 75.7–105.3 | 96.1 | 92.8 | 12.0 | 0.0 | 30 | 201 | 34.9 |
| baseline | 20 | 548.3 | 534.4–553.5 | 449.5 | 447.4 | 239.6 | 0.0 | 580 | 277 | 28.1 |
| multi | 20 | 115.7 | 107.9–120.0 | 108.1 | 249.2 | 12.0 | 0.0 | 30 | 176 | 33.1 |
| tuned | 20 | 123.2 | 116.7–123.7 | 114.5 | 185.2 | 12.0 | 0.0 | 30 | 176 | 34.9 |
| baseline | retained | 87.9 | 69.0–88.8 | 77.4 | 22.4 | 12.0 | 0.0 | 29 | — | 37.3 |
| multi | retained | 115.7 | 109.6–120.0 | 108.2 | 22.6 | 12.0 | 0.0 | 30 | — | 33.1 |
| tuned | retained | 123.3 | 122.7–123.8 | 114.5 | 22.6 | 12.0 | 0.0 | 30 | — | 34.9 |

## Interpretation

The primary comparison saves 216.7 MiB client PSS at ten documents. A second window costs 2.8 MiB by difference of medians. Ten cost 16.4 MiB above one, while total client PSS exceeds 80 MiB. A single-document launch is 1.7 MiB higher within overlapping ranges. Additional windows still require presentation buffers. [Loader trace](device.log) from VK_LOADER_DEBUG=all and WAYLAND_DEBUG=client filtered to device setup and application identity shows one vkCreateInstance and one vkCreateDevice for ten distinct toplevels. GPUI creates a per-window atlas. One DRM client by itself would be insufficient evidence.

At one retained window after twenty, client VRAM dropped to 22.6 MiB and descriptors to 31. PSS stayed near its high-water mark. In [100 repeated cycles](cycles.jsonl) with a single extra tuned window PSS went from 87.14 to 90.46 MiB, threads stayed at 30, descriptors returned to 31 and no process remained. Further work must distinguish allocator retention and live objects. C reduced median VRAM from 124.8 to 92.8 MiB at ten with higher observed PSS. Keep buffer tuning optional pending physical latency and text coverage tests. The ownership correction is enabled independently of tuning.

[Interaction data](interaction.jsonl) covers five alternating blank launches per build with 20 synthetic keys each. Median first Mesa surface commit was 315.24 / 314.24 / 312.03 ms for A/B/C. Median key injection to next observed Mesa commit was 4.11 / 4.13 / 4.21 ms, nearest-rank p95 5.70 / 5.61 / 5.22 ms. A commit may include unrelated damage. Trace overhead, cursor activity and short intervals preclude physical latency or frame pacing claims. Median sampled board power was 9 W and GPU busy 0% in every series. These whole-board readings cannot isolate application energy. Some measurements overlapped a second isolated test session.

Five more Calculator invocations returned to one owner. One dev sample measured 63,040 KiB PSS, 52,312 KiB USS, 20,600 KiB VRAM and 30 threads. Task names grouped into 12 Worker threads, 9 driver-style names, 2 zbus, a Timer, smol, two blocking tasks, async-io and two application-named threads. Names cannot apportion exact driver, framework and application allocations. The older 37 MiB / 31-thread session increment is a different metric.

The keyboard fixture delivers modifiers before a real keymap on a disposable Wayland client connection. Stock Trazo and Calculator both aborted at gpui_platform_linux 0.3.0 client.rs line 2122. Patched Trazo and Calculator both initialized successfully. US, Spanish and Latin American XKB startup trials each processed synthetic Shift and printable keys and produced a checkpoint. These trials did not test physical layout changes. The proposed upstream fix guards modifiers and key events until xkb state exists and handles a failed keymap conversion. No dependency cache edits. Packaging uses the checked archive transformation. Plain cargo builds deliberately remain upstream controls.

Still open are hardware input and hotplug across US, Spanish and Latin American layouts, wakeups, physical presentation cadence, complete energy integration, minimized windows, resizing, scrolling, long mixed sessions, direct seat recovery, full session restart and disk exhaustion. No physical acceptance is implied.

## Application checks

Run python3 tools/check_app_lifecycle.py from the project root with the locked Linux dependencies available. It checks GPUI stack identity across apps and runs deterministic Cargo tests. No CI workflow currently exists in this tree. Keep the virtual probes separate from ordinary builds.

In a disposable preview run python3 roles.py ./gui ./term ./calc with a disposable Bash home. A second direct launch reused Calculator and Settings, and produced two Finder and two Terminal windows within their respective owners. The Terminal check observed two child processes and one remaining after the first close. Notes retained its session process after the last close as designed. Two further passes checked the merged Files implementation at f5da0d4. A separate two-folder invocation created two windows. Opening a tab and closing it kept the count at two, then successive closes produced one and zero. The panel was stopped and restarted in a second preview with Trazo open. Trazo survived both terminations and exited cleanly on request. A separate trial created two dirty documents, cancelled Quit and killed the test owner. Relaunch produced two recovery prompts.

The [repeat after staggered placement](finalcycles.jsonl) reaped each sender immediately. It ended with 30 threads, 31 descriptors, 3.27 MiB additional PSS and zero surviving children. The ten-way startup race passed again after placement changed. None of these probes access an active user's seat.

Two concurrent private display servers on the same account elected separate Trazo owners. Both accepted reactivation. Suspending just the synthetic owner caused the next launcher to fail after 8.2 s without starting GPUI. After resume both exited on polite Quit. An acknowledgement timeout does not cancel work already in the queue. A further synthetic test checked external modification, external deletion, an invalid RTF and a missing file with a dirty window still open.

The local test gates passed 60 GPUI client tests, 44 compositor tests with one ignored, 13 Terminal, 9 Trazo, 5 Calculator and 1 activation test. The locked inventories matched 552 Linux package versions and 538 Terminal entries. The package notice collector found 582 crates with notices and described 28 others. This does not validate a complete installed package.
