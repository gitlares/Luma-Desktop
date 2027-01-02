# Historical GPUI trials on Magnolia

These results describe two retired experiments. They do not measure the current desktop or qualify a release. Both used the Radeon RX 6500 XT at 1920 × 1080, 75 Hz and 1× scale.

## Native controls and process sharing

The physical comparison used the same compositor and compact GPUI build settings for 456abbf (uibase2) and c82a0a2 (uipost). The disposable profile resolved Inter to Noto Sans. The separate uifinal run was a smoke test. In [summary.csv](summary.csv), memory is in MiB and CPU is a percentage of one core. These are selected session processes, excluding auxiliary portals and the PTY shell.

In the uiscale gallery trial, ten windows in one process used 73.41 MiB of gallery PSS versus 245.58 MiB in ten processes. This supports reusing resources within one application. The gallery does not model failure isolation between unrelated applications.

Only 36 of 49 virtual previews matched exactly outside the clock. See [frame hashes](pairs.csv) and [repeat comparisons](mismatch.csv). Small differences also appeared between repeated runs of the same build. Keep the strict comparison and retest controls individually before adopting them.

## Launcher ownership

The standalone launcher at 3e08bb8 and the panel prototype from the trial recorded in 895c9b0 each ran 100 open/close cycles in a fresh physical session. The [standalone](standalone.csv) and [panel](panel.csv) timings measure an application marker polled every 5 ms. They do not measure presentation or readiness for input.

Median open time fell from 76.52 to 20.46 ms. The [session samples](launcher.csv) sum PSS at the end of each sampling interval. After 100 cycles, the panel retained about 5 MiB above idle, versus less than 0.5 MiB for standalone. One pair of trials cannot distinguish a bounded cache from a leak. Keep the standalone path until repeated runs explain the retention and verify recovery after panel failure.

## Native client boundaries

Run `python3 tools/test_check_ui.py` for synthetic graph tests. With the locked Linux sources cached, `python3 tools/check_ui.py` checks default and all-feature Cargo graphs offline without compiling. It discovers app manifests, rejects dependencies on other apps or experiments and checks local luma-ui and luma-app, Wayland and the resolved GPUI stack. `python3 tools/check_app_lifecycle.py` also checks lockfile checksums and runs Cargo tests.
