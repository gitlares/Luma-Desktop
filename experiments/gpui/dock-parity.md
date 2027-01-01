# Dock parity review

1 January 2027 · Luma `1b6232b` · macOS 27.3.1 (26C91)

The reference is the owner's Dock screenshot, read-only local preferences and Apple's [Dock guide](https://support.apple.com/en-in/guide/mac-help/mh35859/mac), [Desktop & Dock settings](https://support.apple.com/guide/mac-help/change-desktop-dock-settings-mchlp1119/mac), [folder guide](https://support.apple.com/en-au/guide/mac-help/mchl231f08fb/27/mac/27) and [shortcuts](https://support.apple.com/en-ph/102650). The reference profile uses size 35, magnification 80, auto-hide and minimization into the app icon. These are comparison settings, not proposed defaults. No macOS preference was changed. No reference artwork is distributed.

In the supplied capture, a resting icon face spans about 56–58 image pixels, centers are about 74 pixels apart and the shelf is about 98 pixels high. The raised face reaches about 126 pixels and extends about 56 pixels above the shelf. These are image observations, not Apple constants. Compare ratios with matching icon types and device scales. A still image cannot establish easing, delays or interrupted motion.

The Luma column is a source review. The last column identifies work beyond GPUI. “Existing” means the current compositor path can be exercised first. “Shared” means coordinate before changing common geometry or messages. Pending features are targets, not product claims.

| Function | macOS reference or target | Current Luma | Remaining work | Compositor |
|---|---|---|---|---|
| Geometry | Compact rhythm, aligned bases, curved shelf | 12 logical units between slots, shelf height size + 20, radius 21 | Measure visible margins by icon type and edge. Match corner curvature and alignment | Shared for shelf bounds |
| Glass and shadows | Translucency, fine rim and contact shadows | Compositor glass plus tint, pale fallback, small shadows | Verify contrast over light, dark and moving content, including during reveal | Shared for backdrop |
| Appearance and scale | Readable in light and dark, sharp across densities | Fixed dot, label and rim colors. Logical sizing with rounded growth | Theme colors and physical alignment tests at 1×, 1.5× and 2× | Existing |
| Labels and indicators | Name tracks its tile, open apps have optional dots | Labels, four-unit dots and window-derived activity | Delay, edge clamping, long names, distinguish running from windows | App lifecycle needed for windowless apps |
| Badges | App-defined attention or count | No Dock badge model | Define source, clear behavior and accessibility. Never infer unread counts from all notifications | App integration |
| Magnification | Cursor follows a continuous wave, raised tiles remain clickable | Cosine weights, exponential smoothing, raised hit regions. Pointer indexed against resting slots | Test mismatch at edges, between neighbors and during reversals. Retain a stable target | Existing |
| Launch and attention | Distinct launch and attention bounces | One 560 ms launch sequence | Handle rapid launches, readiness, attention and cancellation | Attention and lifecycle events |
| Reveal and hide | Edge reveal, interrupted hide returns smoothly | Edge messages and slide. Settings can recreate the layer | Check reversals, menu hold and disabled motion on all edges | Existing, shared if edge logic changes |
| Open and restore | Launch, activate or restore | Six fixed actions plus matching desktop entries, activation by app ID | Exercise multiple windows and workspaces, refine app identity | Existing for app activation |
| Minimize | Genie or Scale to a tile or app, reversible | Can restore an app, no individual previews or effects | Per-window targets, thumbnails, minimized state and animation | Yes |
| Drag | Reorder, insert gaps, pin, remove shortcut without deleting file | Fixed first six, external pins stored by ID, no drag editing | Stable order, interrupted gap animation, cancel, remove threshold, persistence | Shared for fixed list, external drag needs DnD |
| File drop | Open files with a compatible app | Click launches without dropped files | Validate URI list, MIME support and launch outcome | Wayland drag and drop |
| Modified click | Command reveals, Option hides current app, Option+Command hides others | Generic primary click | Finder reveal, targeted hide and hide others. Test Control+Shift temporary magnification | Targeted hide |
| App menu | Secondary, Control-click or hold, windows, Show All, Hide, Quit, Option for Force Quit | Secondary click toggles pin menu for eligible external apps | Stateful menu, window list, overview, safe target validation and explicit force action | Yes for window and app actions |
| Options | Keep, open at login, show in Finder | Keep or remove matching external pins | Login integration and reveal real desktop entry | Session and Finder |
| Keyboard | Option+Command+D, Control+F3 with Fn as needed, arrows and Return | No dedicated Dock keyboard focus path | Global actions, focus return, selection, Escape, keyboard menu | Yes |
| Recent apps | Separate group of up to three eligible unpinned apps | Open unpinned windows share the main row, disappear on close | Recent history, opt-out, deduplication, separators | Existing for observed apps |
| Folders and Trash | Fan, grid, list, order, Trash state | No file zone | Folder modes, sorting, directory changes and safe Trash operations | DnD for drops |
| Settings | Size, magnification, three edges, auto-hide, launch animation, indicators, recents, minimize effect and destination | First six supported in preferences, panel reloads on change | Last three missing. Test live changes and restart persistence for every control | Shared for minimize |
| Divider | Context menu and drag to resize | No divider handle | Shared settings path, continuous preview and commit on release | Shared geometry |
| Frame pacing | Follow refresh during motion, stop at rest | Animation requests while moving. Hover can still invalidate with magnification off | Check idle callbacks and presentation tails under motion and interruption | Existing timing if available |

## First proposed delivery

Limit the change to GPUI magnification and hit testing. Test the current mapping before replacing it. Sweep across the first, middle and last tiles, reverse halfway, leave and return, click the raised portion and pause at a boundary. Compare the visible selection, tooltip, maximum and actual click target. A moving hit target must not create a feedback loop. Check disabled magnification and reduced motion. Preserve pinned order, messages, shared bounds, default preferences and artwork.

Use matched Mac and Luma crops for idle, first, center, between tiles and end. Keep private captures local. Measure equivalent release builds on physical HDMI with the viewer closed, fixed profile, app set and wallpaper. Record three idle and three matching pointer runs per build. Separate panel and compositor CPU, PSS, graphics memory, presentation intervals (median, p95, p99), missed refreshes and idle frame counts. At 75 Hz a refresh takes about 13.33 ms. Distinguish presentation intervals from CPU render time. Check residual wakeups with the pointer still. Report any material resource increase and visual differences before integration.

## Code references

- [Drawing, motion, input and menus](src/dock.rs)
- [Running applications and stored pins](src/running.rs)
- [Preferences and controls](src/settings.rs)
- [Panel state changes](src/session.rs)
- [Shared geometry](../dock_layout.rs)
- [Physical client observations](../../docs/external-windows.md)

## Magnification trial · 1 January 2027

The first comparison reproduced a stale tooltip after a quick pointer move. At x=840 the old layer showed Applications over Finder. At 937 it showed Applications over Notes, and at 1080 it showed Calculator over Settings. The candidate resolved all three using the displayed click bounds. Clicking at (1080, 1008) above the shelf opened Settings, which closed with Command+W. The first midpoint shifts by 3.5 logical units at size 35 and peak 80. Position tests exercise both ends and all midpoints with 6, 12 and 32 items. The motion response remains an approximation. The reference has denser spacing and a smaller icon face relative to the nominal tile.

Both builds used the same compositor (SHA-256 prefix `705d9686`), physical 1920 × 1080 HDMI output at 74.973 Hz, scale 1, auto-hide, six tiles and a private wallpaper. The old compact panel was `f4518d97`, the candidate `c5064fe4`. Capture and remote viewing were off during samples. A local input driver moved the pointer along x=960+125 sin(4.5t), y=1052, at 150 updates/s. Each build ran three idle and three motion samples of six seconds each. The pointer rested on the magnified Dock for idle. Captures followed the measurements. Private originals are archived outside Git.

| Median of three trials | Previous | Candidate |
|---|---:|---:|
| Idle CPU, percent of one core | 0 | 0 |
| New idle KMS flips | 0 | 0 |
| Panel CPU in motion, percent | 3.829 | 3.995 |
| Compositor CPU in motion, percent | 2.330 | 2.164 |
| Combined CPU in motion, percent, median of sums | 5.993 | 6.492 |
| Combined idle PSS, MiB | 91.71 | 81.33 |
| Combined motion PSS, MiB | 91.71 | 78.72 |
| Combined reported VRAM, MiB | 86.20 | 86.20 |
| KMS interval p50 / p95 / p99, ms | 13.338 / 13.339 / 13.339 | 13.338 / 13.339 / 13.339 |
| Motion intervals above 20 ms, all runs | 0 | 0 |
| Compact executable bytes | 27,197,984 | 27,196,064 |

Combined CPU percentages per motion run were 7.490, 5.993, 5.992 before and 6.492, 6.658, 5.993 after. Medians of separate processes need not sum to the median of paired totals. PSS fluctuated with shared pages. These short sequential trials cannot establish a memory saving or a sustained CPU regression. KMS measures display cadence, not input latency or unique panel frames. Repeat with interleaved builds before integration. Check additional scales and edges separately.

## Depth and CPU follow-up · 1 January 2027

The Dock now places each face directly, skips cosine work for distant items and sums visible expansion once. One size-aware shadow replaces the pair of default shadows for native Dock faces. Installed apps keep their artwork. A shaded transparent layer uses the existing compositor backdrop and the panel's light or dark appearance. No new framebuffer, service, dependency or compositor change was required. Shared pitch and shelf geometry remain unchanged.

The initial series overlapped with another build and virtual sessions. We excluded the entire series and restarted the same HDMI lab in order B, A, C, C, A, B. A was the original build, B the first magnification trial and C the new compact GPUI build (SHA-256 prefix `6edc6fe8`). We sampled for other Luma sessions and Rust builds every half second during the six repeats. None were observed. Each boot had one six-second stationary sample and two six-second sweeps. The physical conditions and pointer curve matched the prior test. Run `python3 -I experiments/gpui/measurements/dock.py SESSION_LOG` in an isolated, timed lab with local lab input enabled. Magnolia required the optional privileged meter for restricted process memory data.

| Median | Original A | Magnification B | Depth C |
|---|---:|---:|---:|
| GPUI motion CPU (% of one core) | 4.205 | 4.352 | 4.195 |
| Compositor motion CPU (%) | 2.450 | 2.516 | 2.458 |
| Combined motion CPU (%) | 6.654 | 6.910 | 6.685 |
| Combined stationary CPU (%) | 0.011 | 0.037 | 0.011 |
| Combined motion PSS (MiB) | 79.75 | 80.13 | 79.74 |
| Combined reported VRAM (MiB) | 86.20 | 86.20 | 86.20 |
| Combined graphics engine time per sweep (ms) | 159.62 | 162.72 | 162.27 |
| Motion presentation interval p99 (ms) | 13.339 | 13.339 | 13.339 |
| Motion intervals above 20 ms | 0 | 0 | 0 |
| Stationary flips by boot | 0, 0 | 3, 0 | 0, 0 |
| Executable bytes | 27,197,984 | 27,196,064 | 27,193,632 |

The process CPU clocks include process threads and exclude reaped children. The earlier tick-based samples are coarser. The four paired CPU totals were A (6.902, 6.305, 7.372, 6.406), B (7.007, 6.660, 7.034, 6.812) and C (6.952, 6.353, 6.960, 6.418). Differences between A and C are small compared with run-to-run variation. No sustained speedup over A has been established. Whole-output KMS cadence can include cursor updates.

Private physical captures cover first, middle, last, between tiles, hidden, dark, reduced motion and disabled magnification. The latter two Dock crops matched exactly. The raised Settings target opened and closed. Compared with the Mac reference, icon spacing and the shelf silhouette still differ. Side placement and fractional scaling remain unverified in this trial.

### Dock geometry on physical HDMI, 2027-01-01

The macOS 27.3.1 (26C91) reference uses size 35 and maximum 80.
At 2× the approximate center spacing is 74 pixels and the shelf is 98 pixels
deep. The new profile maps these to 37 and 49 logical units. Six resting
items occupy 234 × 49 instead of 290 × 55, with a five-unit screen gap.
The first three magnified images are approximately 63, 55 and 36 units
against 63, 55 and 38 in the reference. Artwork bounds vary by app.
The preview uses the same geometry. Existing preferences are preserved.
Rebuild both the compositor and panel together for the new layer dimensions.

Two clean boots per variant in A/B/B/A order on Magnolia, 1920 × 1080
at 74.973 Hz, bottom edge, auto-hide enabled, six icons, size 35 and
maximum 80. Each boot included six seconds stationary and two six-second
pointer sweeps at 150 input samples/s. Medians combine panel and compositor
per sample before aggregation. A is dc3c3bc and B includes the geometry change.

| Measurement | A | B |
|---|---:|---:|
| Stationary CPU (% of one core) | 0.011 | 0.011 |
| Stationary PSS (MiB) | 80.27 | 80.18 |
| Stationary flips | 0 | 0 |
| Motion CPU (% of one core) | 6.63 | 6.39 |
| Motion PSS (MiB) | 80.29 | 80.16 |
| Reported VRAM (MiB) | 86.20 | 86.20 |
| Graphics engine time per sweep (ms) | 160.72 | 164.28 |
| KMS presentation interval p99 (ms) | 13.339 | 13.339 |
| Motion intervals above 20 ms | 0 | 0 |

CPU ranges overlap (6.286–6.830% and 6.247–6.696%). Graphics engine
time increased about 2.2% in this sample. More runs would be needed to
establish a sustained change. KMS includes pointer updates and measures
whole-output presentation. Private captures cover rest, both ends, center
and dark appearance. Clicking the raised Settings icon opened Settings.
Side placement, fractional scaling and auto-hide at the highest tip of
the wave still need physical verification.
