# Development log

## January 2, 2027 · Wallpaper collection

The desktop package now installs three [AI-generated PNGs](../THIRD_PARTY.md#bundled-wallpapers--2027-01-02) beside the vector sky. In a temporary Linux tree from the staged Git archive, the wallpaper installation section preserved all three files byte for byte at mode 0644 and excluded a dummy Hello Grey image. With empty user data, all four designs produced 512 × 288 previews and 1920 × 1080 RGBA buffers through the session helper. This check covered asset staging only. No package was published.

## January 2, 2027 · Fluir

System Settings now offers a [generative screen saver](screenshots/fluir-1ed8980/README.md). The compositor animates the current wallpaper with a fresh seed per activation. The saver uses the existing idle clock and keeps display sleep and password policy independent. It starts disabled. No additional process, dependency or wallpaper is required.

## January 2, 2027 · Native print jobs

[Trazo and the shared API](luma-pdf.md#native-printing) use one immutable snapshot and deliver the last matching composition. [Virtual checks](screenshots/native-print-ce79218/README.md) covered unsaved edits, page ranges, landscape, multiple pages per sheet, saving and cancellation. Linux tests passed for the panel (88), Trazo (12) and Luma PDF (10 including the staged worker). Native GPUI parent export, physical printers and performance measurements remain open.

## January 2, 2027 · Printer-aware print sheet

[Side-by-side print dialog](screenshots/print-3778cae/README.md) tested with GTK 3, CUPS and two simulated printer profiles. Local IPP detection filters controls by queue. The panel passed 86 tests, Trazo 12 and the compositor 49. The privileged uinput test was skipped. No physical printer validation.

**Current performance goal.** Compare [efficiency against GNOME on Magnolia](roadmap.md#efficiency-on-magnolia) under equivalent workloads. The 50 MiB figure in earlier entries records a former goal.

## January 2, 2027 · Print options and parent windows

[Print checks](screenshots/print-9d12f03/README.md) covered CUPS preview, cancellation, GTK layout and modal placement, and IPP job attributes with a simulated queue. Passed 84 panel tests, 49 compositor tests, 12 Trazo tests, 6 PDF library tests including native roundtrip and 4 backend tests. Skipped the privileged uinput test. No physical printer or installed package verification.

## January 2, 2027 · XDG print preview

[Virtual session tests](screenshots/pdf-review-0b38cfa/README.md) cover direct Print cancellation and two-stage PDF preview using the shared viewer. An application must keep its portal request alive through the review.

## January 2, 2027 · Luma PDF destination dialog

The [shared dialog](luma-pdf.md#printing-from-other-applications) uses luma-ui and Files' XDG locations. The panel serves XDG Print and receives authenticated local queue output after the backend drops privileges. [Magnolia checks](screenshots/pdf-portal-188572e/README.md) covered GTK 3, request cancellation, byte preservation, replacement and rounding at two scales. Package installation and physical printer testing remain open.

## January 2, 2027 · Luma PDF local printing

The [local printer](luma-pdf.md#printing-from-other-applications) receives PDF jobs using Ubuntu CUPS and saves the original job bytes under the authenticated user's PDF directory. The [two-user probe](../packaging/test-luma-pdf.sh) passed without Ghostscript or cups-filters. Test package assembly used debug application builds and an optimized worker and printer. No channel publication. The GPUI suite ran with the packaged notifications feature. The default feature set on the integrated main revision has unresolved account module imports.

## January 2, 2027 · First Luma PDF clients

[Trazo and Files](luma-pdf.md#using-luma-pdf) share a Rust library for new PDF export and isolated read-only previews. Krilla and PDFium were selected after the investigation below. See [Magnolia results](screenshots/pdfkit-c4beb379/README.md). The license inventory covers 564 Linux Rust package versions. Package staging includes the native helper, pinned library and notices. Installed-package testing, physical session measurements and fidelity tests are still open.

## January 2, 2027 · Shared PDF framework

The [PDF workflow rules](luma-pdf.md#required-pdf-workflows) require a shared viewer, isolated on-demand processing and memory limits. Existing PDFs must use a preservation-aware editing path with signature checks before modification. New document generation cannot serve as a fallback. Files migration and acceptance tests were pending at this point.

The [engineering review](luma-pdf.md) compares four readers, two writers and the Files PNG workflow. The [Magnolia lab](../benchmarks/pdf-kit/README.md) includes timing, memory, multilingual text checks and reproducible inputs. PDFium and Krilla are candidates for a full evaluation. Hayro led the vector and scan workloads. Verify real-world fidelity, licensing and process isolation before choosing. No application dependencies changed.

## January 2, 2027 · Trazo export review

[PDF export options](../apps/trazo/pdf-options.md) compare the existing system graphics libraries, a Rust writer and Ghostscript. Dependency selection and license review remain open. No PDF backend was integrated.

## January 2, 2027 · Notes autosave

The standalone Notes client now saves locally. A [disposable Magnolia test](screenshots/trazo-0f05026a/README.md) verified write failure, retry and restoration after forced process termination. See [storage behavior and limitations](../experiments/gpui/notes.md). Physical logout and power loss remain unverified. The same preview verified Trazo’s native icon rendering in the application grid and Dock, and checked all four window corners at 1× and 1.5×.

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

## 0.1.0 · Glass, Dock and memory · Magnolia, 1 January 2027

### Physical benchmark

The [raw measurements](../experiments/compositor/measurements/hdmi/glass/) use the same Magnolia monitor and GPU, English UI, original wallpaper, PC profile, 100% scale, current release binaries and a private session bus. The compositor owns the physical output. GNOME stayed on another VT. The test launcher used systemd on this host. Luma gained no dependency on that launcher.

Each idle row covers one 60-second interval. Values sum the per-process median PSS and driver-reported VRAM. CPU is percent of one core. The empty desktop includes the small shell process waiting for the first Notes launch. That process becomes Notes via exec. Neither case includes the host portal services, session bus or supervising shell. GPU allocations may be counted by multiple clients. These are process measurements, not whole-login figures.

| Revision and scene | PSS MiB | CPU | Reported VRAM MiB | KMS presentations |
|---|---:|---:|---:|---:|
| 998132a · Notes at launch, previous shell | 102.51 | 0.034% | 115.15 | 2 |
| 33e5fd8 · Empty desktop | 80.54 | 0.017% | 105.19 | 3 |
| 33e5fd8 · Notes after motion tests | 105.67 | 0.017% | 139.17 | Unrecorded |
| a0e4296 · Empty desktop | 79.01 | 0.017% | 105.19 | 2 |
| a0e4296 · Notes opened from the empty desktop | 104.85 | 0.033% | 139.17 | 2 |

The 50 MiB PSS target remains open. On a0e4296, the compositor used 30.72 MiB, the panel used 47.98 MiB and the one-shot launcher used 0.31 MiB before Notes opened. Opening Notes increased the measured total by 25.84 MiB. The two GPUI processes share mapped code, so their individual PSS changes as the second process starts.

With Notes visible, the latest sample **regressed by 2.34 MiB PSS and 24.02 MiB of reported VRAM** against 998132a. The panel's VRAM went from 20.67 to 37.68 MiB and the compositor's from 69.34 to 76.35 MiB. This comparison includes the Dock, installed icons, shadows, material, different startup sequence and build flags. Do not assign this entire difference to a particular effect. The short samples have different startup histories. Repeat across fresh boots before drawing conclusions about small differences. See the [next experiments](roadmap.md#memory-target-and-next-checks).

### Isolating the effects

On 33e5fd8, the [physical replay](../experiments/compositor/measure-effects.py) requested 60 position changes per second for 10 seconds per mode. It moved a real Notes surface behind the Dock. The compositor drew the normal live scene. Frame timestamps came from page flips. The CPU and DRM samples include only the three Luma processes. The last column is accumulated graphics-engine time for the compositor divided by measured flips.

| Mode | Presentations | CPU | PSS MiB | DRM graphics time | Mean per flip |
|---|---:|---:|---:|---:|---:|
| Both off | 600 | 2.797% | 105.12 | 218.90 ms | 0.365 ms |
| Shadows | 600 | 2.797% | 105.13 | 273.10 ms | 0.455 ms |
| Glass | 600 | 3.596% | 105.13 | 256.06 ms | 0.427 ms |
| Both | 600 | 3.297% | 105.13 | 296.35 ms | 0.494 ms |

All four runs had 13.34 ms median and 26.68 ms p95 flip spacing. The 60 Hz input and 75 Hz monitor have different periods. The count includes any unrelated presentations. This test does not measure input latency, missed deadlines or sustained 75 fps. Both effects added 0.129 ms of GPU work per presentation on average, about 35% relative to the plain compositor. One run per mode cannot rank small CPU differences. The same process switched modes after a warm start, so driver pools and shader programs could stay allocated. Reported VRAM remained 139.17 MiB throughout.

The separate ten-second Dock pass requested four hover changes per second. The panel used 90.72 ms of graphics work and the compositor used 26.46 ms across 243 presentations, at 2.897% combined CPU. The first pass exposed a stale tooltip after the pointer left the layer. The subsequent build checks actual window hover and has a pixel regression test for exit. Pauses between transitions make this count unsuitable as a continuous animation frame rate.

### Implementation and limits

- The compositor reuses client surfaces and computes a soft shadow from the rounded outline of Notes and Settings. Limiting it to known window shapes avoids a second shadow around many client-decorated applications. The desktop never gets a second full-resolution blur buffer. The shade is calculated with a distance function in a fragment shader.
- Two clipped GPU textures hold the content behind the menu bar and Dock. Ordered surface identities, commits and geometry determine when to refresh them. A nine-sample filter, small edge displacement and highlights create the lens. The medium Dock and bar require 356,992 bytes of RGBA texels at 1080p and scale 1 before driver overhead. No CPU screenshot feeds the shader. This is an experimental material inspired by Apple's [materials guidance](https://developer.apple.com/design/human-interface-guidelines/materials) and [layer composition](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/CoreAnimationBasics/CoreAnimationBasics.html).
- The Dock has fixed pins, magnification, a launch bounce, labels, window indicators and reduced motion. It does not implement free reordering, arbitrary app pinning, automatic hiding, minimized thumbnails or a Trash target. Its desktop-entry lookup is limited to the two known external apps. Closing a Notes window leaves the document owner alive to preserve unsaved text.
- The physical 33e5fd8 lab reported a failed clock worker after a build replaced the executable on disk. The worker uses the current executable. Use immutable per-revision binary directories during future live upgrades. Old diagnostic frames with a failed clock stay private.
- The [build report](../tools/measure_build.py) counts locked normal dependency edges for Linux x86-64 with the monitor enabled, excluding build and proc-macro edges. GPUI moved from 394 to 381 package versions when its X11 backend became optional. The compositor has 70. The union went from 425 to 412 with 21 names at multiple versions. The all-feature license inventory still matches 541 versions. No dependency was added. GPUI on disk went from 46.22 to 44.60 MiB. The compositor is 4.91 MiB. The first offline feature-only rebuild took 51.03 s with three jobs and warm dependencies. A clean build and separately attributed runtime cost of both frameworks remain unmeasured.

### Final physical replay and checks

Replaying the same paths on a0e4296 produced 600 flips in each 10-second window trial. The median remained 13.34 ms and p95 remained 26.68 ms. Graphics memory remained at 139.17 MiB as reported by the driver. Each trial showed 104.86 MiB proportional RAM.

| Effects | CPU, one core | Compositor graphics time | Mean per presentation |
|---|---:|---:|---:|
| Off | 2.697% | 225.85 ms | 0.376 ms |
| Shadows | 2.897% | 276.49 ms | 0.461 ms |
| Glass | 3.496% | 246.16 ms | 0.410 ms |
| Both | 3.497% | 303.28 ms | 0.505 ms |

The corrected Dock run recorded 242 presentations with 2.997% CPU over ten seconds, 92.02 ms of graphics time for the panel and 29.09 ms for the compositor. The lower 180 rows of the HDMI capture matched pixel for pixel before hover and after exit. The lab also exercised panel recovery after an on-demand Notes launch, the Dock exit probe and the workspace movement probe on isolated Wayland displays. See [original frames](screenshots/README.md#physical-hdmi-lab--33e5fd8-and-a0e4296).

On a0e4296, all seven compositor and six GPUI tests passed. The English and Spanish catalogs each passed four private visual comparisons at 1280 × 800 (100%) and 1920 × 1080 (100%, 125% and 150%). These check equivalence between wallpaper paths. The physical tests above used the single native wallpaper texture.

### Wallpaper selection on Magnolia

The native compositor accepts an allowlisted background after Settings prepares an opaque, full-resolution frame with the existing ImageMagick tool. A worker creates 512 × 288 thumbnails when the category opens. The picker shows a confirmation mark after the compositor acknowledges the new image. The saved name is shared across desktops. Settings uses a separate XDG file so the shell launcher can restore a name without parsing the GUI preference format. The GPUI fallback still supports only startup selection.

[Raw HDMI samples](../experiments/compositor/measurements/hdmi/wallpapers/) are single 60-second idle intervals at 1920 × 1080 and 75 Hz. Each includes the compositor, panel, Notes and Settings. Compare these rows to one another separately from the empty desktop target. The first row uses the original Settings page. Both gallery rows show the same four thumbnails after switching backgrounds and end on Magnolia. The samples exclude conversion peaks, screenshot capture and unrelated services. GPU counters can count shared allocations more than once.

| Scene | PSS MiB | Reported VRAM MiB | Presentations |
|---|---:|---:|---:|
| a0e4296 · Desktop & Dock settings | 128.33 | 189.14 | 2 |
| ab4525c · Wallpaper, texture replacement | 139.27 | 197.61 | 2 |
| db3dceb · Wallpaper, texture reuse | 132.38 | 189.13 | 2 |

The final gallery sample used 4.05 MiB more PSS than the older general Settings page. The final compositor updates the existing texture, invalidates its damaged region and releases temporary pages after a successful upload on glibc. Compared with the initial picker run, the four-process sum fell by 6.89 MiB PSS and 8.48 MiB reported VRAM. Observed CPU totals were 0.017%, 0.067% and 0.051% of one core respectively. Treat these single samples as indicative. The builds had different startup histories and the final session started on the saved wallpaper. An earlier interval overlapping the final screenshot of ab4525c was discarded.

On HDMI the saved Magnolia selection survived a full lab session restart. Keyboard selection through libinput applied all four choices. The private Wayland probe verified pointer and keyboard activation, exact restoration of the original sky pixels and cleanup of full-resolution staging files. Spanish selection was also checked at 150% scale on a private output. The startup helper restored the saved value, rejected an unknown name and honored a launch override. All 14 Rust tests passed and the license inventory remained at 541 package versions.

### Vulkan capability check on Magnolia

On 1 January 2027 the physical session ran db3dceb. The panel reported RADV on the RX 6500 XT. The active DRM plane reported XR24 with modifier 0, consistent with the [linear XRGB8888 scanout request](../experiments/compositor/src/monitor.rs). A temporary query using the installed Vulkan headers and Radeon ICD returned Vulkan 1.4.354, PCI ID 1002:743f. No display ownership changed.

- The driver enumerated external memory FD, DMA-BUF, DRM format modifier, external semaphore FD, physical device DRM and memory budget extensions.
- With a 2D image, DRM modifier 0 and DMA-BUF handle, `vkGetPhysicalDeviceImageFormatProperties2` returned importable and exportable capabilities for BGRA8 UNORM color attachments and BGRA8/RGBA8 UNORM sampled images, queried separately. The reported maximum extent was 16384 × 16384. No dedicated-only flag was set. External semaphore queries reported both import and export for SYNC_FD.
- The probe created no logical device, imported no actual buffer and rendered no frames. [Smithay Vulkan initialization](https://docs.rs/smithay/latest/src/smithay/backend/vulkan/mod.rs.html) leaves rendering to higher layers. Consult the Khronos specifications for [DMA-BUF handles](https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_external_memory_dma_buf.html) and [DRM image layouts](https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_image_drm_format_modifier.html). See [ADR 004](architecture.md#adr-004--evaluate-vulkan-composition-on-magnolia).

**Budget check.** In the earlier a0e4296 empty session, the panel plus launcher alone used 48.29 MiB PSS. A 50 MiB target leaves 1.71 MiB for the compositor if those shares stay fixed. The compositor used 30.72 MiB. Profile both sides. Comparing the 132.38 MiB four-process wallpaper workload to the historical 150.53 MiB GNOME Shell sample mixes process boundaries. Even the 79.01 MiB empty Luma sample and the GNOME reference are separate measurements with different functionality.

A read-only process inventory also found an older debug GPUI process and a separate preview pair outside the physical VT. Their combined PSS snapshot was 180.54 MiB. They were excluded from the named physical samples. Shared pages are divided between processes in [Linux PSS accounting](https://docs.kernel.org/filesystems/proc.html), so their removal could change the current processes' PSS. Do not add this snapshot to a physical benchmark or treat it as guaranteed free memory. Verify test process lifetimes before each new benchmark.

### Comparing ash and wgpu on physical HDMI

On 1 January 2027 the owner approved the isolated Vulkan paths, direct optional dependencies and restarting the disposable tty8 lab. Closed the stale debug and preview processes. GNOME remained available. See [the experiment, constraints and recommendation](renderer-lab.md), [72 sampled intervals](renderer-samples.csv) and [HDMI originals](screenshots/README.md#renderer-comparison-on-magnolia--1-january-2027).

The control used 90.44 MiB PSS at startup. GPUI tuning alone reduced this to 85.62 MiB with matching pixels outside the date and time. Tuned ash reached 76.54 MiB in the main series and 70.82 MiB in a separate short restart check. The 50 MiB goal remains open. Tuned Vulkan improved window movement but increased Dock GPU time, had small pixel differences and supports only the lab clients. Keep these paths opt-in.

Initial trials exposed four integration issues. Mesa device selection connected back to the unserviced server, GBM required explicit linear allocation, wgpu required separate raw and managed encoders and the compositor saw new toplevels before they had buffers. The corrected builds completed all four scenes. The physical lab was then restored to the original GLES compositor with the compact GPUI trial, Notes and the saved private Magnolia background.

Release tests on Magnolia passed for monitor (7), vulkan-lab (8), wgpu-lab (8) and GPUI (7). The compositor configurations share tests. The license check matched all 541 Linux package versions. Separate virtual probes using the compact GPUI build verified Dock hover and restoration in English and all four wallpaper changes, persistence and exact sky restoration in Spanish. These virtual probes supply functional evidence only.

## 1 January 2027 · Finder, networks and displays

Read the [physical desktop comparison](physical-desktops.md) and [capture notes](screenshots/README.md#finder-and-network--network2-and-hidpi1). A disposable remote session used a private preview socket through SSH. It incurred readback, uncompressed scanline transfer and browser latency. The owner observed poor responsiveness. Keep remote views out of benchmarks. A separate intermediate physical run while this session shared executable pages was discarded.

The default standalone compositor selected the Radeon and 1920 × 1080 at 74,973 mHz automatically and also presented at 60,000 mHz when requested. The high-density virtual lab exposed a cropped texture source in the Dock shader. Supplying the entire source fixed the square corners at 2×. Per-output scale changes, multiple active displays, suspend, ARM64 and laptop behavior remain unverified.

The new read-only file browser handles a private test folder and short text previews. The Terminal launcher uses Ptyxis. Network Settings enumerated the actual Ethernet interface, active Wi-Fi and nearby networks. Connection changes were excluded on the only SSH route. The lab lacks a secure credential UI. Authentication and transitions need a separate test network. No new Rust package was added.

### Finder Applications, Dock and text · 1 January 2027

The dock2 build adds an on-demand Applications grid to Finder. The scanner handles a subset of the [Desktop Entry specification](https://specifications.freedesktop.org/desktop-entry-spec/latest/). It reads localized names, filters visibility, honors desktop ID priority and searches local themes, Snap and Flatpak exports. GIO handles launch requests outside the render loop. Search, full icon theme inheritance, arbitrary portable binaries and activation feedback remain open. A preview on Magnolia launched GNOME Calculator from the grid using Return.

The [macOS Dock controls](https://support.apple.com/guide/mac-help/change-desktop-dock-settings-mchlp1119/mac) informed our placement, magnification, automatic hiding, indicator and launch animation controls. Reordering, pinned favorites, minimized window tiles, recent apps, Trash and the Genie effect remain open. Validate the animation path on real input before comparing smoothness. The compositor shares shelf geometry with the panel. Glass highlights and refraction reuse existing samples. The client uses Inter at 15/21 for interface text and 17/25 for the Notes body, with Inter Display at 28/35 for titles. Check the actual font match on each system.

The virtual lab covered edge placement and hiding at 1×, plus the Spanish text and Applications layout at 2×. See [physical measurements](physical-desktops.md) for the separate HDMI workload and [screenshot history](screenshots/README.md) for the capture policy.

### Notification Center and the GPUI font experiment · 1 January 2027

Clicking the date and time opens a panel with a month view and recent notices. The panel reuses the existing minute clock. Opening the view resizes the layer temporarily. Hit testing uses the mapped layer, allowing pointer interaction below the former 224 px menu height. The history is bounded, session-only and local to the panel. A failed clock extension and network connection results generate notices without including SSIDs or credentials. No extra process or new dependency was added.

The [macOS reference](https://support.apple.com/guide/mac-help/get-notifications-mchl2fb1258f/mac) also covers grouped notices, trackpad gestures and widgets. These are pending along with banners, accessible keyboard traversal and a [freedesktop notification endpoint](https://specifications.freedesktop.org/notification/latest/protocol.html). The current panel receives no third-party notifications. Keep previews out of locked sessions. Resolve D-Bus ownership, untrusted content limits, replacement IDs, application actions and closing semantics before enabling a service.

The compact GPUI experiment reduced private session PSS with Notes by 10.13 MiB with identical captured pixels outside the clock. See [results and limitations](physical-desktops.md). The standard Cargo build keeps the upstream text path.

### Dock frame pacing · 1 January 2027

A GPUI layer without keyboard focus was subject to the inactive-window frame limit. Removing that limit for the Dock alone reduced the median interval between presentations during repeated hover transitions from 40.02 ms to 13.34 ms. This costs more CPU and graphics work while moving. No new timer drives the Dock. Keep testing on lower-power hardware and with real pointer trajectories. [Raw observations and method](physical-desktops.md#dock-frame-pacing).

## January 1, 2027 · External notifications

Added a feature-gated zbus 6.12.0 receiver to the panel. Verified the owner and a post in a physical session and tested replacement, expiry and dismissal on a disposable private bus. [Measurements](physical-desktops.md#external-notifications) separate the desktop core from the whole session. The [dependency review](../THIRD_PARTY.md) explains why 5.x is still needed.

## January 1, 2027 · Native appearance

Compared private reference captures of Settings, Finder, Notes and the Dock with the running GPUI clients. Added shared window controls, an Appearance page, back/forward navigation, glass tint, native palettes and an optional local HEIC slot. On the first visual pass the Dock and the compositor drew two different outlines. Using the committed Wayland input rectangles for both the shelf and protruding icons aligned the contours. Reducing the resolution of the intermediate sidebar texture removed the legible background text seen in the first pass. See [design comparisons and limitations](native-appearance.md), [physical measurements](physical-desktops.md#native-appearance) and the [screenshot archive](screenshots/README.md).

The [Dragonfruit comparison](native-appearance.md#design-research-and-licensing) is documentary. No code, art, dependencies or new services were adopted from that project.

## January 1, 2027 · Application browser

Added the Applications pin and Command + Space, an on-demand GPUI browser with localized categories, native actions and the existing XDG/GIO catalog. Compared both states with the supplied private references. The first compact version lost its shadow against the white toolbar. The compositor now follows the changing input rectangle. See [motion and limits](native-appearance.md#application-browser) and [physical samples](physical-desktops.md#application-browser).

The disposable preview exercised the Dock, keyboard selection, category filtering, replacement text and an external desktop entry that creates a test marker. The extended test folded and reopened the grid, launched System Settings with the English query `sys`, closed it and edited Notes via the keyboard. The Finder and Appearance probes also passed. The standard GPUI versus compositor wallpaper check matched at 1280 × 800 and 1920 × 1080 at 1×, and 1920 × 1080 at 1.25×. At 1.5× the strict check failed twice at pixel (646, 858), green channel, one level. The test remains strict. These comparisons use the Notes and Dock scene and do not establish launcher parity across scales.

## January 1, 2027 · Lab shutdown

A retired 60 Hz lab left a busy launcher and a 270 GiB log. The log sampled at multiple offsets repeated a Bash wait diagnostic for a former Notes child. The old launcher had already stopped. We preserved the startup record and sample diagnostics, truncated the repeated output and stopped two leftover private bus daemons after verifying the old session scope. The active display session was separate.

Cleanup now signals the tracked children first and waits for each PID once. On Magnolia, four isolated virtual labs covered stopping the supervisor with a pending Notes reader, panel alone and Notes open, plus terminating the compositor with Notes pending. All tracked children and supervisors exited within five seconds, with logs below 5 KiB and no stale-child diagnostics. The precise original signal race has not been reproduced. This launch script change takes effect on a fresh run from the updated tree.

## January 1, 2027 · Running apps, movement and menu discovery

Validated external application identities and drag behavior on Magnolia. Added running and pinned Dock entries, a focused window menu, and a compositor-owned Control + Command drag. The ordinary session uses the updated lab shutdown script. The external editor appeared on HDMI with its installed icon. In a separate preview we tested moving a window, pinning, minimizing, restoring, unpinning and closing the editor. A separate panel restart preserved its saved pin.

See the [client matrix](external-windows.md), [resource regression](physical-desktops.md#running-applications-and-move-requests) and [protocol tests](gtk-bridge.md#optional-surface-address-lab). Direct optional protocol dependencies were approved for discovery only. The inventory of Linux package versions is unchanged.

The strict preview comparison matched 1280 × 800 and 1920 × 1080 at 1× and the latter at 1.25×. At 1.5× the known one-level green difference at (646, 858) remains. It is the same byte as the previous application browser run.

## January 1, 2027 · Surviving a console switch

Any seat loss used to end the compositor with a success status, so the launcher closed every client. The lab also never handled Control + Option + F1 to F12, which the kernel leaves to the process that owns the seat. Both are addressed. Notifications are now recorded inside the libseat callback and applied afterwards, so the provider is acknowledged only once the devices are idle, and a loss followed by a return in the same dispatch is not missed. See [behavior and the physical checklist](../experiments/compositor/README.md#console-switching).

Design notes from libseat 0.9.2, libinput 1.31.1 and Smithay 0.7.1. The DRM descriptor stays open because the provider restores master on it. Input devices are revoked, so libinput reopens them. A denied or busy presentation restarts with a mode set instead of ending the session, because master can disappear before the notification arrives. No dependency, process, timer or protocol was added.

On Magnolia, [probe-seat.py](../experiments/compositor/probe-seat.py) ran against a real Wayland client in a private virtual session. Held Control + C, Command, Control + Option + F3 and a mouse button produced a leave without releases or a completed click. The client returned with no pressed keys and no modifiers, also after 100 consecutive cycles. Unit tests pass with the default and monitor features, and the Vulkan lab compiles.

The physical run used a fresh tty9 session with Notes on Magnolia, the HDMI output at 1920 × 1080 and 75 Hz, logind, and the GDM greeter drawing on tty1. A temporary input device pressed Control + Option + F1 through libinput, and `chvt` returned.

- 20 round trips, half of them leaving with Command and a letter also held. All processes kept their PIDs. Notes accepted exactly one typed character afterwards.
- The KMS capture after 20 trips matched the one before pixel for pixel, outside the live clock. So did the capture after a burst of 30 back-to-back switch requests. See the [frame after 20 trips](screenshots/2027-01-01-console/notes-after-20-switches.png).
- From the `chvt` call to the confirmed mode set took 123 to 165 ms, median 143. This includes log polling every 20 ms and is not a display latency measurement.
- Over ten seconds away, the compositor, panel and Notes each accrued no CPU ticks. Compositor PSS was 34.9 MiB before and 34.8 MiB after.
- After the burst the kernel had settled on tty1, and the lab correctly stayed paused until tty9 was requested again.

The first attempt used Command + A, which selected the text and changed the picture. The retest used Command + B. Color state left by another session, such as a night light ramp, is not reset. Night light, seatd, suspend and unplugging the display while away remain unverified.

## January 1, 2027 · Dependency review

Reviewed both lockfiles with `cargo tree` for Linux x86-64. Every direct dependency is used. The compositor has four in the monitor build, and its repeated rustix, linux-raw-sys, getrandom and syn versions come from Smithay and drm. The GPUI client also repeats zbus, ashpd, fontdb, skrifa, read-fonts, harfrust and others. All of those come from gpui_platform_linux, cosmic-text, usvg and oo7 inside GPUI 0.3.0, so Luma cannot unify them without a fork or an upstream release. Geometry and names used by both crates already live in shared files.

Disabled the unused libseat log bridge and the libinput 1.21 and log features. This drops one C compilation and the need for `libseat.h`, and lowers the required libinput version. The monitor binary went from 4,713,720 to 4,709,032 bytes, so the benefit is build simplicity rather than size. The reviewed inventory still matches 541 versions. The physical run above predates this change. A second one with the trimmed binary and the keyboard changes below gave the same results: identical captures, 21 pauses matched by 21 resumes, no CPU ticks while away and a median return of 143 ms.

Stripping symbols would reduce the file to 3,440,320 bytes without changing resident memory, at the cost of readable crash traces. Thin LTO with stripping gave 3,542,680 bytes. Neither was adopted. Turning off the unused text parser in wasmi would remove five of 428 packages from the GPUI graph and is proposed separately.

## January 1, 2027 · Keyboard ownership

[probe-focus.py](../experiments/compositor/probe-focus.py) speaks the Wayland protocol directly so each window gets content exactly when the test decides. It types one key per step and checks which client receives it. Against the previous build, four of twelve steps failed: a starting app took the keyboard before showing a window, a withdrawn window kept it, and a background window that entered or left full screen was drawn in front while another window received the typing.

A window now owns the keyboard only while it has content. It takes focus when it first appears and gives it back when it withdraws. A full screen request focuses its window first. All twelve steps pass, along with the seat probe.

An app that starts slowly still takes focus when it appears, which differs from macOS if the user has moved on. Dialogs and Firefox are covered in the next entry.

## January 1, 2027 · Compositor recovery, dialogs and confined apps

Killing the compositor used to end the whole session. The launcher now restarts it with a limit and reopens Luma's own apps. See [the policy and its limits](../experiments/compositor/README.md#recovery-after-a-compositor-failure). Keeping other applications alive would need a display proxy between them and the compositor, which adds a resident process and a copy of protocol state. It was not pursued. No dependency or process was added.

In a private virtual session the panel answered 0.61 s after the kill. On HDMI, with logind, the first confirmed frame came 1.22 s after it, including the wallpaper. A second failure while tty1 was active waited there and drew again on return to tty9. Compositor PSS after the restart was 34.9 MiB. These are single runs. An artificial SIGSEGV does not stop the process once, because the Rust runtime handler returns expecting the fault to repeat, so the tests use SIGKILL.

Dialogs now stay above their parent, open centered over it, and minimize, change desktop and enter full screen with it. The keyboard owner is tracked per desktop, since a parent can be in use under its own dialog. `xdg-dialog` is announced so modal dialogs keep the keyboard. All 35 checks of [probe-dialogs.py](../experiments/compositor/probe-dialogs.py) pass with test surfaces. Real toolkits remain to be tested. Full-screen windows now also draw their popups, which were missing. That path has no dedicated test yet.

Firefox showed no window because its AppArmor profile only permits `/run/user/UID/wayland-N`, while the lab listened in a private subdirectory. The kernel log records the denied connection. Physical sessions now use a standard name. Firefox opened with its confinement intact, accepted typing and exited with status 0 on Command + Q. One capture taken while it was starting shows horizontal seams. The capture tool reads the buffer while the next frame may be drawn into it, so this needs a check by eye.

The Dock hid when the pointer climbed more than 16 px above the shelf, although magnified icons rise further. It now stays anywhere in the input region it declares. With 54 px icons the pointer leaves 27 px above the shelf both with and without automatic hiding. The previous build fails that comparison.

Magnolia has 66 accessibility bus daemons left by earlier lab sessions, and D-Bus reported that no inotify instance was available. An orderly exit does not leave one. Sessions stopped by force are the suspected source, not a confirmed one.

## January 1, 2027 · Installable Luma image

[`packaging`](../packaging/README.md) builds Debian packages and a live, installable Ubuntu 26.04 image that contains only Luma, a terminal and what they need. A MacBookPro12,1 started the first build from USB and reached the desktop.

Checked in an emulated machine:

- A full Calamares installation, a start without the USB drive, login and the desktop.
- The live system running from memory, with files kept after a restart.
- Terminal and Wi-Fi opening from the launcher.

Three problems appeared only outside the lab machine:

- Ptyxis starts its shell through the user's systemd instance, which the private runtime directory hid. Linking `systemd` there fixes it.
- `gio launch` can quit before a slow computer starts a D-Bus service, which then opens no window. The image removes `DBusActivatable` from Ptyxis. A general fix in the launcher is open.
- The MacBook firmware hides `EFI Boot` while an HDMI monitor is connected. Connect it after choosing the entry.

The image written to an SD card for that MacBook was then tried in the emulated machine through its own boot menu. The personal account, SSH with a key and with a password, Luma Terminal, Brave Origin, logging out and back in, restarting, shutting down and keeping files and the password across a restart all worked. Software graphics left some stale areas on screen while menus and dialogs changed, as in the earlier captures. That card has not started on the MacBook yet.

The internal SSD of that MacBook refuses every write. `luma-rescue-disk` tries the known recovery steps and maps the healthy part. In the emulated machine it found the three places made to fail, and wrote nothing to a disk of a different size. Sleep and ATA secure erase are not available there, so they remain untested. Performance was not measured. The package repository for updates is a proposal and nothing has been published.

## January 1, 2027 · Terminal icon, and findings from a MacBook

The experimental terminal identifies itself as `org.luma.Terminal`. The compositor treated it as an unknown app, so it got a second Dock icon and the Terminal icon started another copy. Both names now share the Terminal icon. The [terminal probe](../experiments/compositor/probe-terminal.py) fails three of its eight checks on the previous build and passes on this one. It uses a test client, not the terminal itself. The panel still decides which program to start.

The live image was tried on a MacBook with an HDMI monitor attached. The keyboard layout did not match and the monitor stayed dark. Reading the code gives a likely cause for each, neither reproduced on that machine yet.

- The session never read the system keyboard layout, so libxkbcommon used US. The [launcher](../experiments/compositor/keyboard.sh) now passes it on, and an unavailable layout no longer prevents the session from starting. The [keyboard probe](../experiments/compositor/probe-keyboard.py) reads the keymap that a client receives. Typing on a physical keyboard has not been tested.
- The compositor drives one output and preferred the built-in panel. It now prefers an external monitor and turns the other displays off. Magnolia has a single output, so this choice still needs the MacBook. A monitor plugged in later to a session that started on the panel has no effect yet.

The terminal window also opened there without doing anything. Ptyxis starts its shell with `systemd-run --user --scope`, which looks for the service manager in `XDG_RUNTIME_DIR`. Each Luma session uses a private directory there, so Ptyxis showed a window with no shell. This was reproduced on Magnolia in a virtual session. With a link to the user's systemd directory the shell was ready within one second.

On Magnolia's HDMI display, Ptyxis then ran two typed commands, including one with ñ from the Latin American layout, and Control+C stopped a running `sleep`. The output now opens before EGL, because software Mesa can otherwise take control of the display first. The live image work found and proposed that change. The capture shows account names and stays private.

If the chosen display is unplugged or refuses the picture, the compositor now [moves to another one](../experiments/compositor/src/monitor.rs) and keeps every app open. It asks for the same picture size, so nothing has to be laid out again, and relies on the graphics driver to scale it on a laptop panel. The signal comes from a [kernel socket](../experiments/compositor/src/hotplug.rs) that stays silent otherwise. On Magnolia, a simulated unplug was noticed at once and left every app running. The driver's simulation could not bring the monitor back during the session, so the return was checked twice by forcing the connector state around a console switch. The picture came back both times with the same processes. Moving between two real displays, the scaling on the MacBook's panel and a real cable are untested.

## January 1, 2027 · A menu bar that follows macOS, and About

The bar was measured against macOS 27.3.1 on a 3456 × 2234 notched display: 33 points high, 13-point titles, 24-point menu rows and 11-point separators. Luma now uses 32 logical pixels, the same row metrics and a transparent background. Its text turns dark or light from three sampled rows of the wallpaper. The dedicated glass layer behind the bar was removed, so the compositor draws one lens less. Menus open on press, switch while sliding and choose on release. Each app in front gets its own menus with working Hide, Quit, Close, Minimize and full-screen commands. Known gaps are arrow keys inside menus, a Control Center, translucent menus and menus exported by other toolkits.

The first menu adds About, System Settings, Sleep, Restart, Shut Down and Log Out. [About](../experiments/compositor/README.md#interaction-and-settings) names Intel Macs from a table of 99 identifiers compiled from Apple's support pages. It was checked in a virtual session with the firmware fields of a MacBookPro12,1 mounted over the real ones, not on a Mac. Wi-Fi, sound and battery are read by the panel in Rust. The clock no longer goes through the WebAssembly example, which started a process every minute to format the time. The simulated clock failure and its menu entries were removed with it. The reading time extension is unchanged.

The checks found four faults, now fixed.

- Cut from the Edit menu removed the text without reaching the clipboard when Notes had not received a press yet, because a Wayland selection needs the serial of one. The compositor now types the real shortcut into the focused window.
- The Sound item never appeared on the physical display. The private runtime directory hid the PipeWire socket. The launcher now points PipeWire and PulseAudio clients to the user's directory.
- Alerts replaced the name of the app in front with their own.
- Abbreviated months were capitalized in Spanish.

The physical comparison ran on Magnolia's HDMI output at 1920 × 1080, 75 Hz and 1× with English labels. The baseline is main a67cbea. Both sides used monitor builds with `notifications`, alternated twice in fresh sessions. Each desktop and Notes sample lasted 10 seconds, the menu and About samples 5. PSS and graphics memory cover the compositor, the panel and, where open, Notes and About. They exclude helper processes.

| Scene | PSS before, MiB | PSS after, MiB | Graphics memory before, MiB | After, MiB |
|---|---:|---:|---:|---:|
| Desktop | 137.7, 136.1 | 134.3, 136.5 | 107.2 | 105.2 |
| Notes | 164.5, 164.5 | 164.7, 164.7 | 143.2 | 141.2 |
| Notes with a menu open | | 165.2, 165.1 | | 156.2 |
| Notes and About | | 185.0, 185.3 | | 163.6 |

Resident memory is unchanged within the spread of the runs. Graphics memory drops by 2 MiB without the bar lens. Away from a minute change the compositor presented no frames and used no measurable CPU, and the panel used about 0.1 ms per second, the same before and after. An open menu adds about 15 MiB of graphics memory while it is visible because the panel surface grows. About returns its memory when closed. The unstripped panel binary grew from 49,356,456 to 50,465,992 bytes. No dependency was added. An earlier run compared the new panel with itself through a stale build and was discarded.

Captures: [before](screenshots/2027-01-01-menubar/base1-desktop.png), [after](screenshots/2027-01-01-menubar/new1-desktop.png), [menu](screenshots/2027-01-01-menubar/new1-menu.png) and [About](screenshots/2027-01-01-menubar/new1-about.png).

Joining a network, turning Wi-Fi off, sleep, restart and shutdown have not been exercised on hardware. Neither has the battery item, since Magnolia has no battery.

## January 1, 2027 · Luma Terminal by default

The Terminal icon now opens [Luma Terminal](../apps/terminal/experiment.md) when its executable is beside the panel or on PATH. The panel opens Ptyxis when the executable is missing, cannot start or fails within five seconds. `LUMA_NATIVE_TERMINAL=0` selects Ptyxis. A crash after that time does not open a second terminal.

An independent review preceded the change. The first pass, on a67cbea in a virtual session with the Latin American layout, found an extra character before every accented letter, a window that stayed open after `exit` when a background job held the PTY, line breaks inside copied wrapped lines, selections lost on new output and a history view that moved. The second pass on 456abbf found all of them fixed. Full-screen programs were checked with htop and less. Vim was not installed on that system.

Open items are closing without a warning when only background jobs remain, triple click, Command with the arrow and Delete keys, and the cursor shape requested by programs. It has not been tested on a MacBook.

An app that starts slowly still takes focus when it appears, which differs from macOS if the user has moved on. Dialogs are not yet kept above their parent. Both remain open, as does the reason Firefox showed no window.

## January 1, 2027 · Pointers and the waiting ball

The compositor drew one hardcoded 24 × 28 arrow and discarded every pointer an app requested. Text fields, links and window edges therefore looked the same, and the bitmap was enlarged at fractional scales. It now honors named shapes and client surfaces, and draws an original set of 24 pointers rendered separately for 1×, 1.25×, 1.5×, 1.75× and 2×. No package was added. The Xcursor reader is a small bounded parser, and Smithay already provided cursor-shape-v1 and ping tracking.

macOS shows its wait cursor when an app stops handling events. Apple does not publish a threshold, so two seconds is our choice. The artwork is a three-arm swirl in Luma colors, not a copy of Apple's pinwheel.

Virtual 1920 × 1080 results on Magnolia, release build, four-second samples. Another agent was measuring at the same time, so treat CPU as indicative.

| State | CPU, ms per second | Wakeups per second |
|---|---:|---:|
| Idle over Notes | 0.00 | 0.0 |
| Ball visible, no viewer | 8.16 | 66.0 |
| Same silent app, pointer elsewhere, no viewer | 0.00 | 0.0 |

The ball appeared 2.01 s after input at 1× and 2.04 s at 1.5×, and left as soon as Notes resumed. Compositor PSS at startup was 31.5 and 31.3 MiB on 1b6232b and 31.3 and 31.5 MiB with this change. Those runs had no viewer. A GTK 4.22.4 window showed the text beam over its text view and its own texture pointer centered on the requested hotspot. The monitor, menu-lab and vulkan-lab features pass a compile check. The Vulkan trial keeps its fixed arrow. Physical HDMI, a hardware cursor plane and motion cost remain untested.

### Pointer size and shake to enlarge

The theme gained two larger renderings of the same vectors, 128 and 256 pixels. It grew from 3.9 to 15 MB on disk. The compositor reads only the size it needs, keeps one animation frame in memory and releases enlarged images when the pointer returns to rest. Reading frames on demand raised the cost of the visible ball to 12.20 and 14.12 ms of CPU per second and about 93 wakeups, in two labs running at once. The earlier version kept every frame and used 8.16 ms.

Shaking used 7.81 and 9.16 ms of CPU per second at 1× and 1.5×. After it ended both labs returned to no CPU use and no wakeups. Captures before and after were identical. Sizes, disabled shaking and the return to rest are covered by the [probe](../experiments/compositor/probe-cursor.py). Apple does not publish its shake thresholds, so ours need tuning by hand on the physical mouse.

### Pointers on the physical display

Magnolia drove HDMI at 1920 × 1080, 75 Hz and 100% scale with Notes open. The build was a local test merge of this branch with 273732c. The baseline was the compositor already built on Magnolia from that branch, without the pointer work, and both used the same app binary. A virtual USB mouse sent 500 events per second through libinput. Each row is one three-second sample of the compositor process.

| Scene | Before, ms CPU/s | After, ms CPU/s |
| --- | ---: | ---: |
| Still | 0.36 | 0.00 |
| Moving over Notes | 26.57 | 25.30 |
| Moving over the desktop | 20.55 | 22.52 |
| Shaking, enlarged | n/a | 21.85 |
| Waiting ball over a stopped Notes | n/a | 17.78 |

These single samples do not separate the moving costs. Compositor PSS was 34.8 MiB before and 34.9 MiB after. The pointer enlarged during shaking, returned to its size and then used no CPU and had no wakeups. The ball appeared over the stopped app and left when it resumed. One capture taken during motion mixed several frames. Six captures with the compositor paused mid-shake showed a single clean pointer, so the fragments came from the capture tool. Graphics memory, presentation cadence and a hardware cursor plane were not measured. Shake sensitivity still needs a person with a real mouse.

## January 1, 2027 · Restart, Shut Down and Log Out on the live image

The three commands were run for real in QEMU from the live image built at 2ffe812, with a `dlares` user that has a password. Log Out ended the session, left no Luma process behind and returned to the text login, where the same user opened Luma again. Restart booted the system a second time. Shut Down powered the machine off about 31 seconds after the confirmation, on an emulated processor. No authorization was requested because the session is active on the seat.

Sleep was removed from the menu until suspend and resume pass on real hardware. That change was checked with unit tests and virtual sessions on Magnolia, not in the image above, which still listed it. The virtual display showed incomplete 64-pixel tiles in the bar and the menu with llvmpipe. This has not been seen on a physical display and the cause was not investigated. The notifications probe failed once while the machine was busy and passed in four later runs.

Captures: [Log Out](screenshots/2027-01-02-power/log-out.png), [login](screenshots/2027-01-02-power/login.png), [Restart](screenshots/2027-01-02-power/restart.png) and [Shut Down](screenshots/2027-01-02-power/shut-down.png).

## January 1, 2027 · Updates without writing the card again

Luma now has a signed APT repository kept as files of a GitHub release and a `Software Update` launcher that runs `luma-update`. The owner chose GitHub, approved publishing the experimental packages and approved the signing key. The comparison with other hosts and the commands are in the [packaging guide](../packaging/README.md#updates).

| Check | Where | Result |
|---|---|---|
| Update from the desktop, restart Luma | QEMU, live image, full packages | Passed. The new version was still there after turning the machine off. |
| New version that cannot start | QEMU, compositor replaced by a failing script | The text screen offered the previous version and Enter restored it. |
| Return and forward again | Container, small packages | Passed without a download. |
| Package that fails to install | Container | The working version was restored. |
| Changed index, no network | Container | Rejected, nothing changed. |
| Package that needs Ubuntu components | Container | Asked first. |

apt downloaded each package twice at first, because it prefers the repository over an identical local file. Pointing its cache at the stored copy fixed that. A session that hangs without failing is not detected. An update on the MacBook and the move from testing to stable have not been tried.

## January 1, 2027 · Start screen

The owner asked for a start like a Mac's, with Luma's mark instead of text, and approved the design from a sample. The live image now shows the mark from the boot menu to the desktop, with a bar that follows the copy to memory, and the mark alone while turning off. It uses Ubuntu's Plymouth with a small script theme. Nothing stays running after the desktop opens.

| Check in QEMU, 1280 × 800 | Result |
|---|---|
| Start, bar during the copy, desktop | Passed |
| Escape during the copy | Shows the messages and returns to the mark |
| Hidden boot menu, entry with startup messages | Passed |
| Mark kept until Luma draws | Passed, with a short black gap during the console change. It lasted seconds on the busy emulated processor and needs a check on the MacBook. |
| Drive that cannot be written | The notice appears below the bar |
| Restart and Shut Down | The mark appears until the machine stops |
| New boot files with the image already on the owner's card | Passed |

- Plymouth's script module crashes without `plymouth-label`, because it hides a console view that it never created. Both packages are needed.
- `plymouth quit --retain-splash` leaves the console in graphics mode, and the kernel then ignores greetd's change to console 7. Luma did not open. `hold-screen` draws the mark again after the change instead.
- The boot files grew from about 77 to 84 MB, mostly text rendering libraries and fonts. The time this adds on the card was not measured.
- Not tested: the MacBook's retina display and its change from the firmware display to `i915`, an external monitor, and an installed system.

### Software Update in the Luma menu

The owner could not find the updater, which was only in the launcher. The Luma menu now has `Software Update…` below About, with `1 update` beside it when a daily check finds a new version. The check leaves a file that the menu looks for when it opens. It adds no resident process. An update panel in Settings is left for later.

All 36 shell unit tests passed. In QEMU, from the image on the SD card (f436dd6), the entry appeared with its note, opened the updater, and the real check against GitHub removed the note. The [capture](screenshots/2027-01-01-software-update/menu.png) is 1280 × 800 at 1× with llvmpipe. It misses the top of the menu because of the incomplete tiles already seen on this virtual display. The menu has not been seen on a physical screen yet.

## January 1, 2027 · Several displays, their modes and a Displays page

The owner reported that a monitor plugged into the MacBook stayed black and that its resolution could not be changed. Both came from the design. The session kept the display it started on, and its size was fixed at startup. The owner asked for the macOS behavior, with the modes each monitor supports and a choice to extend, mirror or rearrange.

Each display now has its own [mode, scale, position and frame pacing](../experiments/compositor/README.md#displays). The [Displays page](../experiments/gpui/src/displays.rs) offers a picture of each display, its use, resolution, refresh rate and a sheet to arrange them. A monitor becomes the main display when it is plugged in, and the built-in display extends it on the left. macOS keeps the built-in display as the main one at first. Luma differs because the first MacBook has a damaged panel. An arrangement chosen by hand is remembered.

| Check | Where | Result |
|---|---|---|
| [Plug, unplug, modes, extend, mirror, keep, revert, timeout](../experiments/compositor/probe-displays.py) | Magnolia, simulated laptop and monitor | 25 checks passed |
| Displays page, including Option to mirror and dragging the menu bar | Same, with synthetic pointer and keys | Passed |
| 1920 × 1080 at 75, 60 and 59.94 Hz, 1280 × 1024 at 75 and 60 Hz | Magnolia, Samsung S24D332 over HDMI | The kernel reported each mode |
| Mode nobody confirms | Same | Undone by itself |
| Monitor lost and found | Same, connector state forced around a console switch | The picture returned twice with the same compositor process |
| Focus, dialogs, automatic hiding, keyboard, recovery, seat and terminal probes | Magnolia, virtual | Passed |

The graphics driver's own simulation still cannot bring this monitor back, as recorded before, so a real cable remains untested. Two physical displays at once, a monitor on the MacBook and the cost in CPU, memory and graphics memory have not been measured either. Each display adds two full-size buffers, or one in a virtual session, and a wallpaper of its own size. The cursor probe was not repeated.

Brightness, rotation, colour profiles and Night Shift are missing from the page because Luma cannot change them yet. [Captures](screenshots/README.md#2027-01-01--displays).

## January 1, 2027 · Extended displays and clipboard

The owner confirmed the BenQ image at 50 Hz and after switching back to 60 Hz. The running MacBookPro12,1 session later reported both outputs enabled. HDMI-A-2 was the main BenQ GW2780 at 1920 × 1080 and 60 Hz. The internal eDP-1 panel extended to the left at 2560 × 1600, 59.972 Hz and scale 1.75. This supersedes the first dark-screen observation. Repeated hotplug and suspend recovery remain open.

On Magnolia, a GTK 4 selection pasted into Brave with Control+V while Command+V failed. Build 5ca361f uses [XDG roles and temporary client modifiers](external-windows.md#clipboard) for editing. The same round trip passed with Command+V, including the address bar and a fresh GTK client after the source exited. Virtual tests cover behavior only. No physical performance comparison was taken.

## January 2, 2027 · Native application icons

The Dock, switcher and application browser share [original vector artwork](../assets/brand/README.md#application-icons). Settings uses three gears. Notes uses a folded sticky note. The [Trazo pencil icon](../assets/brand/concepts/text-editor.svg) is reserved for TextEdit or another future Luma text editor. Finder keeps its monochrome folder glyph in file lists.

The shell embeds six SVGs and shares each image source across sizes. Terminal and Calculator use the same files in the desktop package. The intended changes are limited to the application artwork. Existing screenshots remain historical. Physical session captures, resource measurements and a packaged deployment are pending.

Local verification on Linux x86-64 under Docker emulation passed all 48 GPUI tests with notifications enabled, including both locale catalogs and SVG decoding. The license inventory matched 541 package versions. A review sheet showed the GPUI raster output at 104, 52 and 24 pixels. This was an isolated artwork check outside a running session.

## 1 January 2027 · Manual lock and recovery

[ADR 005](architecture.md#adr-005--compositor-lock-and-local-account-verification) records the Linux-PAM decision. [Testing instructions and captures](session-lock.md) cover the production GLES path in a disposable virtual session on Magnolia. Commit `28bd8c2` passed 44 compositor tests with one ignored. The input, focus, XKB, display and recovery probes passed. The recovery probe reopened applications and enforced a three-restart limit. It skipped the optional Notes text check. The lock probe passed in English and Spanish at 1920 × 1080 and 2560 × 1600 on two virtual outputs. Additional isolated negative checks rejected a denied account and a missing PAM service. An Ubuntu container with a disposable local user separately exercised empty, wrong and correct passwords.

The Rust inventory still matches 541 package versions. The new Linux dependency is the system libpam.so.0. Ubuntu's libpam0g copyright file lists BSD-3-Clause or GPL for the general source. Luma uses the system library dynamically and ships its own PAM service file. No PAM implementation, Rust dependency, system daemon or login manager is bundled with this change. The artwork uses Luma's wallpaper, system fonts and an original avatar.

Physical keyboard, real display changes, idle policy, suspension and independent security review remain open. These tests provide no physical performance measurement.

## January 2, 2027 · Text editor research (L33)

[The standalone editor task](checklist.md) calls for Rust and luma-ui in this repository. Keep the [Trazo icon](../assets/brand/concepts/text-editor.svg) separate from Notes. [Apple's TextEdit guide](https://support.apple.com/en-mide/guide/textedit/txtee6663a0e/mac) describes rich text by default, plain text conversion, automatic saving, Word, OpenDocument, HTML, Web Archive and PDF export. Treat those workflows as a compatibility checklist. At this research stage no dependency or fork had been approved.

First candidate for a future trial is [gpdoc 0.4.0](https://docs.rs/crate/gpdoc/0.4.0), released December 10, 2026. Its [MIT repository](https://github.com/hhhjin/gpdoc) and [quick start](https://gpdoc.dev/docs/quickstart/) target the same GPUI 0.3.0 as Luma. The [API](https://docs.rs/gpdoc/0.4.0/gpdoc/) covers selection, composition and history. [Plugins](https://gpdoc.dev/docs/plugins/) add styles, lists and tables. Check plugin licenses, dependency cost and Linux Command bindings separately. [Strata Editor](https://docs.rs/strata-editor/0.1.4/strata_editor/) is a second model candidate if GPUI integration or format preservation fails. RTF clipboard support alone does not establish file fidelity. [COSMIC Edit](https://github.com/pop-os/cosmic-edit) is a standalone GPL-3.0 reference with a different UI stack. Notes currently appends and removes characters at the end of a string. Reuse the window controls and session conventions.

Before choosing, round-trip a Mac TextEdit RTF containing accents, emoji, mixed styles, links and lists. Change one word and reopen it on macOS. Reject silent losses and protect unsupported originals. Check plain UTF-8 with LF and CRLF, search and replace, IME, undo, crash recovery, Finder launch and Command shortcuts. Compare cold launch, idle CPU, PSS and graphics memory against Notes on Magnolia. This initial comparison did not include a prototype, file test or performance measurement.

## January 2, 2027 · Trazo (L33)

Following the initial research, the owner chose **Trazo** in both languages and approved a standalone Rust application with luma-ui and GPDoc. The [implementation and current limits](../apps/trazo/README.md) use the pencil icon previously reserved for the editor. Notes remains independent. The package installs an XDG entry and a sibling binary without changing file defaults. The editor does not modify Finder.

The application uses the same GPUI 0.3.0 as the shell. Eleven additional package versions enter the Linux source inventory, including seven GPDoc crates, latex-rust and three font-related packages. The offline license check matched 552 versions. Release size, physical PSS, idle CPU, graphics use, cold start and the full package remain unmeasured.

Six tests passed on Linux x86-64 with the locked debug build. In [headless Sway](screenshots/2027-01-02-trazo/README.md) the editor opened a macOS textutil RTF, accepted changes and saved a separate copy. macOS textutil recovered the Spanish accents, emoji and bold text. A separate sample retained bold, italics and underline. Enter now submits the path field. Escape, undo and the unsaved edit warning were exercised. A virtual keyboard startup failure is recorded with the captures. This was not a full TextEdit interoperability test.

## January 1, 2027 · Finder file management and views

Finder moved from a read-only browser to a file manager under `experiments/gpui/src/finder`. [Finder parity](finder-parity.md) lists what is done, tested, pending and impossible. No new Cargo dependency. It calls `gio`, `zip` and `df`.

Virtual measurements on Magnolia, 1920 × 1080, six small files in the home folder, three launches each, PSS three seconds after start and CPU ticks over the following ten seconds. Before is the read-only build from the gestures copy, after is the first build of this work (before batch rename and tags):

| Build | PSS (kB) | Idle ticks | Binary (bytes) |
| --- | --- | --- | --- |
| Before | 62234, 48815, 55360 | 0, 0, 1 | 50804704 |
| After | 58604, 58849, 59120 | 0, 0, 1 | 53763592 |

The runs overlap, so no memory difference is claimed. Graphics memory, latency and photo folders were not measured.

## 2027-01-02 · Application ownership and Trazo

Adopted the [native application policy](application-architecture.md). Trazo now handles find and replace, private snapshots, confirmation before restoring copies, shared external activation and multiple windows. Finder, Settings, Terminal, Calculator, Notes and the application browser use the same activation adapter. Packaging guards Linux GPUI keyboard state. No remote release or deployment of this migration.

[Five alternating Magnolia runs](../benchmarks/application-lifecycle/README.md) in a private Luma preview reduced ten-document client PSS from 314.0 to 97.3 MiB. Confirmed one Vulkan device in a separate ten-window trace. A high simultaneous window count retained host memory after close. The resource experiment remains optional. See L70–L77 for physical acceptance. [Development frames](screenshots/2027-01-02-trazo-lifecycle/README.md) use only synthetic data. No screenshots were taken for individual timing runs or failed startup attempts.

## 2027-01-02 · Files integration

Merged 0295238 locally with application ownership at f5da0d4. Ported activation to finder/mod.rs and kept the new tab closure behavior, start-location preferences and file actions. Two role runs passed. Two folders in one launch shared a process. Closing an extra tab preserved both windows before progressive close. The [Files preview](screenshots/f5da0d4-files/README.md) passed 27 checks with a temporary home, including undo, Trash, batch rename, aliases, archives, tags and a saved Smart Folder. The probe reported a GDK disconnect when the private display shut down. This was a virtual session. The installed desktop and physical input remain unverified.

## January 2, 2027 · Files: conflicts, Get Info and previews

Copies and moves report progress and can be stopped. Taken names offer Skip, Merge, Replace and Keep Both. Folders can keep their own view. Get Info edits permissions and comments and summarizes several items. Quick Look shows PDF pages and video stills through the system's `pdftoppm` and `totem-video-thumbnailer`. Connect to Server mounts addresses that need no password through `gio`. No new Cargo dependency.

On Magnolia, 65 GPUI tests and the 29 checks of `probe-finder.sh` passed in a virtual session. Connect to Server was not tried against a server. No new resource measurements.

## January 2, 2027 · Desktop icons, app drag and the Dock

`~/Desktop` items appear on a bottom layer surface that exists only when there is something to show. It watches the folder with inotify and falls back to a three second check when the system has no watchers left, which happened on Magnolia: leftover test sessions held all 128 instances. Applications tiles can be dragged to the desktop (a symlink to the desktop entry) or to the Dock (a pin).

The Dock now draws a separator between kept applications and the ones that are only running, and replaces its drawn outline with a fainter rim, a top sheen and a wider shadow. Still missing compared with macOS: folder stacks and Trash at the end, the launch bounce for every app, the full icon menu, minimized windows and badges.

On Magnolia, in virtual sessions, 65 GPUI tests, 40 compositor tests, the 29 Files checks and 6 desktop checks passed. Graphics memory of the full screen desktop surface was not measured.

## January 2, 2027 · Login screen, accounts and changing users (L24, L69)

The owner asked for a graphical login screen, a Users & Groups pane like the one in macOS, safe user switching, and a lock that looks the same as the login. [ADR 006](architecture.md#adr-006--accounts-and-the-login-screen) records who does what. `luma-os` gains one dependency, `accountsservice` (72 KB, GPL-3.0-or-later, from Ubuntu, started on demand). The Rust lockfile gains no packages.

Checked in QEMU with a virtual display at 1280 × 800, software rendering and disposable accounts:

- Create, rename, promote and delete accounts, change passwords and turn automatic login on and off. Renaming kept the account name, number and home folder. A standard user had to enter an administrator's password.
- Log in with the graphical screen, and fall back to tuigreet when it cannot draw. Control + Alt + F2 still opened a text login.
- Two people logged in at once on consoles 7 and 8. Returning to either session showed it locked. Choosing someone who is already inside returned to that session, and the extra login screen ended.
- With one minute of inactivity the kernel reported the display off. A key turned it on, showed the lock and was not typed into the password.
- A full start with the logo. The mark stayed until the desktop appeared, except for two short black gaps while consoles changed. Before this work it vanished for the whole session start.
- Spanish texts. Two clipped labels were found and fixed.

Early in the work one key was lost when typing immediately after returning to a session while other builds were using the processor. It did not happen again in two later attempts on an idle machine.

Not checked: physical hardware, two displays with these changes, laptop batteries, video playback inhibiting the timer, and an update from a published package. Memory in the virtual machine is not comparable with Magnolia, so no figures are recorded as a result.

The Dock now ends with Downloads and the Trash, which open in Files. Their artwork is original. 81 GPUI tests passed on Magnolia and the Trash was seen opening from the Dock in a virtual session. The Trash icon does not yet show whether it is full.

## January 2, 2027 · Standard folders and default applications

The sidebar lists only folders that exist, and nothing created them for a new account, so the session now creates the missing ones where `user-dirs.dirs` places them. The package declared no default applications, so text files went to whatever editor the system had, if any: `luma-mimeapps.list` makes Trazo open text and rich text and Files open folders, and a personal choice still wins. Checked on Magnolia with 87 GPUI tests and `gio mime` over a temporary data directory. Not checked on an installed package or on the MacBook.

## January 2, 2027 · Files toolbar and Quick Look

Compared with macOS from its known design, not side by side with a Mac. Toolbar buttons share capsules, search and view options are round, the status bar is hidden unless asked for, and Quick Look no longer dims the window and has Close and Open buttons. It still sits inside the Files window, where macOS gives it its own. The menu bar repeats the app name, which belongs to the menu work.

### Updates that need new Ubuntu packages

On the MacBook Pro 12,1, started from the live drive with Alpha 4, Update Now downloaded Alpha 5 and installed nothing. Alpha 5 adds CUPS, the desktop portal, AccountsService and a font package. The drive had never downloaded Ubuntu's index, so the simulated installation failed, and the helper returned a general error before the step that asks for Ubuntu packages. Settings suggested checking the connection, at the top of the card and away from the button. The helper discarded apt's explanation.

The helper now asks for permission in this case, tells a failed download from other failures and keeps apt's output. Settings shows the reason beside the button. The container test reproduces the case for both package sets. It fails with the previous helper (exit 2) and passes with the new one. On the MacBook, `sudo apt-get update` (31.6 MB) was enough for a simulated installation to succeed with 34 new packages and no removals. The owner still has to run the real update there.

The same case ran in QEMU from the live image f436dd6, with the Alpha 4 packages plus this change and the published Alpha 5. Settings [asked for the Ubuntu packages](screenshots/2027-01-02-update-dependencies/ubuntu-packages.png), installed both Luma packages and kept Alpha 4 for Restore. Without a network it [said so](screenshots/2027-01-02-update-dependencies/download-failed.png).

Two more defects appeared there. Long text made the Settings page wider than its window and hid the buttons, so the page column now wraps. After an update replaced the running program, the Luma menu could not open Settings, Log Out, Restart or Shut Down until the next start, because Linux reports the old file with a suffix. The shell now opens the new file, and Log Out [asked as usual](screenshots/2027-01-02-update-dependencies/log-out-after-update.png) after a replacement. All 87 shell unit tests passed. Alpha 4 and Alpha 5 have this defect, so restart from a terminal with `sudo reboot` after updating them.

### Update progress and restart

The owner ran the update to Alpha 5 on the MacBook Pro 12,1 and saw no activity and no new desktop. The package log shows that it finished correctly in 48 seconds, including the two requests. The old desktop kept running because Settings only asked to sign out, and the old menu could not do it. Restarting the login service there opened Alpha 5 again in about two seconds.

Settings now shows a [progress bar](screenshots/2027-01-02-update-progress/downloading.png) with apt's own percentages and says whether it is [downloading or installing](screenshots/2027-01-02-update-progress/installing.png). The approved request keeps the Luma packages already downloaded. At the end it offers [Restart Luma](screenshots/2027-01-02-update-progress/restart.png). On a live drive this opens the new desktop without a password screen. Elsewhere, or with another person's session open, it logs out to the login screen.

In QEMU, from f436dd6 with Alpha 4 and this change, a locally signed Alpha 6 stand-in installed with its Ubuntu packages, and Restore followed by Restart Luma returned to the desktop on the restored version. The logout path outside a live drive was not exercised. The virtual display kept the last progress frame until the pointer moved. A protocol trace of a background check shows that Settings committed the final frame at once, so this belongs to the virtual display. It still has to be seen on real hardware.
