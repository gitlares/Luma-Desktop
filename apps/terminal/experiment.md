# Luma Terminal · native Wayland terminal

The separate Cargo root keeps the Rust emulator and PTY out of the panel.
Both programs build the same local luma-ui library containing the window
controls. Terminal uses its Command action table and leaves physical Control
to the foreground program. Closing the only window ends this test session.
Use a disposable shell. On Unix the confirmation checks the foreground
process group. It cannot detect detached or background jobs or unsaved
state in the shell itself.

## Run

From this directory, using Rust 1.101.0, the Linux GPUI build prerequisites,
DejaVu Sans Mono and, on GNU/Linux, glibc 2.36 or later for pidfd_open:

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

The Dock opens this terminal when the executable is beside luma-gpui or
on PATH. It opens Ptyxis when the executable is missing or fails within
five seconds. Set `LUMA_NATIVE_TERMINAL=0` for the panel to use Ptyxis. The optional desktop
entry needs luma-terminal on PATH and the original assets/brand/terminal.svg
installed as org.luma.Terminal.svg in hicolor/scalable/apps. Run the build
and session in a private checkout. Never replace a running executable.

## Standalone layout

The regular Cargo build needs only this crate and ../../crates/luma-ui
from this repository. It can run on a Wayland session without the panel,
Dock, compositor or any Luma-specific environment. The optional Vulkan lab
builder uses tools/build_gpui_lab.py. The smoke script uses the Luma logo
in assets/brand. Neither is required at runtime. Install the desktop entry
in the XDG applications directory to make it discoverable.

### Window and tab controls

- Click + or press Command+T or Control+Shift+T. Each tab owns one PTY,
  one emulator, one shell and an independent selection and history.
  A dedicated reader sleeps on the PTY. All tabs share a bounded queue
  and one GPUI window. Inactive output updates its model without repainting.
- Select a tab by clicking, Command+1 through 9, or Control+Tab. Add Shift
  to Control+Tab to go backwards. Drag a tab across the strip to reorder.
- Use the ellipsis menu or Command+comma to select Midnight, Paper or Ocean.
  The active tab changes and new tabs inherit that preset. The default
  persists in $XDG_CONFIG_HOME/luma-terminal/profile, falling back to
  ~/.config/luma-terminal/profile. Existing sibling tabs retain their colors.
- Command+F or Control+Shift+F searches the active tab. Enter finds the
  preceding match with wraparound. Escape closes the bar. Matching is
  case-sensitive and confined to individual physical lines.
- Control+Shift+C/V copy and paste. Physical Control+C still interrupts.
  Use Control+Shift+W, Close Tab or exit to close just the active tab.
  Command+W depends on the host forwarding it. A compositor close request
  targets the whole window. Escape cancels the foreground process prompt.
- Applications that request mouse tracking receive left-button events,
  motion and vertical wheel steps. Hold Shift to select text instead.
- Drag to select. Double-click a word to select it within a physical row.
  Copy joins soft wraps and preserves explicit line endings. Output keeps
  the top stable row in view during selection or scrollback until history
  eviction. Typing returns to the prompt.

## Scope

- Bash through the user's default PTY shell, resize propagation, foreground
  and background colors, bold, dim, italic, underline, strikethrough,
  conceal, reverse video, scrollback, mouse selection, copy,
  paste and a steady cursor. The initial window uses 80 columns by 24 rows.
- Single-frame iTerm2 inline PNG and JPEG files when the emulator retains
  encoded bytes. The GPUI bridge rejects files above 4 MiB or 4 megapixels.
  These limits apply after parsing, not to the engine's internal allocations.
  Use trusted test output only. Sixel, raw RGBA, animation, image eviction
  under pressure and hostile input require more work before general release.
- Missing marks, custom profile editing, full accessibility, IME composition, complete
  keyboard and mouse reporting, and exact glyph metrics across fonts. A single
  click currently selects one cell. Command+K uses the engine's clear operation.
  Use a compositor with commit 731f2ee for the shared Terminal slot.
  Test full-screen programs and remote shells separately.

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
logical core. Use experiments/gpui/measurements/sample.py from the repository. It reads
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

## Follow-up · Terminal CPU and VRAM, 1 January 2027

