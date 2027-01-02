# GPUI and tiny-skia on Magnolia

Feather used less idle session RAM and device memory on the reference seat. Luma recorded lower idle GPU power and similar CPU use. In matched probes, tiny-skia cut the cost of an empty or static window. GPUI used less CPU on dynamic text and image workloads. Caching changed the winner for scrolling lists. The results support keeping GPUI for full applications, reducing its per-process costs and testing a small surface path where the workload warrants it. [Architecture and decision](rendering-decision.md)

**Scope of this snapshot.** The results below describe the pinned lab builds. The published package and later changes on main require a separate run. Four independent idle pairs were available at this cutoff. Extended idle, density and later interaction experiments listed in the protocol are only covered when raw data and verified results appear here. The code under review came from a local Luma branch. Reproducing its exact desktop binary requires that checkout.

The first tuning run hit a race reading an empty session marker. It produced no sample. The controller now waits for a complete marker and the repeated test uses ltune2. Both desktops reported inotify initialization warnings from their private D-Bus daemons under the same user limit. File-change detection was not evaluated. A controller sent a drag outside the GTK window on Luma in lw1. Disregard the move and resize counters for that pass.

## Reference setup

Luma `858d456b41bce2b61cf48a9c4ed2011eeab27653` and Feather `6b5f6d291046f0c5006c6f3fc20bfce24442a67c` ran separately on the same physical Ryzen 5 5500 and Radeon RX 6500 XT, with 7,913,860 KiB RAM and one 1920 × 1080 HDMI monitor at 74.9725 Hz. The host ran Ubuntu 26.04.1 LTS, Linux 7.0.0-56 and Mesa 26.2.4. Both compositors ran on hardware KMS with their own stock build profiles. The stand-alone probes used Rust 1.101.0 and the same compact settings. Each shell used a fresh profile and the same wallpaper, while retaining its own panel layout and effects. The kernel and page cache persisted across logins. [Builds and inventory](environment/BUILD.md) · [Reproduction and counter definitions](PROTOCOL.md)

All memory figures use MiB. Session RAM is PSS, which apportions shared pages. RssAnon sums the sampled process fields and USS sums private clean and dirty pages. CPU is reported as a percentage of one logical CPU. Device VRAM and GTT include the compositor and other allocations. A client DRM resident figure applies only to its reported DRM allocation. CPU package energy and GPU PPT measure separate domains and include activity elsewhere on the machine.

## Full desktop

Idle rows use means across four independent starts per desktop, with 30 seconds of stabilization and 60 seconds of sampling in each launch. Deltas are Luma minus Feather. Video rows are the single matched 640 × 360 H.264 playback pair. Search latency uses the first KMS event after one search shortcut per desktop.

| Metric | Luma | Feather | Difference |
|---|---:|---:|---:|
| Idle session PSS (MiB) | 122.46 | 88.68 | +33.78 |
| Idle session RssAnon (MiB) | 59.27 | 48.33 | +10.95 |
| Idle session USS (MiB) | 94.43 | 61.25 | +33.17 |
| Idle device VRAM (MiB) | 214.02 | 187.71 | +26.31 |
| Idle device GTT (MiB) | 97.34 | 81.02 | +16.32 |
| Idle session CPU (%) | 0.092 | 0.087 | +0.004 pp |
| Active session CPU during 30 Hz video (%) | 3.50 | 6.50 | −3.00 pp |
| Idle session scheduler wakeups/s | 17.71 | 21.20 | −3.48 |
| Idle CPU package energy (J per 60 s) | 264.11 | 273.43 | −9.32 |
| Idle GPU PPT energy (J per 60 s) | 360.00 | 540.00 | −180.00 |
| Startup to launcher readiness marker (ms) | 486.53 | 400.41 | +86.12 |
| Search shortcut to first KMS event (ms) | 6.34 | 5.54 | +0.80 |
| Video KMS inter-delivery p99 (ms) | 40.34 | 40.31 | +0.03 |

Luma's two core processes averaged 98.81 MiB PSS together, and Feather's integrated core averaged 60.64 MiB. The core gap was 38.17 MiB, greater than the session gap because Luma's remaining processes used 4.40 MiB less. The split maps the measured ownership of memory. It leaves compositor implementation, shell features, toolkits and process layout jointly implicated. The idle PSS run ranges were 121.78–123.11 MiB and 88.58–88.82 MiB. The CPU figures both stayed below 0.10% at the published precision. Idle power averaged 4.40 W CPU package and 6.00 W GPU PPT on Luma, and 4.56 W and 9.00 W on Feather. [Idle statistics](results/summary/idle.csv) · [Session and role counters](results/summary/observations.csv)

