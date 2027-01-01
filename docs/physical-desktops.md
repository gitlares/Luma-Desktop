# Physical desktop comparison on Magnolia

On 1 January 2027 we used Ubuntu 26.04.1 LTS, Radeon RX 6500 XT, the same 1920 × 1080 HDMI output at 75 Hz and scale 1. GNOME Shell 50.1 ran in the owner's normal Ubuntu Wayland login, active and unlocked. The owner authorized a fresh graphical login through the existing GDM configuration and logout afterwards. A separate temporary GNOME profile had incomplete asset loading and is excluded. Luma ran from a local VT with Smithay, GLES, the default sky, a private bus and the compact Vulkan GPUI client. Both sessions used the same Notes executable before the Network change.

## Method and limits

The [Linux lab sampler](../experiments/compositor/measure-session.py) checks the active VT and required processes. Sample the real compositor PID with the appropriate `--tty`, add `--notes PID` for both client scenes. Take three consecutive 15-second windows on the empty desktop and three after opening Notes. Then toggle the Notes sidebar four times per second for 30 seconds through the application's existing private endpoint. Measure three consecutive 10-second windows during this activity. No preview server or build runs during sampling. Captures are outside the measurement windows.

Report the median of the three values per scene. PSS apportions shared pages. CPU is a percentage of one logical core from process ticks for surviving processes, excluding children that exit during a window. Small values have coarse resolution. Reported VRAM can double-count shared allocations. Graphics-engine milliseconds can overlap. Neither GPU time nor the number of submitted actions measures input latency.

- **Core** includes GNOME Shell with Mutter or the Luma compositor and GPUI panel with Dock.
- **Client** measures the separate Notes process. Its proportional memory depends on libraries shared with the shell.
- **Session** includes the private Luma login scope, its waiting launcher, private bus, portals, accessibility helpers and any client. The GNOME column covers the whole user slice and adds the test client once. That slice includes other user services. These totals describe different login environments. Use the core comparison to evaluate the shell itself.

One launch per desktop, different user services, startup work, wallpaper, output formats, extensions and feature coverage limit attribution. The test measures a short idle period and one narrow application workload. Repeat with alternating launch order, settled logins, matched applications and longer traces before drawing general conclusions.

Use the following command at the repository root to regenerate the medians. Each directory should contain three CSV files from the sampler. The report rejects missing or duplicate windows.

```sh
cd experiments/compositor/measurements/desktop
python3 ../../../../tools/desktop_results.py real1 netbase finalnet hidpiready dockready fontready alertsready paceready
```

## Observations

Raw samples are available for [GNOME](../experiments/compositor/measurements/desktop/real1/) and [Luma before the change](../experiments/compositor/measurements/desktop/netbase/). The original Luma compositor SHA-256 starts with 15bb7743557f and the identical Notes binary in both runs starts with 7eacc74c6200.

| Scene | Core PSS MiB | Notes PSS MiB | Session PSS MiB | Core CPU % | Session CPU % | Core VRAM MiB | Session VRAM MiB | Session graphics ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| GNOME empty | 158.76 | 0 | 596.42 | 0.332 | 0.663 | 167.55 | 183.75 | 1.25 |
| Luma empty | 81.47 | 0 | 102.29 | 0 | 0 | 85.19 | 85.19 | 0 |
| GNOME Notes | 153.19 | 49.11 | 622.31 | 0.133 | 0.464 | 187.40 | 224.75 | 0 |
| Luma Notes | 69.31 | 32.97 | 123.01 | 0 | 0 | 94.02 | 115.17 | 0 |
| GNOME sidebar | 153.11 | 49.15 | 622.10 | 0.595 | 1.289 | 187.40 | 224.75 | 58.39 |
| Luma sidebar | 69.34 | 33.04 | 123.10 | 0.200 | 0.599 | 94.02 | 115.17 | 61.41 |

The original Luma core consumed about 49% less proportional RAM at startup in this run. The sum of the median core and client PSS with Notes open was 102.28 MiB for Luma and 202.30 MiB for GNOME. During sidebar motion Luma's core spent more time on the graphics engine (15.75 vs 8.76 ms per ten seconds) despite lower CPU usage. Check damage propagation and glass passes on client updates next. No claim about overall desktop latency follows from this test.

