# Luma Terminal · opt-in Wayland experiment

The separate Cargo root keeps the Rust emulator and PTY out of the panel.
Both programs build the same local luma-ui library containing the window
controls. Terminal uses its Command action table and leaves physical Control
to the foreground program. Closing the only window ends this test session.
Use a disposable shell. There is no confirmation for running jobs yet.

## Run

From this directory, using the Linux GPUI build prerequisites and Rust 1.101.0:

```sh
cargo fetch --locked --target x86_64-unknown-linux-gnu
python3 review.py
cargo test --locked --profile compact -j4
cargo build --locked --profile compact -j4
./target/compact/luma-terminal
```

Run the last command inside Wayland. In the new shell, run the included
`smoke.sh` by absolute path. Check the accented text, dimensions and inline
Luma mark. Resize and repeat. Drag over the output and use Command+C and
Command+V to paste into a harmless prompt. Interrupt `sleep 30` with
Control+C. Check that `exit` closes both the shell and the test client.

For Dock tests, put the executable beside the lab's luma-gpui binary and
set `LUMA_NATIVE_TERMINAL=1` for that panel only. Without the flag or the
binary, the existing launcher still opens Ptyxis. The optional desktop
entry needs luma-terminal on PATH and the original assets/brand/terminal.svg
installed as org.luma.Terminal.svg in hicolor/scalable/apps. Run the build
and session in a private checkout. Never replace a running executable.

## Scope

- Bash through the user's default PTY shell, resize propagation, foreground
  and background colors, reverse video, scrollback, mouse selection, copy,
  paste and a steady cursor. The initial window uses 80 columns by 24 rows.
- Single-frame iTerm2 inline PNG and JPEG files when the emulator retains
  encoded bytes. The GPUI bridge rejects files above 4 MiB or 4 megapixels.
  These limits apply after parsing, not to the engine's internal allocations.
  Use trusted test output only. Sixel, raw RGBA, animation, image eviction
  under pressure and hostile input require more work before general release.
- Missing tabs, marks, profiles, full accessibility, IME composition, complete
  keyboard and mouse reporting, and exact glyph metrics across fonts. A single
  click currently selects one cell. Command+K uses the engine's clear operation.
  The compositor still needs to associate org.luma.Terminal with the pinned
  Terminal slot. Test full-screen programs and remote shells separately.

## Dependencies and redistribution

The engine and PTY are pinned to the same [MIT upstream revision](https://github.com/wezterm/wezterm/tree/5bd1a6af071cb65279e1bd0bd2aa2b455adb0050).
Cargo also locks finl_unicode from Git. Keep the upstream MIT and Unicode
notices, including the Unicode data terms for wezterm-bidi and finl_unicode.
Retain all applicable license texts and notices, review the MPL-2.0 source
obligations for option-ext and use the Apache alternative for self_cell.
The inventory records declarations and provenance. It is not a binary
redistribution clearance. No third-party binaries are included here.

The separate linux.tsv is generated with `python3 review.py --print` after a
manual review of changes. Compare with the panel inventory using the same
Linux target. The official Git source downloads submodules at build time.
This experiment does not require installing the WezTerm desktop, a daemon
or a Lua configuration. It still uses system fonts, Wayland and GPU drivers.

## Physical test protocol

Magnolia, 1 January 2027, Ubuntu 26.04.1 LTS, physical HDMI at 1920 × 1080,
74.973 Hz, scale 1, on-demand Notes. No viewer. Stock compact GPUI panel
and monitor/menu-lab compositor in every run. The disposable account
environment had Bash, the same prompt and an 80 × 24 terminal grid. The
windows use each application's own font and decorations. Ptyxis needed the
normal runtime directory and an absolute Wayland display path to start its
agent. The relative private socket alone produced a failed shell and that
run was excluded.

Two boots per variant. First Ptyxis, initial prototype, initial prototype,
Ptyxis. Then alternate the plain-row optimization with and without the
renderer trial twice. Report arithmetic means. The launch clock starts at
the panel request and ends when Bash writes a ready marker in its startup
script (4 ms polling in the test driver only). This does not measure the
first visible frame. Each CPU sample is six seconds, as a percentage of one
logical core. Use measurements/sample.py from the parent directory. It reads
tick counters including waited-for children, median PSS and per-client DRM
counters. The active sample includes the workload generator when Bash reaps it.
Run the following in the shell for 300 flushes over five seconds.

```python
import time
start = time.monotonic()
for i in range(300):
    time.sleep(max(0, start + i / 60 - time.monotonic()))
    print(f"{i:04}   Luma Terminal   0123456789   0123456789   0123456789", flush=True)
```

The renderer trial applies the same private GPUI 0.3.0 renderer edits as
tools/build_gpui_lab.py with lazy faces enabled, including Vulkan only,
smaller starting buffers and a 512-pixel atlas. Use the modified renderer
as a Cargo path patch in a disposable copy. Verify that the only changed
source is gpui_renderer_wgpu 0.3.0. The checked-in lock builds the stock
renderer. Both clients use the same hardware GPU.

| Client group including Bash and any PTY agent | Ptyxis | Initial | Plain rows | Plain rows + GPU trial |
|---|---:|---:|---:|---:|
| Shell ready (ms) | 242.48 | 116.35 | 110.21 | 108.07 |
| Idle PSS (MiB) | 60.78 | 57.08 | 57.58 | 47.87 |
| Idle CPU (%) | 0.083 | 0 | 0 | 0 |
| Output CPU (%) | 5.07 | 6.66 | 6.41 | 6.41 |
| Output PSS (MiB) | 61.03 | 59.67 | 60.08 | 48.35 |
| Reported VRAM (MiB) | 12.88 | 23.91 | 23.91 | 19.91 |
| Client GPU work during output (ms) | 115.62 | 76.17 | 74.91 | 74.37 |
| Whole-output KMS interval p99 (ms) | 26.677 | 26.677 | 26.677 | 26.677 |
| Whole-output idle flips in six seconds | 28–29 | 0 | 0 | 0 |
| Executable bytes | — | 25,787,328 | 25,792,192 | 25,236,720 |

With panel and compositor included, output CPU was 7.49, 8.74, 8.57 and
8.40%. Corresponding graphics work was 146.36, 161.09, 162.40 and 158.69 ms.
These boundaries exclude the session bus, portals and other independent
services. KMS intervals include idle gaps. They do not measure input latency.
Ptyxis blinks its cursor, Luma does not. The two optimized builds had
identical RGB pixels over the terminal window after the second text sweep.
The sampled workload contains text only. The PNG, copy/paste and SIGINT
checks were separate. The GPU trial saves PSS but costs more VRAM and active
CPU than Ptyxis. Keep this opt-in until further profiling.

The default Linux normal-edge Cargo trees contain 500 distinct name/version
pairs for Terminal and 429 for the panel, counting their roots. Respectively
34 and 17 names occur at multiple versions. They are different graphs, so
their difference is not a count of added packages. Both use image 0.25.10.
The locked Terminal inventory includes 538 external entries with build
dependencies. Direct ELF dependencies were libxkbcommon, libc, libgcc_s,
libm and the dynamic loader. Dynamically loaded libraries are additional.
On a populated build cache the trial's last build took 42.12 seconds at
four Cargo jobs. No cold build comparison was made.