Five Dock sweeps within one login per desktop had median session CPU of 5.83% on Luma and 9.17% on Feather, with 72.49 and 66.66 KMS deliveries per second. Each Dock uses its own geometry and effects. Search and Dock were captured, while secondary click did not establish a verified desktop-menu result. The video p99 above represents 120 and 119 delivery intervals in Luma and Feather respectively. Sparse idle delivery samples provide insufficient evidence for a desktop-wide frame-time p99 ranking. [Interaction repeats](results/summary/repeated.csv) · [Input timing proxies](results/summary/event-proxies.csv)

## Matched graphical application

Each row compares the two original probes in the Luma physical session `lm1`. The scenes use shared positions, text, generated texture and workloads at 800 × 600. Each row names its sampling scope. Deltas are GPUI minus tiny-skia. List construction is bounded to visible rows on both paths. The CPU path blits cached glyph rasters from DejaVu Sans Mono. A full toolkit would require additional machinery for text shaping, accessibility, IME, editing and layout.

| Metric and scene | GPUI | tiny-skia | Difference |
|---|---:|---:|---:|
| Empty window client PSS (MiB) | 40.86 | 1.81 | +39.05 |
| Basic static UI client PSS (MiB) | 42.78 | 2.44 | +40.34 |
| 10,000-row list client PSS at 60 Hz (MiB) | 43.42 | 3.35 | +40.07 |
| Animated text client CPU at 30 Hz (%) | 3.25 | 29.49 | −26.24 pp |
| 10,000-row scroll client CPU at 60 Hz (%) | 6.00 | 79.74 | −73.74 pp |
| Simple animation session CPU at 75 Hz (%) | 7.00 | 7.75 | −0.75 pp |
| 48 texture placements client CPU at 30 Hz (%) | 3.25 | 39.24 | −35.99 pp |
| Static UI session PSS (MiB) | 162.36 | 127.96 | +34.41 |
| Static UI client DRM resident VRAM (MiB) | 41.14 | 0.00 | +41.14 |
| Basic UI update session CPU at 30 Hz (%) | 3.75 | 6.50 | −2.75 pp |
| List scroll CPU package energy (J per approximately 4 s) | 29.94 | 41.58 | −11.63 |
| List scroll GPU PPT energy (J per approximately 4 s) | 24.00 | 24.00 | 0.00 |
| Empty window to first instrumented draw (ms) | 69.82 | 1.53 | +68.29 |
| List scroll KMS inter-delivery p99 (ms) | 26.95 | 26.95 | 0.00 |

The same empty-window probes on Feather used 44.80 and 1.87 MiB client PSS and recorded 83.29 and 2.13 ms to first draw. One empty GPUI process on Luma added 38.22 MiB session PSS relative to the pre-run baseline, and tiny-skia added 5.02 MiB. A settled static UI used 41.14 MiB client DRM resident VRAM and 11.96 MiB DRM resident GTT in GPUI. The tiny-skia client used Wayland SHM, so its zero client DRM figure still allowed compositor and device allocations. [Raw run directories](results/raw) · [Counters](results/summary/observations.csv) · [Draws](results/summary/draws.csv)

On Luma the 800 × 600 empty GPUI client held 17.33 MiB anonymous PSS and 23.53 MiB file-backed PSS, with 30 threads and 30 open file descriptors. Tiny-skia held 0.19 MiB anonymous and 1.62 MiB file-backed PSS, with one thread and four open descriptors. Their respective USS totals were 30.87 and 0.89 MiB. GPUI's 2,269.07 MiB of virtual address space included reservations. Both processes reported zero swap. [Process counters](results/summary/processes.csv) · [Active thread counters](results/summary/active-threads.csv)

On Luma, increasing an empty surface from 400 × 300 to 1920 × 1080 took GPUI client resident VRAM from 19.35 to 66.27 MiB, with client PSS near 41 MiB. Tiny-skia client PSS increased from 1.12 to 4.85 MiB as its SHM surface grew. For 1% damage at 60 Hz, tiny-skia's client used 0.50% CPU against GPUI's 4.00%, while the sessions used 3.75% and 7.00%. At 100% damage they converged at 6.25% session CPU. Both probes stopped continuous work in the static cases. First draw records an internal operation and excludes optical response. At the tested 60 Hz scheduling rate on a 75 Hz monitor, intervals around two refresh periods can occur at steady cadence. [Pixel area, Luma](charts/l-pixels.svg) · [Pixel area, Feather](charts/f-pixels.svg)

## Process and window scalability