## Finder, network settings and automatic output selection

The first [network build](../experiments/compositor/measurements/desktop/finalnet/) measured 80.96 MiB for the core at startup. After fixing the high-density lens source, the [second build](../experiments/compositor/measurements/desktop/hidpiready/) measured 80.71 MiB at startup, 68.78 + 33.46 MiB with Notes and 0.200% core CPU during sidebar changes. The private session scope measured 101.56 MiB at startup, 122.89 MiB with Notes and 122.99 MiB, 0.599% CPU and 58.14 graphics ms in the motion window. Session VRAM remained at 85.19 and 115.17 MiB. The changes are within the variation between launches. These runs use updated binaries and the same workload. Finder and Settings are closed during sampling.

The compact GPUI build took 54.5 s on a warm cache. The executable grew from 26,144,912 to 26,404,560 bytes. The compositor grew from 5,199,832 to 5,252,848 bytes. Both use unchanged dependency manifests. The final executables have SHA-256 prefixes 1d88d0122702 (compositor) and 2e648a56db41 (GPUI). Linux ARM64 dependency trees resolved offline. Cross-compilation and hardware verification are outstanding.

## Dock and typography

The [dock2 run](../experiments/compositor/measurements/desktop/dockready/) used the same HDMI workload as hidpi1. The executable SHA-256 prefixes are b9916cf7495a for the compositor (5,244,304 bytes) and 50ac108256ae for compact GPUI (26,534,952 bytes). The warm compact build took about 56 seconds. Dependency manifests stayed unchanged.

| Scene | Core PSS MiB | Notes PSS MiB | Session PSS MiB | Core CPU % | Session CPU % | Core VRAM MiB | Session VRAM MiB | Session graphics ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Empty | 82.37 | 0 | 103.22 | 0 | 0 | 86.19 | 86.19 | 0 |
| Notes | 69.86 | 37.41 | 127.91 | 0 | 0.067 | 95.03 | 116.17 | 0 |
| Sidebar | 69.89 | 37.51 | 128.04 | 0.200 | 0.599 | 95.03 | 116.17 | 58.50 |

Session PSS increased by 1.66 MiB at startup and 5.02 MiB with Notes versus hidpi1. The Notes process mapped several unused Inter Display styles. Check which pages can be avoided while keeping identical text. Core graphics time during sidebar changes was 12.72 ms per ten seconds. This workload does not measure Dock animation or Finder browsing. The original GNOME run used the previous Notes executable.

### Loading only the requested typeface

The [font1 run](../experiments/compositor/measurements/desktop/fontready/) kept the dock2 compositor and changed only the compact GPUI build. Use `LUMA_LAZY_FONTS=1 python3 tools/build_gpui_lab.py` to reproduce the opt-in experiment. The temporary patch looks for one upright face with the exact family, width and weight. It preserves GPUI's original path for fallback chains, missing or ambiguous results, slanted styles and fonts without the required glyph. Neither the system font directory nor the registry is modified.

| Scene | Core PSS MiB | Notes PSS MiB | Session PSS MiB | Core CPU % | Session CPU % | Core VRAM MiB | Session VRAM MiB | Session graphics ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Empty | 75.27 | 0 | 96.21 | 0 | 0 | 86.20 | 86.20 | 0 |
| Notes | 66.03 | 31.03 | 117.78 | 0 | 0 | 95.03 | 116.18 | 0 |
| Sidebar | 66.03 | 31.14 | 117.89 | 0.200 | 0.599 | 95.03 | 116.18 | 58.29 |

The private session saved 7.01 MiB at startup and 10.13 MiB with Notes compared to dock2. In Notes the only Inter faces with resident pages were Regular, SemiBold and Display SemiBold. The [pixel comparison](../tools/compare_hdmi.py) reported zero changes in both HDMI scenes outside the clock. A separate 2560 × 1600 Spanish preview at 2× matched below the menu bar. Other scripts, variable fonts, more complex documents and cold starts need further coverage. During sidebar changes the core used 12.70 graphics ms per ten seconds. The compact client (SHA-256 prefix 258958a55c79) measured 26,536,488 bytes and took 55.77 s to build with warm dependencies. Keep this trial opt-in pending broader tests and an upstream review.

