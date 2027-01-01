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
