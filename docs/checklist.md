# Luma Desktop checklist

Reference build `5ca361f`. Check each item when its stated outcome is verified. Hardware checks have separate boxes. Use the ID in issues and test reports. See the [roadmap](roadmap.md) and [packaging guide](../packaging/README.md).

## Priorities before adding more applications

This queue sets the order of work. Existing test results below remain scoped to their original hardware and builds.

| Priority | Pending verification or implementation |
| --- | --- |
| Critical | Recover after compositor crashes (L60), including safe reauthentication and document recovery (L61). |
| Critical | Secure automatic locking across all outputs (L24, L69). |
| Critical | Suspend and resume, including lid close, external displays and input recovery (L80). |
| Critical | Reliable two-finger scrolling on a physical trackpad (L01). |
| Critical | Restore focus after closing popups, dismissing menus and losing clients (L26). |
| High | On-demand XWayland compatibility (L62). |
| High | Validate external GTK, Qt, Electron, browser and creative applications (L26, L63). |
| High | Refresh physical RAM, CPU and VRAM measurements with comparable workloads (L29). |
| High | Reliable permanent installation, reboot without live media, updates and rollback (L34). |
| Medium | Third-party global menus (L31). |
| Medium | Fluid animations and transitions (L79). |

- [ ] L80 · Verify suspend and resume with repeated sleep cycles on battery and AC. Check lock coverage before displaying content, reconnect displays and restore keyboard, pointer, networking and audio.
- [ ] L81 · Reassess compositor rendering after the stability work. The [compositor manifest](../experiments/compositor/Cargo.toml) enables Smithay GL. Both `vulkan-lab` and `wgpu-lab` remain experimental, optional features. Record the actual backend separately for the compositor and GPUI in future measurements.

## Daily-use blockers

- [ ] L01 · Restore two-finger scrolling on physical trackpads. Check both axes, natural direction, precise deltas, gesture end and mouse-wheel fallback.
- [ ] L02 · Resize windows by dragging edges and corners. Verify the pointer shape, minimum sizes, release and cancellation in native and external apps at fractional scale.
- [ ] L03 · Recheck the reported stuck window-control marks on a physical MacBook after updating. Leave upward slowly and in one motion, including through the top window edge.

- [x] L54 · Reproduce and fix Command–V in Brave. Test the address bar, web inputs and cross-app clipboard transfers on Wayland. Check Control–V separately, key release and terminal shortcuts.

## Application compatibility