## Local notifications

The [alerts1 samples](../experiments/compositor/measurements/desktop/alertsready/) use the same font experiment with a local Notification Center in the panel. The center was closed during these measurements. The effects test controls were enabled. The compositor (880ef29bb3fa) measured 5,244,784 bytes and the client (ef1e9e3487f7) 26,789,904 bytes. Warm release builds took 4.46 s and 61 s respectively. No new dependencies or processes were introduced.

| Scene | Core PSS MiB | Notes PSS MiB | Session PSS MiB | Core CPU % | Session CPU % | Core VRAM MiB | Session VRAM MiB | Session graphics ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Empty | 76.86 | 0 | 97.75 | 0 | 0 | 86.19 | 86.19 | 0 |
| Notes | 66.74 | 30.57 | 117.99 | 0 | 0 | 95.03 | 116.17 | 0 |
| Sidebar | 66.78 | 30.67 | 118.13 | 0.200 | 0.599 | 95.03 | 116.17 | 58.27 |

Private session PSS was 1.54 MiB higher at launch and 0.21 MiB higher with Notes than font1. The two HDMI scenes still matched outside the clock. The core consumed 12.77 graphics ms during the sidebar workload, compared with 8.76 for GNOME Shell. The core and client median PSS sum was 97.31 MiB with Notes, compared with 202.30 MiB for the earlier GNOME run. Neither comparison controls for all application or feature differences. These measurements do not characterize an open history, real incoming notifications or idle drain over a full day.

### Glass, shadows and Dock motion

After the three standard scenes we ran [the effects trace](../experiments/compositor/measurements/desktop/alertsready/effects.txt) on the physical monitor. Each movement phase requests 60 moves/s for ten seconds, with Notes crossing behind the Dock. This sampler counts the compositor, panel and Notes, including CPU from waited-for child processes. GPU figures below are for the compositor alone.

| Effect | Presentations | Compositor graphics ms | Median / p95 interval ms |
|---|---:|---:|---:|
| Off | 600 | 199.20 | 13.34 / 26.68 |
| Shadows | 601 | 251.98 | 13.34 / 26.68 |
| Glass | 600 | 244.74 | 13.34 / 26.68 |
| Both | 600 | 291.83 | 13.34 / 26.68 |

Both effects together added about 0.154 ms of compositor graphics work per presentation in this trace. A clock update can cause an additional presentation. KMS intervals include the 60 Hz request cadence on a 75 Hz output. They do not measure input latency. In a separate ten-second Dock sweep at four targets per second we saw 242 presentations with a median interval of 40.02 ms. There were no additional presentations in a subsequent six-second quiet window.

## Dock frame pacing

The Dock never takes keyboard focus. GPUI 0.3.0 applies a 33,333 µs minimum interval to inactive windows by default. The pace1 build sets the Dock's `inactive_frame_interval` to `None`, leaving thermal limits, power policy and Reduce Motion intact. The compositor is unchanged from alerts1. The compact GPUI executable (827ad67c394c, 26,789,904 bytes) built in 57.81 s on a warm cache.

On the same physical HDMI output, run `python3 experiments/compositor/measure-effects.py "$log" --dock-only` from the project root in an isolated effects lab with Notes in front. Each ten-second window alternates four target changes per second over four pinned apps. The clock stays enabled. The table shows medians over three windows. Each sample sums the panel, compositor and Notes, excluding the supporting services. GPU time is the sum of reported graphics engine work, which can overlap.

| Build | Presentations / 10 s | Interval p50 / p95 ms | CPU % of one core | PSS MiB | VRAM MiB | Graphics ms / 10 s | Graphics ms / presentation |
|---|---:|---:|---:|---:|---:|---:|---:|
| [alerts1](../experiments/compositor/measurements/desktop/alertsready/dock.txt) | 242 | 40.02 / 80.03 | 2.098 | 97.90 | 116.17 | 118.12 | 0.488 |
| [pace1](../experiments/compositor/measurements/desktop/paceready/dock.txt) | 561 | 13.34 / 80.03 | 4.396 | 98.70 | 116.17 | 234.97 | 0.419 |

