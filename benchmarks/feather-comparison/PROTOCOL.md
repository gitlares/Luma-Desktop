# Physical rendering comparison

Private research fixture, independent of the production Cargo workspaces. Keep the two clients, their lockfiles and measurements here. The clients deliberately do not depend on Luma UI or Feather UI. Changing a desktop or client revision creates a new series.

## Reproduction on the reference seat

1. Use an independent checkout of Luma at `858d456b41bce2b61cf48a9c4ed2011eeab27653` and Feather at `6b5f6d291046f0c5006c6f3fc20bfce24442a67c`. Verify the revisions, inspect the code and copy the two source trees to `luma/` and `feather/` in an empty private lab. The benchmark scripts and `microbench/` go beside them. Do not run either installer. Set Rust 1.101.0 and a private target directory. Cap concurrent Cargo jobs at four.
2. On Magnolia, the workspace is under `~/Luma-chatgpt/.live/term/fbench1`. The private KMS headers are in `../../kms-dev/usr`. Set `LIBRARY_PATH` to its `lib/x86_64-linux-gnu`, `PKG_CONFIG_PATH` to the pkgconfig subdirectory and `LD_LIBRARY_PATH` to `../../hdmi/lib`, all absolute. Keep the existing system Mesa and libinput. The only extra development packages were downloaded into `dev/` with `apt download libpipewire-0.3-dev libspa-0.2-dev libpam0g-dev` and extracted there using `dpkg-deb -x`. The system package database stays untouched.
3. Run `bash scripts/build.sh`, `bash scripts/luma.sh` and `bash scripts/probes.sh` sequentially. The Luma helper expects already built clock and reading plugins in the sibling private lab copy and checks their sources. A fresh host must first build those plugins following the project instructions. Both GPUI targets use the private compact cache. All copies are lab-only. No installer, display manager configuration or runtime binary replacement is involved.
4. Verify that the physical seat is idle at the GDM greeter on tty1, that tty8 is available and that the coordination channel permits a run. Read messages before and after each step. `scripts/turn.sh` acquires the HDMI directory exclusively. Use unique lowercase tags starting with l or f. Each invocation uses a new home, session bus, Wayland directory and PAM scope. The monitor is switched back to tty1 and only the test login is terminated. Inspect residual processes and mounts before removing the temporary files. Never remove another agent's lock.
5. The measurement controller runs through SSH outside the measured session. The two desktops run under the same regular account on different, sequential physical logins. Privilege is used for VT and transient unit management, read-only counters, DRM capture and bounded performance traces. The distribution-specific launcher is test infrastructure only. Do not run code from an unreviewed checkout with those privileges.

## Sampling

* Record actual KMS mode, loaded graphics libraries and device logs. Require the same HDMI output at 1920 × 1080, 74.973 Hz, one desktop at a time. Reject a virtual renderer in the physical series. Render the same sky from the Luma wallpaper SVG. Suppress Feather’s welcome and About windows through the disposable settings file. Preserve each project’s own shell layout, Dock population and effects. Allow notifications to settle.
* `TEST=idle ESTIMATE='14 min' bash scripts/turn.sh la1 fa1 fa2 la2 la3 fa3 fa4 la4` starts eight independent logins. Use the first minute of each separate long login as the fifth sample. Each starts with at least 30 seconds of stabilization, then a 60-second interval. Long-idle windows share a process lifetime and must never be treated as additional independent launches. Kernels, page cache and thermal controls stay live. A fresh user profile is different from a cold system boot.
* Activity runs use the same launcher with `TEST` set to the selected workload. They are short, separate interaction experiments. They cannot be pooled with the one-minute samples. The optional virtual script uses the existing offscreen compositor and reads back generated frames. Its time and memory cannot be mixed with KMS results.
* Retain the scope's helpers and map the separate Luma panel plus server to the same core role as Feather’s integrated process. External children are launched by the controller and added recursively. Session totals include them exactly once. Client tables show direct roots. Their shell descendants and auxiliary services are visible in the process table. The two core designs differ in features and process ownership.
* From the local fixture directory run `bash scripts/collect.sh TAG ...`, review safe captures before using `bash scripts/picture.sh TAG/NAME ...`, then `python3 scripts/test_analysis.py` and `python3 scripts/analyse.py`. Preserve raw inputs. Do not copy HOME, application logs, environment blocks, personal files or executables into this tree.

