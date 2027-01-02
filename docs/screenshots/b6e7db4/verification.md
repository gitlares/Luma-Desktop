# Luma Desktop b6e7db4

The signed update contains luma-desktop and luma-os 0.1.0+git202701020301.b6e7db4.
All builds and tests ran locally. The MacBook accepted the signed index and
simulated upgrading those two packages from 9ebbc6c with no additions or removals.
This check did not install anything.

## Physical session

Magnolia, Ubuntu 26.04 LTS, Radeon RX 6500 XT, HDMI 1920 × 1080 at 75 Hz, 100%.
[Idle](idle.png) · [Dock](dock.png) · [Notes](notes.png) · [Notes and Calculator](calculator.png)

One fresh session per version. Each used its packaged binaries, the same
background and the same scripted search, pointer movement and Notes actions.
The exercised compositor, panel and calculator matched the extracted package
by SHA-256. PSS includes the whole session. CPU is a percentage of one core.
VRAM refers to the entire card. Compare the session rows of [observations.csv](observations.csv),
lprev1 (9ebbc6c) and lship1 (b6e7db4).

| Observation | 9ebbc6c | b6e7db4 |
| --- | ---: | ---: |
| Initial PSS, MiB | 114.41 | 115.12 |
| Notes open, MiB | 134.30 | 135.05 |
| Notes and Calculator open, MiB | unavailable | 172.04 |
| Dock magnification PSS, MiB | 116.15 | 116.85 |
| Dock CPU, % | 6.332 | 6.333 |
| Dock card VRAM, MiB | 175.82 | 175.82 |
| Dock median presentation interval, ms | 13.335 | 13.334 |
| Dock p95 interval, ms | 13.581 | 13.607 |

Dock values use the median of five six-second sweeps at 75 pointer events per
second. Initial and post-sweep idle samples recorded zero presentations over
two seconds each. These short samples cannot establish long-term idle CPU,
a zero dropped-frame rate or a statistically significant speed change.

## Virtual Wayland checks

Magnolia, 1920 × 1080. The packaged desktop passed the two-output probe
including mode changes, mirroring and automatic rollback. The single-output
100% replay [reordered Finder](reorder-target.png), [removed it](remove-target.png),
kept the launcher, [opened Calculator](launched.png) and
[restored the saved order](after-restart.png). Sound was disabled during replay.

Keyboard input 12 + 3 × 4 produced 24 at [100%](calculator-100.png),
[125% in Spanish](calculator-es-125.png) and [200%](calculator-200.png).
The first two images use the pre-packaging build. The last uses the staged
package. The calculator fits above the Dock at double scale.

## Known limitations

Software Update still uses a terminal for interactive installation. The
background check is separate from package configuration. The session still
has a lab exit on F12. Save work and avoid sending F12 until that shortcut
is removed. Interactive resizing and multimedia keys remain outstanding.