Run `python3 build_lab.py` here after fetching the locked Linux packages.
This opt-in tool builds a separate Vulkan executable, runs the Terminal
tests, and leaves the registry and project locks untouched. It requires
the parent repository's build tooling. The ordinary Cargo build keeps
the unmodified GPUI renderer. Only the private build uses the smaller
Vulkan allocation blocks. Keep the GPUI renderer license and notices
described in THIRD_PARTY.md with any redistribution.

The new text path paints plain rows on a single GPUI canvas when the
display scale is integral. The grid already determines their positions.
GPUI still shapes the text and handles font fallback and glyph caching.
Styled and selected text and fractional layouts retain the layout path.
The renderer asks wgpu for device allocation blocks of 4–8 MiB instead of
the 8–64 MiB range used by MemoryUsage on the tested Vulkan backend.
This is an allocation hint. It does not cap texture dimensions, lower image
resolution, change formats, or change presentation latency.

Use the same physical test protocol above. A is the previous Vulkan lab
binary from a67b4e0, B adds batching at 1× and the memory hint, C also
optimizes the client, GPUI and renderer for speed. The panel, compositor
and shell scripts stayed fixed. The two fractional-scale boots are visual
checks only. Compare the complete client rectangle on the same output
using the existing ImageMagick installation, e.g.

```sh
python3 compare.py before.png after.png --rect 42 70 744 532
```

The PNG memory sample is a separate one-second idle sample after printing
the original 1254 × 1254 Luma icon at 14 × 7 cells. It excludes decode time.
The table below uses only the Terminal process (including its threads),
unlike the client-group table above. CPU tick counters have about 0.17
percentage point resolution over six seconds. KMS counts are for the
whole output. Short samples do not establish long-term behavior.

| Measurement (means) | A · previous | B · grid and allocation | C · speed profile |
|---|---:|---:|---:|
| Measured boots | 3 | 2 | 2 |
| Launch to shell marker (ms) | 108.84 | 110.11 | 110.15 |
| Idle CPU (%) | 0 | 0 | 0 |
| Idle flips | 0 | 0 | 0 |
| Idle PSS (MiB) | 46.63 | 46.27 | 47.45 |
| Output PSS (MiB) | 49.19 | 48.74 | 49.85 |
| Output CPU (%) | 5.77 | 5.08 | 4.83 |
| Reported VRAM during output (MiB) | 19.91 | 15.91 | 15.91 |
| Reported VRAM with PNG (MiB) | 39.91 | 29.91 | 29.91 |
| GPU work during output (ms) | 74.56 | 74.54 | 74.65 |
| Whole-output KMS interval p99 (ms) | 26.677 | 26.677 | 26.677 |
| Executable bytes | 25,236,720 | 25,255,408 | 26,383,088 |

Order A/B/B/A/C/A/C. Output CPU samples for A were 5.823, 5.823 and
5.657%, B 5.491 and 4.659%, C 4.659 and 4.991%. The B and C ranges overlap.
C is the current opt-in speed trial. It trades about 0.82 MiB idle PSS
and 1.09 MiB of executable size versus A for lower observed client CPU.
The launch difference falls below one 4 ms marker polling interval.

Including Bash, the panel and compositor, output CPU averaged 8.37, 7.65
and 7.65% respectively. Combined GPU work was 158.45, 158.37 and 165.60 ms.
One C run had 97.53 ms of compositor work versus 84.36 ms in the other.
Do not infer a whole-session GPU improvement. Recheck with longer runs
before replacing the default launcher.

RGB comparisons against A matched for the 744 × 532 client after output,
with the PNG visible and after copy/paste at 1× on both B and C boots.
A and C also matched below the menu bar at 1.5× in the PNG demo.
The same input sequence interrupted sleep with Control+C, left Bash
running, cleared the prompt with Control+L, selected and pasted text, then
closed both processes with exit. The session bus logged an inotify
resource warning on startup across variants. The test did not exercise
file watching. No session defaults or system limits were changed.

## Terminal and Dock · physical follow-up, 1 January 2027

One diagnostic shared the panel’s one-shot startup cleanup with Terminal.
On glibc it returned unused allocator pages from a background task after
two seconds. All trials kept the 2,000-line history,
glyph cache, image resolution and visible grid unchanged.