## Counter dictionary

* JSONL stores the before and after maps for each PID, keyed by birth tick to reject recycling. Memory uses KiB from smaps_rollup and status. USS is Private_Clean plus Private_Dirty. PSS is the only charge used for session RAM. RssAnon is a second indicator. VmSize includes reservations. Each task array holds birth tick, user and kernel ticks, minor and major faults, voluntary and involuntary switches, then scheduler runtime in ns. Process ticks include user, kernel and the two fault counters. Short-lived threads may disappear before sampling.
* CPU is the change in user plus system ticks divided by clock ticks per second and elapsed monotonic seconds, times 100. One logical CPU equals 100%. Work includes surviving processes only. Activity that creates or exits a process can be underestimated. Wakeups come from a scheduler tracepoint filtered to the initial task IDs, distinct from context switches. The CPU package counter covers background work including measurement. It wraps at 65,532,610,987 microjoules. Do not add the overlapping core counter. GPU PPT is sampled in microwatts, independently integrated with trapezoids.
* Samples hold monotonic seconds, GPU PPT, edge temperature in millidegrees, SCLK and MCLK in Hz, device VRAM and GTT used in bytes, GPU and memory busy percentages, CPU temperature in millidegrees and CPU0 kHz. The two physical memory pools are system-wide observations. DRM allocation reports are deduplicated by client ID. Shared allocations may appear under different clients. Report per-client totals separately and treat resident minus shared, floored per client at zero, as a lower bound. Missing engine fields mean unavailable telemetry.
* DRM delivery events provide timestamps and sequence numbers. They can include unrelated redraws. The first delivery after an input is a timing proxy, never a proof of content or physical light output. Sparse periods are excluded from continuous-animation conclusions. The literal 13.33 ms threshold is shorter than the monitor's physical 13.338 ms period. Report longer intervals separately. Nearest-rank percentiles describe the sample, with counts supplied. A small set of runs cannot establish a population tail.


## Workload ledger

The tag initial identifies Luma or Feather. Every row names the actual launch. Keep failures and partial rows separate from successful reruns.

| Tag suffix | TEST argument | Detail |
|---|---|---|
| a1 to a4 | idle | Independent starts in L F F L L F F L order |
| a5 | long | Fifth independent start. Only minute one enters the idle statistics |
| c1 | cross | Luma Terminal, Feather Terminal, GTK 4, Qt 6, the two UI clients and local 640×360 H.264 at 30 Hz via GStreamer. Reverse order on the other compositor |
| m1 | micro | 24 scenes per framework and compositor. Alternate client order each scene and reverse the first client on the other compositor |
| s1 | scale | UI scene at 800×600. One file with multiple processes, one process with multiple windows and separate file copies. Counts 1, 2, 5, 10 and 20 |
| variants | variants | Five fresh clients per variant on one compositor. The list has 10,000 items. Speed uses the upstream release profile and cached adds bounded row reuse |
| alloc | allocator | Five alternating pairs. Process-local glibc tuning versus default in the unmodified GPUI probe |

The two private crates use one scene description. Each renders absolute rectangles, glyphs and one reusable 128×128 generated texture. UI includes ten buttons with geometric icons, two field outlines and a sidebar. The changing highlight is scripted. The precomposed multilingual text is deliberately restricted to DejaVu Sans Mono. GPUI uses its normal font backend. The tiny-skia client caches glyph rasters by character and size, then blits each occurrence. It provides neither a layout engine nor bidirectional shaping, accessibility, IME or an editor. Row widths and positions come from the same code. Minor baseline, filtering, glyph and server-decoration differences remain. Differing wall times mean screen grabs of animations show different phases.

Only visible rows are constructed. Both clients use monotonic elapsed time for scroll position and animation. GPUI invalidates via timers. The SHM client limits work through a Wayland frame callback, mapping a fresh slot only when the previous one is busy, with a cap of three. Damage scenes update the left strip, initialize new slots once and report the changed width. Static cases stop after initialization. The number of scene draws, the number of distinct time steps and the number of KMS deliveries measure different things. Callback intervals include waiting. No GPU fence time, atlas allocation or optical latency follows from them.