The faster animation uses more CPU and GPU while moving. It presents 2.32 times as many frames in this trace. The p95 still includes pauses between animations. KMS intervals include any idle time and cannot establish a sustained frame rate or input latency. Once the pointer left the Dock, the pace1 presentation counter remained at 1,751 for six seconds. The empty capture matched exactly outside the clock. One pixel changed by a single channel level in the hover capture.

The [pace1 session](../experiments/compositor/measurements/desktop/paceready/) ran the Dock sweep after the empty-desktop measurement and before the Notes and sidebar samples. The control had already completed the full effects sweep when we repeated its Dock test. This order can affect warm caches and PSS. The empty core used 77.89 MiB and the private session used 98.75 MiB. With Notes the core and client used 67.53 + 31.16 MiB, and the private session used 119.33 MiB. Both idle scenes recorded median core and session CPU of zero at the sampler's resolution. During sidebar changes core CPU was 0.200%, session CPU 0.599%, core graphics time 12.88 ms and session graphics time 58.47 ms per ten seconds. Reported session VRAM was 86.19 MiB empty and 116.17 MiB with Notes. The [Notes capture](screenshots/2027-01-01-cadence/ab-paceready-notes.png) matched the control outside the clock.

## External notifications

On January 1, 2027, we repeated the HDMI protocol above with the original sky, the same compositor and compact Vulkan clients. Compare [before](../experiments/compositor/measurements/desktop/zbase) (b396189) with [receiver enabled](../experiments/compositor/measurements/desktop/zbus1). Each row uses three samples. The idle receiver had no incoming traffic during the samples.

| Scene | Core PSS MiB before → after | Session PSS MiB before → after | Session CPU % before → after |
| --- | --- | --- | --- |
| Empty | 77.06 → 76.04 | 98.00 → 96.97 | 0.000 → 0.000 |
| Notes | 66.89 → 66.57 | 118.89 → 119.42 | 0.000 → 0.067 |
| Sidebar toggles | 66.92 → 66.60 | 119.02 → 119.55 | 0.599 → 0.499 |

The GPUI executable grew from 26,789,904 to 26,921,744 bytes. Empty graphics memory was 86.19 MiB with the receiver. Dock motion p50/p95 flip intervals changed from 13.34/70.69 to 13.34/79.36 ms, including pauses. One boot per build cannot establish a speedup. A separate physical notify-send check returned ID 1. Replacement, close signals and timeout tests used the private virtual preview.

## Native appearance

Same HDMI mode, original wallpaper, compact Vulkan client, optional notification service, lazy font loading and ordinary GLES compositor. The [first pass](../experiments/compositor/measurements/desktop/zglass1/) used text symbols for window controls. The [second pass](../experiments/compositor/measurements/desktop/zglass2/) changed those three symbols to embedded vector paths. SHA-256 prefixes are b99b2e89a32f for both compositors, de597ae19310 and e71851b815de for the clients. The second client measured 27,074,840 bytes, the compositor 5,272,120 bytes. The warm compact build took 124 seconds under storage pressure. No packages were added.

| Run | Empty core / session MiB | Notes client / session MiB | Sidebar core / session CPU % | Sidebar core / session graphics ms per 10 s |
| --- | --- | --- | --- | --- |
| zbus1 | 76.04 / 96.97 | 32.13 / 119.42 | 0.200 / 0.499 | 12.86 / 58.24 |
| zglass1 | 80.66 / 101.56 | 46.74 / 137.75 | 0.200 / 0.599 | 14.47 / 58.83 |
| zglass2 | 69.43 / 90.36 | 32.70 / 119.12 | 0.200 / 0.699 | 20.30 / 68.21 |

Notes had resident Noto CJK mappings after the first test. They were absent from the leading mappings after the second. Text fallback remains enabled. The HDMI Notes captures matched pixel for pixel outside the clock with the pointer away from the controls. Empty session VRAM was 86.19 MiB in zglass2 and rose to 118.17 MiB with Notes. The new sidebar requires more graphics work. Investigate damage when the sidebar is hidden. The Dock sweep in both appearance trials recorded a median 13.34 ms and p95 93.37 ms between flips, including pauses.