The Vulkan lab build also changes the Wayland backend in a temporary
directory. The Terminal paints a solid background and rounds the corners
at 15 logical pixels. Declare only the interior rectangle opaque, leaving
a conservative 16 logical pixels on each edge. Small windows get no hint.
Keep this contract in sync with the root fill, radius and any future
translucency or client shadows. Never apply it to the transparent panel.
The backend is the existing Apache-2.0 gpui_platform_linux 0.3.0 from the
locked archive. Preserve its license, change notice and applicable upstream
notices alongside the renderer if distributing a modified build.

### Reproduction

Use the same hardware and measurement driver as above with compositor
70f26c5 and the same rebuilt panel across comparisons. Use separate boots,
wait 2.5 seconds after the Bash marker, sample idle for six seconds, then
sample for 15 seconds using 840 lines at 60 Hz instead of 300. Keep the
PNG and interaction checks outside the timed output phase. Compare the
previous speed binary (b1a461c), startup cleanup alone (diagnostic), both
changes (cleanup and opaque interior) and Ptyxis with its agent. For the
cleanup trial, call the panel’s finish_startup once after activating the
client. Use the original b1a461c builder for cleanup alone. Do not mix
these sums with the shorter six-second graphics counters above.

Terminal PSS includes the Ptyxis agent when applicable and excludes Bash.
Combined figures add Bash, the panel and compositor. Graphics counters
measure accumulated device work per DRM client. Their sum is not wall time,
energy consumption or VRAM. The clients use their own window decorations
and fonts at the same 80 × 24 grid size.

The first short pair overlapped a second graphical session and was
discarded. A longer baseline also showed simultaneous changes in PSS
across all clients (panel 47 MiB instead of 58 MiB idle). Repeat the
baseline twice. Retained order: Ptyxis, cleanup only, both changes, both
changes, Ptyxis, previous, previous. A simulated HDMI reconnect preceded
sampling on the second combined boot. It had one active KMS initialization
and the same 849 output flips as the first. The session bus still logged
an inotify warning. File monitoring was outside the test.

| Mean | Previous | Cleanup only | Both changes | Ptyxis |
|---|---:|---:|---:|---:|
| Boots | 2 | 1 | 2 | 2 |
| Bash ready (ms) | 106.05 | 114.21 | 106.01 | 257.17 |
| Client idle PSS (MiB) | 45.69 | 46.64 | 47.29 | 57.69 |
| Client output PSS (MiB) | 47.29 | 49.08 | 49.70 | 57.93 |
| Client output VRAM (MiB) | 15.91 | 15.91 | 15.91 | 12.88 |
| Client output CPU (%) | 5.40 | 5.46 | 5.40 | 5.36 |
| Client graphics (ms) | 205.23 | 204.44 | 204.10 | 351.73 |
| Compositor graphics (ms) | 235.63 | 227.77 | 152.68 | 72.17 |
| Combined graphics (ms) | 441.05 | 432.21 | 357.14 | 423.90 |
| Combined CPU (%) | 8.16 | 8.33 | 8.13 | 8.43 |
| Combined PSS during output (MiB) | 154.90 | 156.55 | 157.11 | 164.70 |
| Idle flips in six seconds | 0 | 0 | 0 | 10 |

The previous client ranged from 43.75 to 47.62 MiB idle. The cleanup
alone did not establish a RAM saving. The combined trial reduced the
compositor's measured graphics work while keeping client work similar.
All p99 flip intervals were 26.677 ms. Small CPU differences are within
run-to-run variation. Do not infer a battery or frame latency result.

Physical 1× RGB comparisons matched for output, inline PNG and selected
text with paste. At 1.5× the PNG demo matched below the menu bar. The
Dock launched the real client, the yellow button minimized it and another
click restored the original Terminal and Bash PIDs. The same prompt
accepted typed input and exit closed the client. The panel ignores legacy
dynamic pins for org.luma.Terminal to avoid duplicating the built-in slot.

### Allocator checks

