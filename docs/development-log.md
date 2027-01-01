# Development log

## 0.1.0 · Magnolia, 31 December 2026

Magnolia is the minimum test machine. Ubuntu 26.04.1 LTS, Ryzen 5 5500, 8 GB RAM, Radeon RX 6500 XT and one HDMI monitor at 1920 × 1080, 75 Hz.

### Physical session

The standalone Smithay compositor drove the monitor on its own virtual terminal. Input devices, presentation events and GNOME Calculator were verified. GNOME remained available on another console. The temporary Ubuntu setup used logind via libseat. The compositor did not link directly to libsystemd, but the installed libseat did. Testing on seatd and without systemd remains open.

[Raw samples](../experiments/compositor/measurements/hdmi/) cover three idle runs of 60 seconds each. One additional Luma run with interaction was excluded. CPU refers to one core.

| Processes | Median PSS, MiB | CPU | Reported VRAM, MiB |
|---|---:|---:|---:|
| GNOME Shell with Mutter | 150.53 | 0.083% | 169.58 |
| Luma compositor and GPUI | 101.57 | 0.033% | 215.80 |

These process samples exclude other desktop services. Shared graphics buffers can appear in multiple processes. The feature sets differ and no KDE comparison has been made. The results do not establish a ranking of complete desktops.

### Virtual experiments

- [Wallpaper attribution](../experiments/compositor/measurements/hdmi/compare.txt) compared three starts per variant with Notes open at 1080p. Using one compositor texture moved median PSS from 86.48 to 67.88 MiB and reported graphics memory from 185.09 to 89.64 MiB. Repeat on physical HDMI before extrapolating.
- [Input probe](../experiments/compositor/latency.py) measured 1,800 synthetic key events across two profiles. P95 ranged from 0.1643 to 0.4435 ms. The maximum of 0.5141 ms includes socket and observer overhead. Physical keyboard-to-display latency is still unknown.
- The English and Spanish shell catalogs passed the fallback and extension tests. Each language passed four pixel comparisons between wallpaper paths on private outputs. See [screenshots](screenshots/README.md) and [reproduction steps](../experiments/compositor/README.md). The physical session was left untouched during these tests.
- The [license inventory](../THIRD_PARTY.md) lists 541 Rust package versions for Linux x86-64. Native distribution review remains open.

Next, test popup focus and shell failure recovery before implementing the [desktop workflows](roadmap.md). Measure frame pacing and inspect actual buffer imports before changing graphics APIs. Test typography with accents, combining marks, small bold text, icons, photographs and gradients at native and fractional scales.

[Original Spanish log](es/bitacora.md) · [Detailed physical report](es/investigacion/06-magnolia-hdmi.md) · [Earlier virtual comparisons](es/investigacion/04-compositor.md)

## Workspaces and panel recovery · physical lab, 31 December 2026 to 1 January 2027

The comparison used release builds on the same HDMI monitor at 1920 × 1080, 75 Hz, scale 1, PC keyboard profile, English UI, default compositor wallpaper texture, private bus and a fresh Notes window. GNOME remained on another virtual terminal. No preview, foreground interaction or screenshot readback was used during the samples. Both launchers used the same private D-Bus setup. Earlier runs with a shared bus are excluded.

Each row reports the median of three consecutive 60-second runs on one boot of each build. The sampler records PSS and DRM memory per process, then we sum the per-process medians for each interval. CPU is a percentage of one core with the same summation after rounding. Graphics buffers may be counted by multiple clients. Settings, external apps and host services are excluded. See the [raw input](../experiments/compositor/measurements/hdmi/workspaces/).

| Physical build | Included processes | PSS MiB | CPU | Reported VRAM MiB | Presentations per minute |
|---|---|---:|---:|---:|---|
| a0b8b35 | compositor + combined GPUI | 81.37 | 0.033% | 114.83 | 2, 2, 2 |
| 8aaa382 | compositor + panel/Dock + Notes | 104.05 | 0.034% | 115.16 | 4, 2, 2 |

The added 22.68 MiB PSS (27.9%) is a regression against Luma. The implementation now has a second GPUI client, along with workspace and shell changes. Isolate these costs in a future physical comparison. CPU differences are too small to distinguish from timer granularity. A separate 12-second snapshot with Settings, Ptyxis and Calculator open is recorded in active-set.txt. It is not a like-for-like idle benchmark. Previous GNOME Shell results are a reference only. Full desktop sessions, peak memory, GPU work under load and hotplug recovery still need separate tests.

### Functional checks

- A temporary input device sent PC-profile key events through libinput to the physical session. With Ptyxis, Calculator and Notes in that order, holding Command and tapping Tab twice selected Calculator then Notes. Only releasing Command brought Notes forward. The switcher groups client and app ID on the current space. It has limited icons for external apps and only the first 12 candidates have a visual representation.
- After editing a test note, a controlled SIGTERM replaced the panel and Dock. The compositor, Notes, Calculator and terminal processes survived. The interior 828 × 500 pixel region at (546, 270) matched exactly before and after recovery.
- Moved Calculator to desktop 2, returned to desktop 1, then observed 100 alternating workspace transitions in the compositor log after 100 Control + arrow key sequences. No application exited. No physical keyboard-to-photon latency claim follows from these tests.
- Ptyxis needed the normal user runtime directory and an absolute Wayland socket path. GNOME Terminal failed while loading a GTK icon in the isolated profile. Do not claim support for every Linux terminal. The demo's private profile is not yet a complete login session.
- Revision 998132a keeps Notes alive when its last window closes, fixes small Dock icon contrast and constrains popup placement. The disposable lab verified reopening an edited note, the Calculator menu near the right edge, Escape, Dock resizing and date visibility. Notes remain temporary if the Notes process or session ends.

See the [HDMI archive](screenshots/README.md), [freedesktop.org audit](freedesktop-audit.md) and [GTK/KDE integration notes](gtk-bridge.md).

A separate 60-second physical check of revision 998132a with the same initial scene measured 102.51 MiB PSS, 0.034% of one core, 115.15 MiB of reported VRAM and two presentations. This check is stored separately from the three-run comparison. All four isolated visual comparisons passed in both English and Spanish with the split processes. These comparisons check pixel equivalence only.