Values are session PSS increments directly above the baseline preceding each series. The workload is the static 800 × 600 basic UI, with one process per window and the same executable backing each process. Both compositor runs reached 20 in this series.

| Processes | GPUI on Luma (MiB) | tiny-skia on Luma (MiB) | Difference (MiB) | GPUI on Feather (MiB) | tiny-skia on Feather (MiB) | Difference (MiB) |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 37.59 | 5.17 | +32.42 | 53.43 | 4.17 | +49.26 |
| 2 | 59.92 | 7.64 | +52.27 | 76.76 | 6.89 | +69.87 |
| 5 | 120.76 | 15.06 | +105.70 | 140.20 | 14.95 | +125.25 |
| 10 | 215.39 | 27.41 | +187.98 | 237.21 | 28.82 | +208.39 |
| 20 | 397.77 | 52.08 | +345.69 | 425.08 | 56.59 | +368.48 |

On Luma, the second GPUI process added 22.33 MiB and processes 11 through 20 added 18.24 MiB each on average. Tiny-skia averaged 2.47 MiB per extra process over that same final step. At ten windows in one process, the GPUI and tiny-skia session increments were 54.30 and 20.41 MiB. At ten separate copies with different inodes they were 345.94 and 33.67 MiB. The copied-binary experiment quantifies file-backed sharing in this fixture. The native application workload will also depend on its assets and features. At ten same-executable processes, card VRAM rose 411.59 MiB for GPUI and 22.04 MiB for tiny-skia. Following exit, session PSS stood 1.61 MiB and 2.00 MiB above their respective baselines. The corresponding VRAM changes were +0.30 MiB and +44.07 MiB. A single after-exit observation can include compositor imports, buffer and allocator retention, and changes in the device baseline. Some series start with residual allocations and show negative deltas. [Scaling CSV](results/summary/scaling.csv) · [Memory mappings](results/summary/mappings-kib.csv)

## Cross-compositor matrix

The same executable ran under both compositors. Each cell is direct client root PSS / total session PSS in MiB, during the live sample. Sessions ran in reverse client order to reduce sequence bias. The probes are static here. The video row uses continuous playback. Terminals are separate implementations and used their own shell processes, which count in session PSS.

| Client | Luma KMS | Feather KMS | Captures |
|---|---:|---:|---|
| Luma Terminal | 46.96 / 165.39 | 55.69 / 147.17 | Counter sample |
| Feather Terminal | 6.84 / 132.01 | 6.20 / 97.80 | Counter sample |
| GTK 4 sample | 87.48 / 203.79 | 58.42 / 147.24 | [Luma](screenshots/lc1-gtk.png) · [Feather](screenshots/fc1-gtk.png) |
| Qt 6 sample | 25.31 / 150.31 | 23.48 / 114.76 | [Luma](screenshots/lc1-qt.png) · [Feather](screenshots/fc1-qt.png) |
| GPUI probe | 42.39 / 161.62 | 55.05 / 143.51 | [Luma](screenshots/lc1-gpui.png) · [Feather](screenshots/fc1-gpui.png) |
| tiny-skia probe | 2.44 / 127.68 | 2.44 / 93.48 | [Luma](screenshots/lc1-tiny.png) · [Feather](screenshots/fc1-tiny.png) |
| GStreamer local H.264 | 28.50 / 151.20 | 32.04 / 119.92 | [Luma](screenshots/lc1-video.png) · [Feather](screenshots/fc1-video.png) |

Changing the compositor changes device allocations, session footprint and the observed client PSS of GPUI and GTK. The SHM probe stayed at 2.44 MiB in both live samples, and GPUI was 39.95–52.61 MiB higher within the two cross runs. This is a difference between the matched client implementations. The measured Luma idle panel and compositor share work that Feather puts in its integrated core, so the probe gap cannot be subtracted from the desktop gap to recover a universal compositor cost. The screenshots show the common primitives, with differences in glyph rendering, filtering and server decoration. [Luma idle](screenshots/la1-idle.png) · [Feather idle](screenshots/fa1-idle.png) · [Luma search](screenshots/ld1-search.png) · [Feather search](screenshots/fd1-search.png) · [Luma Dock](screenshots/ld1-dock.png) · [Feather Dock](screenshots/fd1-dock.png)

## Sensitivity and negative results