A separate set of boots sampled Pss_Anon and Pss_File from smaps_rollup
immediately before idle and after the same output. Previous anonymous
memory was 13,140 and 13,180 KiB idle. With cleanup and opaque interior it
was 13,140 KiB. Limiting glibc to two arenas in the disposable test
environment yielded 13,072 and 13,068 KiB. Most of the apparent difference
in total PSS was file-backed. Neither the allocator override nor the extra
cleanup timer is in the final Terminal. No change to the shell environment
is needed.

### Final lab build · opaque interior and bounded worker pool

Only the temporary Linux Terminal build caps GPUI background workers at
four (upstream minimum two). One worker can block on PTY reads. This
single-window experiment does not change the panel or the default Cargo
build. Retest concurrency before adding tabs or other blocking tasks.

The two instrumented previous boots above and two final boots also used
the 840-line workload. The final panel was rebuilt after removing the
cleanup experiment. The Ptyxis column repeats the two earlier measurements,
not a third pair. Keep the earlier PSS range in mind when interpreting
small total memory differences.

| Mean | Previous | Final | Ptyxis |
|---|---:|---:|---:|
| Client idle PSS (MiB) | 47.39 | 46.99 | 57.69 |
| Client idle anonymous PSS (KiB) | 13,160 | 12,688 | unavailable |
| Client output PSS (MiB) | 49.83 | 49.48 | 57.93 |
| Client output CPU (%) | 5.53 | 5.53 | 5.36 |
| Client VRAM, text (MiB) | 15.91 | 15.91 | 12.88 |
| Client graphics (ms) | 205.41 | 204.81 | 351.73 |
| Compositor graphics (ms) | 238.76 | 150.97 | 72.17 |
| Combined graphics (ms) | 444.17 | 355.78 | 423.90 |
| Combined output CPU (%) | 8.43 | 8.46 | 8.43 |
| Combined output PSS (MiB) | 157.40 | 157.14 | 164.70 |

The final executable was 26,379,504 bytes. The final build phase took
46.85 s on a populated cache with four Cargo jobs. No dependency changes.
Both idle runs recorded zero flips and zero CPU ticks in the client.
PNG VRAM stayed at 29.91 MiB. Output, PNG, paste, fractional demo and
restored window RGB comparisons passed again, as did the physical Dock
sequence, Control+C and shell exit. This remains an opt-in lab profile.

## Independent application and tabs · 1 January 2027

Moved to apps/terminal with crates/luma-ui as the only local Rust dependency.
The two Cargo roots still have their own lockfiles. The standard build needs
neither the lab builder nor a running Luma session. Run ./test_wayland.sh
with the executable path inside a disposable Wayland session to check
startup, PTY geometry and exit. The optional GPUI patches remain lab-only.

### Interaction checks

On Magnolia, the first Nano exit exposed a panic in the engine's
with_phys_lines when its deque wrapped. Rendering, selection and search now
use for_each_phys_line. The regression test scrolls through 2,100 lines and
switches in and out of the alternate screen. The new queue test checks wakeup,
tab identity and EOF delivery. All ten Terminal and 24 panel tests passed.

Physical smoke checks during development on the 70f26c5 compositor:

| Area | Observed | Not covered |
|---|---|---|
| Editors | Vim 9.1 (tiny), Neovim 0.11.6 and Nano 8.7.1 opened and returned to Bash | Editor plugins and long editing sessions |
| TUI | less, htop and tmux opened, drew and exited | Comprehensive mouse and key protocol coverage |
| SSH | OpenSSH exchanged text over a disposable authenticated stdio connection with a PTY, no network listener | Remote hosts, reconnects and latency |
| Profiles | Paper persisted after restart and switching back restored Midnight | Custom fonts, shell and directory per profile |
| Tabs | Ten distinct Bash PIDs, number selection, drag to reorder, search, cancel foreground close and Control+Shift+W | Detaching a tab into another window |
| Dock | Open, minimize and restore with the same Bash and application PIDs | Compositor delivery of Command+W to the tab |

The interactive sequence was first run before changing the queue wakeup.
The initial implementation used a GPUI worker waiting for each queue event.
The final reader wakes a registered task directly. An eight-message bound
limits queued output and the consumer yields between full batches.

### Measurement notes for the split

