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
