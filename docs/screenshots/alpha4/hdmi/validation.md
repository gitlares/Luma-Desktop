# Alpha 4 on a physical HDMI display

January 2, 2027 · Magnolia · Ryzen 5 5500 · Radeon RX 6500 XT · HDMI-A-1 at 1920 × 1080, 74.973 Hz, 1×.

The installed desktop upgraded from 0.1.0+git202701020632.0b798ed to 0.1.0+git202701020725.alpha4 through Development, with the previous package retained. The independently packaged OS layer was absent on this Ubuntu host. GNOME and the default login were left in place. These tests used a disposable local account environment on tty8 and a private bus. The physical compositor scanned out directly to HDMI. The lab input socket supplied deterministic input and KMS captured frames outside the measured intervals. No remote viewer or nested compositor drove the session.

## Functional evidence

- Compare [Alpha 3](a3/edited.png) with [Alpha 4](a4/edited.png). Confirmed the saved text on disk, terminated the test Notes process, then [verified the text after restart](a4/reopened.png). Command+Q dismissed the visible window but left the process running. This needs review. Power loss and session recovery were outside this test.
- [Trazo filters](a4/filters.png) selected three whole words regardless of case. [Replace All](a4/replace.png) kept the embedded match in “contraluz” intact. [Undo](a4/undo.png) restored all three matches.
- [Software Update](a4/update.png) showed Development, installed Alpha 4, release notes and Alpha 3 as the restore option using the actual installed status. No downgrade was performed.
- [Desktop](a4/idle.png) and [magnified Dock](a4/middle.png). The private session bus logged an inotify resource warning. Desktop startup and the tested flows completed. Portal integration was not evaluated.

## Measurement method

The first Alpha 3 run overlapped another virtual compositor for part of the measurement. Shared pages changed the PSS attribution. Its [80.47 MiB reading](a3/idle.txt) is excluded. The idle and motion comparison uses the repeat from the verified Alpha 3 rollback package extracted into its own directory, with only the launcher path redirected. Alpha 4 ran from the installed package. Both used fresh test homes and the same output. The compositor binaries had identical SHA-256 values.

Values sum the panel and compositor, plus the Notes client when open. They exclude GNOME, the login manager, helper services and the rest of the OS. PSS is proportional system memory. VRAM sums per-process DRM client counters, which can include shared allocations. Each stationary sample covers 10 seconds with one-second sampling and per-process medians. CPU uses process ticks as a percentage of one core, so a zero can hide very short activity.

Three pairs of six-second stationary and moving Dock samples followed. The pointer traversed the center ±125 pixels at 150 events/s. Motion results use the median of the included process sums. Flip intervals come from KMS presentation timestamps during motion, not input latency. Measurements are descriptive and cannot establish statistical significance.

## Results

| Scenario | Alpha 3 PSS (MiB) | Alpha 4 PSS (MiB) | Alpha 3 VRAM (MiB) | Alpha 4 VRAM (MiB) | Alpha 3 CPU | Alpha 4 CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Idle](a3repeat/idle.txt) → [retest](a4/idle.txt) | 99.26 | 98.97 | 69.41 | 69.41 | 0.00% | 0.00% |
| [Notes](a3/notes.txt) → [retest](a4/notes.txt) | 121.84 | 119.92 | 101.38 | 101.37 | 0.00% | 0.00% |
| [Dock motion](a3repeat/dock.txt) → [retest](a4/dock.txt) | 101.54 | 99.93 | 69.42 | 69.41 | 7.91% | 7.66% |

The other virtual compositor returned during the third motion run of the Alpha 3 repeat. Excluded that pair and the subsequent repeat Notes samples, including the one named notes-solo where another compositor appeared before the end. Used the original post-motion Alpha 3 Notes sample after the first virtual session exited. Notes content differs by design between the old demo notebook and the new empty notebook. Small differences cannot establish a speedup or a memory saving.

Alpha 4 produced no flips during any of the three stationary Dock intervals. During motion the median interval was 13.338 ms and p95 was 13.339 ms in each run, matching the Alpha 3 repeat. No measured motion interval exceeded 20 ms. The movement lasted 6.1 seconds per run, while CPU and memory sampling covered approximately 6 seconds. Raw third-column flip intervals are in milliseconds. The gfx_ms column measures cumulative graphics engine time per process over the sample.

The MacBook received the verified desktop and OS packages on its persistent USB overlay. Its running session stayed open. This report contains no MacBook performance or reboot results. Stable stayed on Alpha 3.