Magnolia, physical HDMI 1920 × 1080 at 74.973 Hz, same 840-line test as
above. One retained run per column below. Use the numbers as spot checks,
not a ranking. The previous launch and new launches use the same panel.
Ptyxis includes its agent. Client totals exclude Bash. Combined graphics
include the panel and compositor. CPU is a percentage of one logical core.
Graphics work is accumulated over 15 seconds.

| Measurement | Previous | First tab build | Direct wakeup | Ptyxis |
|---|---:|---:|---:|---:|
| Idle client PSS (MiB) | 47.08 | 47.31 | 47.39 | 61.06 |
| Client text VRAM (MiB) | 15.91 | 15.91 | 15.91 | 12.88 |
| Output client CPU (%) | 5.73 | 6.00 | 5.66 | 5.20 |
| Output combined graphics (ms) | 354.83 | 355.96 | 354.14 | 420.78 |
| Output flip p99 (ms) | 26.677 | 26.677 | 26.677 | 26.677 |

The first pass (previous, tabs, Ptyxis) measured 5.20, 5.80 and 5.33%
client CPU. The first three columns above use the reverse pass and
subsequent direct-wakeup test. Two direct-wakeup attempts overlapped
other builds or virtual sessions and were excluded. PSS also varied as
shared files changed residency. The final workload had 848 flips, no
idle flips and no client CPU ticks in six idle seconds. A single retained
direct-wakeup sample does not establish a CPU improvement. The 20,000-line
burst returned to the prompt and a second tab accepted input.

In the first tab build, the client used 47.17, 49.00 and 49.47 MiB PSS
with 1, 5 and 10 idle Bash tabs. Including Bash the totals were 49.33,
58.15 and 66.87 MiB. The final build repeated the interaction test with
zero idle flips and 15.91 MiB text VRAM at all three counts. Compare the
terminal body below the changed title bar with compare.py at 1× and 1.5×.
The 1× text, PNG and paste scenes and 1.5× demo matched the old body.

These results use the isolated Vulkan lab build. They are not numbers
for the regular Cargo build or for GNOME. The test host reported an
inotify limit warning. The lab launcher left orphan private D-Bus processes
in retired VT sessions. The external test harness now checks and releases
only verified orphan buses in its own closed scopes. No system limits
were changed. The production session launcher was outside this change.

The regular Cargo binary also passed test_wayland.sh in an isolated GNOME
Shell Wayland session with a virtual monitor. This checked buffer submission,
interactive PTY geometry and exit. No physical GNOME measurement was taken.

## Output and interaction follow-up · Magnolia, 1 January 2027

The reader on GNU/Linux waits for PTY readiness and shell exit together
using poll and a pidfd. A background process retaining the slave can no
longer keep a tab alive after the login shell exits. There is no timer,
additional reader thread or child enumeration. If the OS denies the pidfd,
the reader falls back to PTY EOF and logs the limitation. Other targets
still use EOF. Background jobs and programs ignoring SIGHUP may survive
a close. The foreground warning cannot detect these jobs.

The grid keeps at most one viewport of plain strings per tab. Stable row
identifiers and nonzero line revisions must match before reuse. Geometry
changes reset the cache. Alternate screens, styled rows and selection use
the uncached path. All plain text retains GPUI shaping and glyph painting.
Fractional scale keeps layout snapping.

### Reproduction checks

Use a disposable 1280 × 800 virtual Wayland session with XKB latam. Inspect
raw PTY bytes after acute + a, acute + Shift + e and diaeresis + u. Expect
á, É and ü with no preliminary bracket. Also check ñ, AltGr + q and Ctrl+C.
At 80 columns select 152 consecutive characters and paste into cat. Expect
one logical line. Repeat with two short lines separated by a newline.
Double-click a word, then copy and paste it. Print one line every 100 ms,
select the first word and copy after multiple writes. With 200 lines in
history scroll back eight wheel steps and compare the viewport before and
after appending 30 more lines. Start a short sleep in the background,
then exit Bash and check the client exit status before sleep ends. Clean
up only processes from the disposable test session.

### Private Vulkan allocator trial