The compact experiment matches the Rust profile for both minimal clients. The desktop comparison preserves the original compositor and app profiles. Do not interpret the latter as a compiler normalization test. Always check variant pixel equivalence with the Rust test before using the cache result. The input stream uses a transient keyboard and mouse device while the test VT is owned. Changing a system input mapping is unnecessary.

Device and session memory are sampled before and after each load. Compare the total session to its immediately preceding empty state for the same scaling series. Between counts, divide the measured difference by the number added. The binaries series copies the same executable onto distinct inodes. It tests file-backed sharing, not twenty independently written products. Windows can overlap or be hidden by the compositor. Small differences after exit include allocator retention, transferred PSS and cache changes. The lab stops adding clients below 2,200 MiB available RAM, above 72% of VRAM or below 8 GiB of free disk.

## Timing caveats

The initial idle and cross runs used perf's default clock. Their event counts and inter-event deltas are usable. Do not subtract controller timestamps from those event times. Active microbenchmarks switched to the monotonic clock and disabled synthetic mapping records. The trace can begin later than the process snapshot. A 4 s sample of a continuous workload remains 4 s of events, with a small offset between instruments. Event counts cover all visible work, including a clock update. Input trials additionally arm the trace before sending input and clip it to the active interval. An unrelated flip can still come first. A display scanning 60 updates at 75 Hz normally alternates between one and two refresh periods. An interval of two refresh periods is not automatically a performance failure.


## Additional workloads and analysis

Use the same prefix rule and a fresh run directory for every new measurement. For example, `TEST=desktop ESTIMATE=3min bash scripts/turn.sh ld1 fd1` runs both desktops in sequence. The lock remains held between those two short sessions. The `virtual` case acquires the same coordination lock for resource use without switching VTs. Other agents must be able to run their work between series.

| Tag suffix | TEST argument | What it exercises |
|---|---|---|
| tune2 | tuned | Five stock and five tuned clients per scene with reversed order on alternate iterations |
| d1 | desktop | Search for term, cancel, five independent sweeps within one login, secondary click |
| w1 | windows | GTK and Qt clients, window and workspace shortcuts, GTK begin_move and begin_resize |
| t1 | terminals | Matched synthetic bash input through each emulator's own PTY |
| n1 | documents | Disposable directory and notes data, generated by scripts/native.py |
| u1 | startup | Five launches per UI, alternating. Use action marks for process start times |
| p1 | paced | Five continuous 75 Hz runs per UI in one login |
| r100, r125, r150, r200 | density | Set SCALE to 1, 1.25, 1.5 or 2 independently for each invocation |
| eon1, eoff1 | effects | Luma compositor defaults, then LUMA_EFFECTS=off for the leoff tag |
| v1 | visibility | Five 400×300 windows, overlapped, workspace switch, minimize requests, exit |
| b1 | browser | Installed Brave in native Wayland mode with a disposable profile and generated local content |
| ts1 | tuned_scale | Repeat the process and window scaling series with the tuned probe |

Run `python3 -B scripts/report.py` to rebuild the summary CSVs including the repeated measurements, then `python3 -B scripts/charts.py`, `python3 -B scripts/test_analysis.py` and `python3 -B scripts/check.py`. A run is a fresh session. A trial within that session is a repeat with a new app or interaction. The 95% half-width for five idle starts uses the sample standard deviation and Student t with four degrees of freedom. Sample size and shared hardware state limit inference. The repeated table omits confidence intervals because trials share a session. `active-threads.csv` covers surviving tasks with positive scheduler-runtime deltas. Raw snapshots preserve inactive threads. Total virtual and shared mapping fields are accounting sums only. RSS is shown only for a single PID.

The PTY test sends fixed chunks of 250 lines with the same UTF-8 and color escapes. Time ends when the producer returns and records a marker. The producer can exit before the last display commit. Unmatched terminal geometry, work without a surviving PID and dropped input invalidate direct speed rankings. Browser, Dock and window results need screenshots to verify what happened. A sent shortcut alone never demonstrates an operation.