- **Release profile and row caching.** In five fresh clients per variant on Luma, median 10,000-row list CPU was 79.73% for compact tiny-skia, 21.50% for the faster release profile, 1.75% for the same fast profile with bounded row reuse and 6.25% for compact GPUI. Client PSS was 3.35, 3.34, 5.31 and 43.46 MiB. All variants delivered around 60 events per second. Workspace settings and content reuse materially change the CPU comparison. [Repeated trials](results/summary/repeated.csv) · [Cached CPU rows](screenshots/lvariants-cached-rows.png) · [GPU rows](screenshots/lvariants-gpui-rows.png)
- **GPUI resource bundle.** Across five trials per variant, smaller startup capacities, a smaller initial atlas, deferred font-face loading and a disabled GLES fallback reduced median static client PSS from 41.18 to 35.53 MiB, and list client PSS from 41.75 to 35.96 MiB. Median list delivery was 59.99 Hz for both, with 27.06 ms p99 at two decimals. Median list client CPU was 6.00% stock and 6.25% tuned. The bundle changes several mechanisms together. Fallback availability and font coverage need verification for distribution. [Stock](screenshots/ltune2-gpui-static.png) · [Tuned](screenshots/ltune2-tuned-static.png) · [Build options](environment/BUILD.md)
- **Allocator.** Five pairs of process-local arena tuning and stock GPUI had median client PSS of 41.64 and 41.72 MiB and 6.25% client CPU in both. That trial did not reproduce a large memory saving from allocator tuning alone. [Allocator results](results/summary/repeated.csv)
- **Binary and dependency size.** The minimal GPUI executable is 24,031,064 bytes with 411 distinct normal-edge name/version pairs including the root. The tiny-skia probe is 1,072,008 bytes with 27. Prime build caches and differing workspace scopes prevent a clean-build timing ranking. [Build and license inventory](environment/BUILD.md)
- **Terminals.** At 80 columns × 24 rows, the 100,000-line PTY producer drain was 220–231 ms for Luma Terminal and 103–108 ms for Feather Terminal across the two compositors. At that checkpoint Luma Terminal used 46.28–58.28 MiB client PSS, and Feather Terminal used 19.76–20.49 MiB. The producer marker can precede the final frame. The two engines and their scrollback implementations differ, so the drain time describes the terminal implementations. [PTY timings](results/summary/pty.csv) · [Client counters](results/summary/observations.csv)
- **Native files and notes.** For 10,000 directory entries, Luma Files used 39.64–51.54 MiB client PSS and 4.50–5.00% client CPU during the scroll schedule across the two compositors. Feather Files used 13.61–14.63 MiB and 6.50–7.50%. Blank Notes used 37.58–49.38 MiB for Luma and 8.36–9.45 MiB for Feather. Feather reached the 1,000,000-character sample at 16.98–17.85 MiB PSS. The paired Luma Notes payload samples were unavailable, so loaded-document comparison remains open. A sent window shortcut also requires a matching visible state before assigning its measured work to a specific operation. [Native app counters](results/summary/observations.csv)

## Charts and interpretation limits

| Measurement | Luma | Feather |
|---|---|---|
| Session RAM by application count | [Chart](charts/l-ram.svg) | [Chart](charts/f-ram.svg) |
| Device VRAM by application count | [Chart](charts/l-vram.svg) | [Chart](charts/f-vram.svg) |
| Device GTT by application count | [Chart](charts/l-gtt.svg) | [Chart](charts/f-gtt.svg) |
| CPU by requested update frequency | [Chart](charts/l-frequency.svg) | [Chart](charts/f-frequency.svg) |
| CPU package and GPU power under load | [Package](charts/l-package.svg) · [GPU](charts/l-power.svg) | [Package](charts/f-package.svg) · [GPU](charts/f-power.svg) |
| GPU PPT energy by requested frequency | [Chart](charts/l-energy.svg) | [Chart](charts/f-energy.svg) |
| KMS delivery intervals | [Chart](charts/l-frame.svg) | [Chart](charts/f-frame.svg) |
| KMS delivery rate | [Chart](charts/l-delivery.svg) | [Chart](charts/f-delivery.svg) |
| Memory after closing applications | [Chart](charts/l-retention.svg) | [Chart](charts/f-retention.svg) |

The KMS clock can identify event intervals in initial idle and cross runs, and their controller timestamps use a different clock. Later input trials use a common monotonic clock. The first event after input can still be an unrelated flip. GPU fences, scan-out content and input-to-photon latency were outside the instruments. VRAM and GTT are system-wide, with a separate DRM inventory and a lower-bound estimate for unshared per-client allocations. CPU and wakeup counters can omit short-lived processes or threads. Neither a single timed scene nor five fresh clients in one login establishes a population tail. Windows may overlap during scaling, and the measured modes describe this KMS system. Direct Intel MacBook measurements are required before applying the rankings to that hardware. [Protocol](PROTOCOL.md)