- [ ] L31 · Integrate global menus from GTK and KDE with the focused application. Reuse native actions, keep local menus accessible, expose window actions for clients without exports and include L48 and L49. Exported menus and Help search work in virtual tests ([results](gtk-bridge.md#implementation)). Physical checks, window actions and L48 remain.
- [ ] L62 · Support legacy X11 clients through on-demand XWayland. Verify lifecycle, focus, keyboard, clipboard, drag and drop, scaling and window integration.
- [ ] L63 · Review Brave frame integration separately on native Wayland. Compare browser decorations, shadows, corners, hit regions and scaling with native windows and check for double borders.

## Session safety · required before daily use

- [x] L68 · Verify the [manual compositor lock](session-lock.md), failed authentication, helper termination and recovery entry on two virtual displays.
- [ ] L69 · Lock Screen pane with idle timeout, password delay, message and a manual lock action, verified in a [virtual machine](session-lock.md). Sleep policy and physical displays remain. Preserve settings across sessions. Keep account management in Users & Groups.
- [ ] L24 · Validate the lock on physical hardware. Cover every output before suspension and on hotplug. Test manual lock, inactivity, lid close, wake, user switching and locker failure. Keep inactive sessions isolated. Switching and inactivity pass in a virtual machine with one display.
- [ ] L25 · Verify bounded panel and Dock recovery while independent applications and documents stay open. Test repeated failures and a safe fallback.
- [ ] L60 · Recover the session after a compositor crash or interrupted login. Provide a safe route back to authenticated login, prevent restart loops and restore supported applications and workspaces with user consent.
- [ ] L61 · Recover unsaved work in native apps. Test interrupted writes, drafts and explicit discard. Distinguish reopening a window from restoring its contents.
  - [ ] Verify [Notes autosave](../experiments/gpui/notes.md) on the installed desktop after logout, reboot and disk exhaustion. Repeat with two sessions. Check the most recent confirmed save after forced termination.

## Quick fixes and verification

- [x] L04 · Verify upward exit from the window controls in a virtual Wayland session. Physical verification stays open below.
- [x] L05 · Keep the glass sidebar flush with the content along the inner edge.
- [x] L06 · Prefer Luma Terminal in the Luma catalog and preserve the native Dock pin on upgrade.
- [x] L07 · Read private wallpapers from the user's data directory, including a PNG alternative for Hello Grey.
- [x] L08 · Give the battery an outline and inset fill.
- [ ] L09 · Verify the battery on a laptop at low charge, full charge and while plugged in, in light and dark modes.
- [ ] L10 · Verify brightness, mute, volume and Fn + F1–F12 on the MacBook without leaving the session.
- [ ] L11 · Select each private wallpaper, restart Luma and confirm the choice persists.
- [ ] L12 · Link the installation guide from the project overview and verify it on a clean Ubuntu machine.

## Daily use

- [ ] L13 · Detect the keyboard model separately from the language. Allow layout changes and remember the choice.
- [ ] L14 · Implement shared luma-ui text fields with focus, caret, selection, clipboard, dead keys, accents and IME support.
- [ ] L15 · Match Dock reveal and dismissal timing, keep glass aligned throughout motion and verify all three edges with reduced motion on and off.
- [ ] L16 · Prompt for Wi-Fi credentials directly from the menu. Test cancellation, errors and reconnecting without logging secrets.
- [ ] L17 · Route previous, play/pause and next to the active media player.
- [ ] L18 · Validate trackpad gestures on hardware, including interrupted swipes, pinch, scrolling and reconnect.
- [ ] L19 · Animate desktop switches consistently for the keyboard and trackpad. Respect reduced motion.
- [x] L20a · Use the BenQ GW2780 as the main HDMI display at 1920 × 1080 and 60 Hz while extending to the MacBook Pro panel at 2560 × 1600 and 1.75×.
- [ ] L20 · Verify repeated HDMI reconnect, sleep and wake on the MacBook and monitor.
- [ ] L64 · Compare trackpad pointer acceleration and fine control at low and high speeds on the same hardware.
- [ ] L65 · Compare two-finger scrolling momentum and deceleration after release. Avoid adding a second inertia curve to clients that already implement it.
- [ ] L66 · Tune boundary resistance, spring return, swipe thresholds and interruption with reduced motion on and off.

## Settings and session safety

- [ ] L21 · Use one Settings process, window and Dock entry across concurrent section requests.
- [x] L22 · Manage signed updates, activity states, errors and rollback in [Settings](../packaging/deb/updates.md). Keep privileged operations outside the UI.
- [ ] L23 · Show the current account in Settings. Allow editing the display name without changing the login, UID or home folder. Validate account creation, authorization and login recovery in a disposable installation.
- [ ] L26 · Verify window movement, popups, focus and Dock pinning with GTK, Qt, Electron, browsers and Blender.

## Performance, integration and delivery

- [ ] L27 · Resolve retained memory after 100 Search cycles. Compare separate, transient and reusable windows on Magnolia before changing the default.
- [ ] L28 · Measure GPUI optimizations individually, including fonts, atlas, buffers and worker count. Preserve fallback support.
- [ ] L29 · Track PSS, VRAM, CPU, wakeups and frame times at rest and under load on the same physical display.
- [ ] L30 · Consolidate common controls in luma-ui and verify visual consistency at fractional scales.
- [ ] L32 · Implement interruptible minimize and restore effects with correct Dock targets across displays.
- [ ] L33 · Validate [Trazo](../apps/trazo/README.md), the standalone Rust editor using luma-ui and GPDoc, on Magnolia. Check document fidelity, keyboard behavior, recovery and resource use.
- [ ] L34 · Ship one checksummed **Stable** ISO with two clear choices, **Try Luma** and **Install Luma**.
  - [ ] Match the [Ubuntu Desktop 26.04 LTS installer](https://documentation.ubuntu.com/desktop/en/latest/tutorial/install-ubuntu-desktop/) capabilities on supported hardware. Record each feature as verified, pending or unavailable with its reason. Start with the existing Calamares integration. Review calamares-settings-ubuntu-common against the [Kubuntu](https://cdimage.ubuntu.com/kubuntu/releases/26.04/release/kubuntu-26.04-desktop-amd64.manifest) and [Lubuntu](https://cdimage.ubuntu.com/lubuntu/releases/26.04/release/lubuntu-26.04-desktop-amd64.manifest) image manifests and review licenses before reuse. If gaps remain, compare [Ubuntu Desktop Provision](https://github.com/canonical/ubuntu-desktop-provision) and Subiquity for those requirements, particularly TPM-backed encryption and automated installation. Confirm offline setup and boot without installer services in the installed session.
  - [ ] Include accessibility from the first screen, keyboard detection and testing, optional Wi-Fi/Ethernet, offline setup, interactive and automated installation, default and extended app sets, optional media codecs and installation updates.
  - [ ] Match storage options for the target Ubuntu LTS release. Cover whole-disk installation, resizing and installation alongside another OS, multiple disks, mount points, swap and supported advanced layouts. Validate LVM and ZFS availability against the actual Ubuntu image. Detect BitLocker and Intel RST constraints without modifying protected volumes.
  - [ ] Offer hardware-backed encryption only on qualified hardware after validating TPM, Secure Boot, recovery keys and updates against the [Ubuntu LTS requirements](https://documentation.ubuntu.com/release-notes/26.04/summary-for-lts-users/). Keep passphrase encryption available independently.
  - [ ] Set a computer name and account credentials, require a password by default, allow explicit automatic login where supported, and retain locale, keyboard and time zone through reboot.
  - [ ] Boot a live desktop without writing to the internal disk. Offer the same installer from the live session.
  - [ ] Keep setup short. Select language, keyboard, time zone and destination. Create the first user and password during installation. Show the disk changes and require explicit confirmation before writing.
  - [ ] Boot the installed system without the USB drive and sign in with that account. Default to Stable. Verify switching to Development and back in Settings → Software Update, including persistence across reboot and rollback.
  - [ ] Offer optional LUKS encryption during guided setup. Keep ext4 as the simple default. Test unlocking at boot with local keyboard layouts, encrypted swap, recovery and updates. Verify the installed disk independently of live USB persistence.
  - [ ] Provide advanced manual partitioning, EFI partition reuse, dual boot and a separate /home with an explicit choice to preserve its contents. Validate supported file systems and show exactly which partitions will be formatted.
  - [ ] Detect optional proprietary drivers and firmware during setup and in Settings. Explain the license and hardware match, require opt-in and verify package signatures, Secure Boot enrollment, offline fallback, kernel upgrades and recovery to the previous driver. Review redistribution terms before including anything in an ISO.
  - [ ] Verify the image checksum, live boot, cancellation, clean installation and first signed update in an isolated VM before hardware tests.

## Battery and on-screen indicators

- [ ] L35 · Distinguish external power, charging, plugged in without charging and battery use. Show the power source even when charging is paused.
- [ ] L36 · Adjust battery colors by remaining charge. Test transitions at the thresholds with a non-color cue for low charge.
- [ ] L37 · Animate small changes to brightness and volume from the current fill. Test held keys, reversals, mute and reduced motion.
- [ ] L38 · Match HUD translucency and edge contrast over bright and dark content. Verify that the overlay never steals focus.

## Responsiveness checks for every release

- [ ] L39 · Synchronize animation frames with each display. Record missed frames and p99 frame times.
- [ ] L40 · Redraw only damaged regions and verify partial updates during scrolling.
- [ ] L41 · Confirm no unnecessary rendering or polling when the screen is static.
- [ ] L42 · Load resources asynchronously and cancel obsolete work.
- [ ] L43 · Reuse textures and buffers. Verify resource release after repeated open and close cycles.
- [ ] L44 · Keep blocking operations off the UI thread. Test slow and unavailable services.
- [ ] L45 · Measure keyboard and pointer latency through presentation, not just event dispatch.
- [ ] L46 · Verify native release binaries for first-party apps on each target architecture.
- [ ] L47 · Check worker and thread counts under parallel loads and after returning to idle.

## Verification record

Build 5ca361f verified L54 on Magnolia in a private Wayland session. The [clipboard test](../experiments/compositor/probe-clipboard.py) checks a GTK editor, a Brave page, the address bar, a second process after source exit and modifier release with the Latin American layout. See the [compatibility notes](external-windows.md#clipboard) and [screenshots](screenshots/README.md). L55 passed the [MIME tests](../experiments/compositor/probe-formats.py) and a native Notes round trip.


Build 921e766 passed 42 compositor tests and 48 panel tests on Magnolia. The privileged uinput test was skipped. The private virtual session passed 31 input checks in `probe-input.py`, including both scroll axes, wheel fallback, gesture cancellation and preference persistence. `probe-resize.py` checked a separate Wayland client, stale serial rejection, size limits and button release. Focus, drag, launcher and window control probes also passed.

The following original frames use the release compositor and compact GPUI clients at 1920 × 1080 on Magnolia. They use demo data and synthetic input. L01, L02 and L18 remain open for hardware verification. Run `probe.py --resize` with Notes at the chosen LUMA_SCALE.

| Scene | Before | Drag | Opposite corner | Escape |
| --- | --- | --- | --- | --- |
| Notes 1× | [Original](screenshots/921e766/original-1.png) | [Resize](screenshots/921e766/resized-1.png) | [Anchor](screenshots/921e766/anchored-1.png) | [Cancel](screenshots/921e766/cancelled-1.png) |
| Notes 1.5× | [Original](screenshots/921e766/original-1.5.png) | [Resize](screenshots/921e766/resized-1.5.png) | [Anchor](screenshots/921e766/anchored-1.5.png) | [Cancel](screenshots/921e766/cancelled-1.5.png) |

In [resized Settings](screenshots/921e766/small.png) at 1×, [scrolling](screenshots/921e766/scrolled.png) revealed the lower options. Cancelling a [three-finger swipe](screenshots/921e766/swipe.png) restored the [same frame](screenshots/921e766/returned.png) byte for byte.

Build 4325681 passed 37 compositor tests and 47 panel tests on Magnolia. The virtual Wayland probes ran at 1920 × 1080, scale 1, with a release compositor and compact panel. Compare [idle](screenshots/4325681/buttons.png), [hover](screenshots/4325681/hover.png), [upward exit](screenshots/4325681/exit-up.png), [window exit](screenshots/4325681/exit-window.png) and [Settings](screenshots/4325681/settings.png). Both exit regions match idle exactly. The physical MacBook report remains open. The package uses the standalone launcher and does not include the experimental trackpad implementation.

The Spanish Trackpad page was exercised with virtual devices on Magnolia at 1920 × 1080, scale 1, build 921e766. See [Point & Click](screenshots/921e766/page.png), [Scroll & Zoom](screenshots/921e766/scroll.png) and [More Gestures](screenshots/921e766/gestures.png).

## Application menus and switching

- [ ] L48 · Align global menu order, section grouping, labels, shortcuts and enabled states across applications with the macOS interaction model. Test when focus changes and when an app exports only some actions.
- [ ] L49 · Add a searchable Help menu. Find commands by localized name, reveal their menu path, highlight the match and allow keyboard activation. Keep application help accessible.
- [ ] L50 · Resolve names and icons in Command–Tab through the shared desktop entry catalog. Verify Calculator and an unknown external app without adding per-app switcher rules. Use a safe display fallback when metadata is missing.
- [ ] L51 · Compare Command–Tab translucency and contrast over light and dark windows, including reduced transparency.

## Login and regional settings

- [ ] L52 · Evaluate a native graphical luma-ui greeter with greetd. Preserve authentication, keyboard layout selection, accessibility and a recovery path. Today the login prompt uses tuigreet.
- [ ] L53 · Let the user select an IANA time zone during setup and in Date & Time. Apply it immediately to the panel and apps. Verify persistence across logout, reboot and software updates on installed and persistent live media. Keep clock synchronization separate.

## Everyday desktop features

- [ ] L67 · Expand clipboard checks to Qt, Electron, sandboxed apps, file operations in Finder and unclassified desktop entries.

- [x] L55 · Provide a shared clipboard across native and external apps for text, PNG images and file URI lists. Test copy, cut and paste, source exit, large transfers and sensitive content. Include L54 as a regression case.
- [ ] L56 · Add Trash to the Dock and Finder. Follow the freedesktop Trash specification, support removable volumes, restore original locations and confirm permanent deletion.
- [ ] L57 · Complete Finder with macOS interaction parity. Check sidebar locations, mounted drives, search, view modes, tabs, Quick Look, drag and drop, keyboard navigation, file operations, conflict handling and undo.
- [ ] L58 · Add Bluetooth management in Settings and the menu bar. Test discovery, pairing confirmation, connect, disconnect, forget, reconnect and unavailable adapters.
- [ ] L59 · Handle stale repository metadata during updates. Reproduce an old InRelease paired with a new Packages index. Retry safely with fresh metadata, retain the last verified index on failure and preserve signature and digest verification.

## Native application lifecycle

See the [audit and ownership matrix by application](application-architecture.md) and [Magnolia measurements and raw data](../benchmarks/application-lifecycle/README.md). In the virtual Luma preview, ten Trazo documents shared one process and client PSS dropped from 314.0 to 97.3 MiB. Physical session checks remain open below.

- [ ] L82 · Fix Command+Q in Notes. On [Magnolia with Alpha 4](screenshots/alpha4/hdmi/validation.md), the window closed but the Notes process kept running. Verify that Quit exits the process and reopening Notes restores the last confirmed save.
- [ ] L70 · Enforce the [single-instance policy](application-architecture.md) across direct and desktop launches in two physical sessions.
- [ ] L71 · Verify multi-document Trazo, staged quit, independent history and duplicate file handling on the physical desktop (L33).
- [ ] L72 · Repeat the graphical process audit on a packaged session with the panel, plugins, Notes and transient shell utilities (L27, L47).
- [ ] L73 · Check simultaneous activation, focus tokens, Settings sections (L21), Dock, search and file associations.
- [ ] L74 · Validate draft recovery after disk exhaustion, interrupted saves, session loss and explicit discard (L60, L61).
- [ ] L75 · Verify multi-window close and PTY independence with active jobs and separate Spaces on Magnolia.
- [ ] L76 · Compare shared resource retention, GPU allocations, frame pacing, power and font coverage on physical hardware (L28, L29, L30).
- [ ] L77 · Run [automated lifecycle probes](../benchmarks/application-lifecycle/README.md) in the release gate and verify against the installed build.

## Screen savers

- [ ] L78 · Add screen savers and a Screen Saver section in Settings. Include selection, preview, idle delay and persistent preferences. Coordinate with display sleep, power saving and the secure session lock. Dismissing a screen saver must never bypass authentication.

## Motion quality

- [ ] L79 · Compare the following workflows side by side with a real Mac at matched refresh rates. Record input-to-frame latency, missed frames, p99 frame time, CPU and memory on physical hardware before and after changes. Honor Reduce Motion and stop rendering when idle.
  - [ ] Resize native and external windows from every edge and corner. Keep the dragged edge under the pointer and avoid jumps, stretched content, blank frames and stale shadows.
  - [ ] Keep Dock magnification, auto-hide, reveal and reordering continuous through fast pointer reversals. Check transparency and icon hit areas.
  - [ ] Minimize and restore applications to their actual Dock targets. Reverse the transition midway without a position or opacity jump.
  - [ ] Open, type, change categories and dismiss Luma Search (Spotlight workflow). Preserve focus, accept input during transitions and cancel stale results.
  - [ ] Check workspace swipes, Overview and App Windows for matching gesture distance, momentum and interruption behavior.