The optional builder verifies the pinned gpu-allocator 0.28.0 archive
before modifying a temporary copy. Its Vulkan pool normally rounds small
block hints to 4 MiB. The final trial starts each host-visible pool at 1 MiB
and each device-only pool at 2 MiB. Further general blocks use 4 MiB.
Allocation alignment, dedicated storage for larger requests, atlas format,
surface format, frame latency and output resolution remain unchanged.
The Vulkan backend and allocator in the ordinary Cargo build are untouched.
Review the patch again on any dependency update. The existing allocator
is MIT OR Apache-2.0. For the MIT option retain the complete upstream
LICENSE-MIT including the Traverse Research B.V. copyright with any
redistribution. No new Cargo dependency or registry edit is needed.

The first candidate requested one frame in flight. It had the same
15.91 MiB text VRAM as the baseline on this GPU and its two CPU samples
(5.063% and 5.396%) overlapped the baseline range. The second trial restored the upstream
presentation queue, started both pools at 1 MiB and bypassed decoration
processing for plain ASCII. Both boots used 13.92 MiB during text output,
26.17 MiB with the PNG and 5.33% of a core. The device-only pool needed an
additional 4 MiB block. A 2 MiB starting block also needed a second block.
The final 2 MiB variant reduced both CPU and VRAM versus a67cbea
in this sample. The special ASCII path was removed because
the extra code did not yield a measurable CPU improvement. These are
combined measurements.

### Comparison with Ptyxis

Physical HDMI, Magnolia, 1920 × 1080 at 74.973 Hz, same standalone lab,
80 × 24 grid, 6 seconds idle and 840 lines over 15 seconds. Compare
a67cbea, the final private Vulkan build and the installed Ptyxis with its
agent. Each client keeps its own fonts and decorations. PSS is proportional
resident memory. CPU is a percentage of one logical core. Output graphics
time is accumulated DRM client work. Combined rows add Bash, the panel and
the compositor. KMS timing covers the entire output, not keystroke latency.

| Mean | Before | Final lab | Ptyxis |
|---|---:|---:|---:|
| Boots | 3 | 2 | 3 |
| Launch to Bash marker (ms) | 105.98 | 106.01 | 335.72 |
| Idle flips | 0 | 0 | 10 |
| Idle CPU (%) | 0.06 | 0.00 | 0.06 |
| Idle PSS (MiB) | 47.37 | 47.36 | 61.25 |
| Output PSS (MiB) | 49.80 | 49.73 | 61.53 |
| Output VRAM (MiB) | 15.91 | 14.92 | 12.88 |
| PNG VRAM (MiB) | 29.91 | 27.17 | untested |
| Output CPU (%) | 5.33 | 5.13 | 5.02 |
| Client graphics (ms) | 204.57 | 204.21 | 350.57 |
| Combined output CPU (%) | 8.22 | 7.79 | 7.77 |
| Combined graphics (ms) | 357.62 | 354.61 | 421.77 |
| Output interval p99 (ms) | 26.68 | 26.68 | 26.68 |

Tests ran in blocks. Baseline, first candidate, Ptyxis, then reverse.
Next came two boots with the 1 MiB pools, then the final build, Ptyxis,
baseline and the final build. One tick in the six-second idle sample is about
0.17 percentage points. File residency and launch times varied after builds.
Small differences are inconclusive. Keep Ptyxis as the default.

The 1 MiB device pool used less VRAM but offered no CPU improvement.
Output CPU samples were 5.263, 5.330 and 5.396% before, 5.063 and
5.196% in the final trial, and 4.930, 5.063 and 5.063% in Ptyxis.
These short runs do not establish a sustained CPU advantage.

The final HDMI captures matched baseline RGB across the 744 × 532
window after output on both boots. The PNG and paste comparisons changed
only within the deliberately bold heading at 1× and the 1.5× demo showed
the same intended difference. They matched the first corrected candidate.
The 20,000-line burst and second-tab input passed. Virtual checks of input,
copy, scroll and shell exit ran on the corrected candidates before final
allocator tuning. The final build passed all 13 tests. Private screenshots
are retained outside the public history because the sessions include host
details. No global session defaults or keyboard settings changed.

## Window lifetime

Repeated launches and Command + N create another window in the same graphical session. Each window has its own tabs, output channel and confirmation state. Each tab keeps its shell, PTY, reader and terminal model. Closing the last tab removes only that window. Command + Q requests closure across windows and each busy window retains its confirmation.