**Limitations.** An orphaned launcher from an earlier test was using approximately one CPU core outside the sampled scope during zbase, zbus1 and zglass1. We verified the old working directory and absence of children and stopped it before zglass2. This and low free space confound comparisons, especially frame pacing. Avoid attributing the whole PSS change to the symbols alone. The earlier GNOME run used a different Notes binary and service set.

## Application browser

[appsready samples](../experiments/compositor/measurements/desktop/appsready/) on the same Magnolia HDMI output, 1920 × 1080, 75 Hz, 1×, original sky and build options as zglass2. SHA-256 prefixes are fe71d72a677c (GLES compositor, 5,259,912 bytes) and d0bb7410ad0c (compact GPUI, 27,143,920 bytes, 69 s warm build). No new packages. The sixth Dock pin increases the always-visible surface. Compare medians of three intervals within one boot per build. The range within a boot can exceed the difference between builds.

| Build and scene | Core PSS MiB | Session PSS MiB | Session CPU % of one core | Session VRAM MiB |
| --- | ---: | ---: | ---: | ---: |
| zglass2 startup | 69.43 | 90.36 | 0.000 | 86.19 |
| appsready startup | 74.23 | 95.19 | 0.000 | 87.23 |
| zglass2 Notes | 65.69 | 119.12 | 0.000 | 118.17 |
| appsready Notes | 65.56 | 119.35 | 0.000 | 119.21 |
| appsready Notes and Applications | 61.76 | 159.66 | 0.067 | 171.18 |

The grid was opened after the effects sweep. Run `measure-session.py SERVER_PID applications` three seconds after opening with Notes still visible. The client column groups both GPUI clients. The separate 10-second sample put the browser alone at 49.28 MiB PSS and 41.14 MiB VRAM. Closing the grid ended that process. Shared pages change attribution with each client. The observed 40.31 MiB session increase includes other changes since the Notes reading. Check image decoding and graphics buffers separately before assigning causes.

The sidebar workload used 0.699% session CPU in both builds and 62.46 ms of graphics work per ten seconds in appsready versus 68.21 in zglass2. The Dock sweep kept a 13.34 ms median and 93.37 ms p95 including pauses. Combined panel and compositor CPU rose from 5.495% to 5.795% of a core. The same four pin positions now include Applications. A single Applications request produced 20 KMS flips in the next three seconds, the last at +274 ms. These timestamps include panel responses and process startup. They cannot identify the first usable frame or input latency.

## Running applications and move requests

[Raw samples](../experiments/compositor/measurements/desktop/running2/) from the ordinary HDMI build with the optional menu lab disabled. Same display, 1×, original sky, font and notification flags as appsready. SHA-256 prefixes are 1aa1e113bd31 for the 5,271,704-byte compositor and f4518d977921 for the 27,197,984-byte client. The warm compact client build took 63 seconds. The separate menu discovery compositor measured 5,416,128 bytes (0cc4b8c38e62). No physical timing claims for that optional variant.

| Build | Startup core / session MiB | Notes client / session MiB | Session VRAM empty / Notes MiB | Sidebar session CPU % / graphics ms per 10 s |
| --- | ---: | ---: | ---: | ---: |
| appsready | 74.23 / 95.19 | 33.06 / 119.35 | 87.23 / 119.21 | 0.699 / 62.46 |
| running2 | 78.75 / 100.45 | 31.48 / 121.76 | 87.23 / 119.21 | 0.699 / 66.84 |

Startup session PSS increased by 5.26 MiB and Notes session PSS by 2.41 MiB. Both runs recorded a median 0.000% session CPU in the two idle scenes. The Dock sweep used 5.795% combined compositor and panel CPU in both runs. Median flip gaps were 13.34 ms and p95 was 93.37 ms including pauses. Disk pressure was relieved between builds. These numbers come from one boot per version and three samples per scene. They measure the base cost with no external windows. Measure multiple applications and decoded icons separately. Investigate PSS variability and graphics work before attributing a cause.
