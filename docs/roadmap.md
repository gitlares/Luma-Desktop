# Luma desktop workflows

These are product requirements and proposed milestones. The current lab starts with two desktops, Control + Left / Right switching, a Command + Tab application cycle, a separate Notes process and bounded panel and compositor recovery. Overview, App Windows, global search and hot corners remain targets. Keep desktop thumbnails inside the future overview rather than adding permanent workspace numbers to the menu bar. Luma uses English feature names across locales, including Files, Overview and App Windows. Trazo retains its Spanish name.

## Design identity

Use the [Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines/) as a reference for familiar keyboard workflows, accessibility and visual hierarchy. Build original controls in luma-ui. Use Inter and original or compatibly licensed icons, cursors, sounds and wallpapers. Link to external guidance instead of reproducing its diagrams or text. Record asset origins and license terms before distribution. Luma is an independent Linux desktop unaffiliated with Apple.

## Who Luma is for

Luma is an experiment in bringing macOS habits to Linux. It also has a practical purpose: give Macs that Apple no longer supports a second life on Linux, and let their owners feel at home. Both goals guide the workflows below. See [older Macs](#older-macs) for the current state.

Luma is a desktop environment, not a Linux distribution. Our Ubuntu-based image exists only for testing and for controlling the experience in our experiments. We do not intend to create another distribution or add to Linux fragmentation.

## What the user should be able to do

| Workflow | Entry point | Result to verify |
|---|---|---|
| [Spaces](https://support.apple.com/guide/mac-help/work-in-multiple-spaces-mh14112/mac) | Control + Left / Right, horizontal trackpad swipe, or the overview strip | Switch desktops and restore each desktop's last valid focus, stacking order and window positions. Create, reorder and remove spaces without closing clients. Move windows by dragging to a space or dwelling at an edge. |
| [Overview](https://support.apple.com/guide/mac-help/view-open-windows-spaces-mission-control-mh35798/mac) | Control + Up, Overview key, upward trackpad swipe or assigned corner | Arrange the current desktop's windows without overlap. Show a strip of desktops and full-screen spaces. Click or navigate with arrows and Return to select. Drag a window to another or new desktop. |
| App Windows | Control + Down, downward trackpad swipe or Dock action | Show only the target application's windows, including a separate minimized section. Selecting a window in a different space follows it and restores focus. |
| Show Desktop | Assigned shortcut, gesture or corner | Reveal the desktop temporarily. Restore the original stack on exit without changing minimized state. |
| [Application launcher](https://support.apple.com/guide/mac-help/mh35840/mac) | Command + Space for search, Apps in the Dock for a Launchpad-style grid | Browse installed applications, filter by localized name or keyword, and open the selected result with Return. Use one XDG application index for both views. Distinguish opening an app from starting a second instance. |
| [Hot corners](https://support.apple.com/guide/mac-help/perform-quick-actions-with-hot-corners-mchlp3000/mac) | Move the pointer into an assigned display corner, optionally holding modifiers | Assign any corner to an overview, the launcher or Show Desktop. Allow Off, a modifier guard and one activation per entry. Offer lock only after a secure lock exists. |
| Full screen and Split View | Green control, window menu, Control + Command + F for full screen | Give full-screen content a dedicated space. Pair compatible windows, resize the divider, and restore previous space and geometry when leaving. |
| Application and window switchers | Command + Tab, Command + grave, Shift for reverse | Select applications separately from windows of one application. Keep Dock indicators and the menu bar in sync with focus. |

Keyboard, pointer and gesture paths should invoke the same action. Escape cancels without committing a selection. Returning to a closed window must select a valid fallback. Respect reduced motion, keyboard-only navigation, input inhibition and international layouts. No global swap of Command and Control.

## Current integration priorities

1. Test external applications with their actual Wayland backend. See the [application matrix](external-windows.md). Distinguish Brave from Chrome, GTK from Qt and Electron from native editors.
2. Stabilize focus, moving windows, panel recovery, secure lock, device removal, suspension and multiple outputs. Test with disposable data and keep an independent return path.
3. Validate [GTK and KDE menu discovery](gtk-bridge.md) and add verified D-Bus model consumption. Preserve client controls whenever an export is incomplete.
4. Refine the running Dock, pin persistence, activation and restoration across spaces. Track startup memory and active graphics work on hardware.

Keep shadow falloff and volume on the visual review list. Prioritize integration failures before further cosmetic changes.

## Proposed order and acceptance tests

1. **Reliable focus and recovery.** Complete popup grabs, outside clicks, nested menus, Escape and focus restoration. Test with a GTK menu and a second Wayland client. Separate application lifetime from shell lifetime. Simulate a panel crash while editing, keep clients alive, restart the shell with bounded retries and preserve the document. A compositor failure restarts the session and reopens Luma's apps. Keeping the text of Notes is pending.
2. **Two real desktops on Magnolia.** Start Notes and Calculator on different spaces. Switch 100 times with Control + Left / Right, then move a window and remove a desktop. Verify that only visible clients receive pointer and keyboard input, the active menu and Dock match focus, and no keys stick. Repeat with an empty space, a dialog, minimized windows and a disconnected input device.
3. **Window overviews and hot corners.** Implement a shared layout for Overview and App Windows. Select, cancel, drag, close a client mid-transition and re-enter via a corner. Use pointer motion events and a single pending timer only if needed. Prevent repeated firing, accidental activation on entry from another monitor, and interference with menus, grabs, games or dragging.
4. **App discovery.** Exercise search and the grid against the same installed applications. Check localized names, duplicates, hidden entries, keyboard navigation, unavailable executables and activation on other spaces. Never pass desktop entry text to a shell. Defer file indexing and third-party search providers.
5. **Full-screen spaces, Split View, gestures and multiple displays.** Test fractional scaling, monitor removal, independent focus, saved positions, gesture cancellation and pointer-only equivalents. Verify with real hardware.
6. **Daily work trial.** Before handling private data, require a secure lock, session recovery and tested storage. Run a full working day with browser, editor, terminal and database client. Record failures, workarounds, lost state and each return to GNOME. A target of eight hours is an experiment, not a release date.

## Older Macs

The first real case is a 13-inch MacBook Pro from 2015 (`MacBookPro12,1`, Intel Iris Graphics 6100). Luma has started on it from a USB drive. The [first trial](development-log.md#january-1-2027--terminal-icon-and-two-findings-from-a-macbook) found keyboard and HDMI issues. The MacBook now drives the BenQ GW2780 over HDMI at 1920 × 1080 and 60 Hz with the built-in screen extended at 2560 × 1600 and 1.75×. The next checks cover repeated reconnects, sleep and wake. Magnolia remains the minimum reference hardware and the place for performance comparisons.

Before listing a Mac model as supported, check these on that model and record the results:

- Built-in display at its native resolution and scale, brightness, and an external monitor.
- Built-in keyboard with its layout and function keys, trackpad and gestures.
- Wi-Fi, Bluetooth, sound and camera under the chosen Linux release.
- Closing the lid, sleep, wake, battery life and temperature.
- Idle and active memory, CPU and graphics work with the same method used on Magnolia.
- A tested installation and a documented way back to macOS.

## Proposed implementation boundaries

The compositor owns focus, workspace membership, hit testing and visible surfaces. The shell presents controls and requests semantic actions. Use the same state for the Dock, menu and overview. A plugin can request an approved action, never capture the keyboard or read another client's pixels. Compare extensions to the existing Smithay scene with a separate shell preview path before committing to an architecture.

Prefer sampling existing surface textures for visible thumbnails. Avoid per-desktop framebuffers, CPU readback and continuously refreshed screenshots. Keep the current EGL/GLES compositor and Vulkan client as the measurement baseline. Inspect buffer imports and copies before considering a renderer migration.

For each step, record CPU, PSS, per-process graphics memory, presentation count at idle and frame timing under interaction on the same hardware. Compare one, two and several empty spaces. Check that memory stabilizes after repeated creation and removal, idle work returns to baseline and hidden clients do not trigger visible redraws. Capture reproducible scenes at 100%, 125% and 150%. Report missed frames, including the 13.33 ms frame budget at 75 Hz, separately from end-to-end input latency.

## Efficiency on Magnolia

Aim to use less RAM and CPU than GNOME while preserving visual quality, smooth interaction and application compatibility. The earlier 50 MiB estimate is historical. Start with the regular desktop path. Keep the two Vulkan compositor trials isolated until a measured bottleneck warrants further work.

1. Compare fresh physical sessions on Magnolia using the same Ubuntu installation, display mode, scaling, applications and content. Alternate repeated runs. Document the active services and count equivalent desktop components on both sides. Separate application costs and call out missing functionality.
2. Measure idle, opening an application, moving a window and switching applications. Report PSS, CPU, graphics memory, GPU time and presentation intervals separately. Keep the empty desktop and Notes scenes for Luma regressions.
3. Check screenshots, input responsiveness and stability. Investigate repeatable regressions before adding another rendering path. The [earlier GNOME Shell sample](development-log.md#physical-session) covers only part of the session.

### Further checks

1. Compare the panel with and without color image uploads in an isolated physical build. Track GPU allocation granularity, application image caching, font residency and allocation peaks. Retain installed icons in the normal build.
2. Compare release linking and optimization profiles on identical hardware. Report the clean build time, peak compiler memory, file size, mapped code pages and runtime PSS separately.
3. Keep the compositor and document owner resilient to panel crashes. Measure shader compilation and driver caches separately from window movement. Repeat with several overlapping applications before adding an overview.
4. Add CI for the catalog tests, workspace checks, lockfile inventory and visual probes. Keep the HDMI run as an independent physical check.

### Application discovery

Files (Command + Shift + A) and the on-demand Applications browser (Dock or Command + Space) share catalog code, installed icons and GIO launching. The browser filters names and maps the first recognized desktop category to one of eight groups. Unclassified applications remain in All. External launchers can now be pinned from a running window. Search across files, keywords and actions, reordering and recent app ranking remain open.

Maintain one catalog on demand from the [XDG application directories](https://specifications.freedesktop.org/basedir-spec/latest/) and the [Desktop Entry specification](https://specifications.freedesktop.org/desktop-entry-spec/latest/). Honor desktop file ID precedence, Hidden overrides, NoDisplay, OnlyShowIn, NotShowIn and TryExec. Include Snap and Flatpak exports when present in the session search path. Test localized names, keywords, duplicate IDs and missing icons. Verify the system GIO launcher for Exec field codes and D-Bus activation. Never interpret a desktop entry as a shell command. Verify focus and new-window behavior for running apps. Keep this proposal independent of the compositor and avoid a resident indexing service.

### Companion applications

- Luma Terminal runs independently with wezterm-term and portable-pty. The Dock opens or activates it. Continue testing Unicode input, IME, accessibility, selection, search and interactive programs. Keep UNIX control sequences intact.
- Files is an on-demand Rust file manager in the shared GPUI executable. [Files parity](finder-parity.md) is the current state. The rest of this item describes the first version. The first version reads visible regular files and directories under the session home. It ignores symlinks and special files. Space toggles a small UTF-8 excerpt. Next validate image and PDF previews in isolation, file associations, history, tabs, copy, move, trash, undo, mounted volumes and accessibility. Reuse desktop services where appropriate. A dedicated Preview editor remains a separate proposal. Review public naming and artwork before release.
- Laptop validation needs a real ARM64 Linux userspace and graphics stack, native build and dependency inventory, fractional scaling on a physical high-density display, touchpad gestures, brightness, battery reporting, lid events and suspend/resume. Keep energy policy behind a platform adapter. Seat loss now pauses the lab and it resumes afterwards, verified for console switches only. Selecting one connector is only an initial fallback for machines with multiple displays.

## Application lifecycle

Apply the [application process decision](application-architecture.md) to existing native applications before adding more. Validate on physical Magnolia, including mixed workloads, keyboard reconnects and recovery, then compare the same sequence on older integrated graphics.

## Live installer comparison

The Ubuntu 26.04 amd64 packages calamares-settings-kubuntu and calamares-settings-lubuntu, version 1:26.04.12, were inspected without installing them. Both offer guided LUKS2, ext4 by default, Btrfs and XFS, and a separate unencrypted boot partition for encrypted installations. The boot integration differs. Kubuntu uses initramfscfg and initramfs while Lubuntu uses dracutlukscfg. Both include luksbootkeyfile. Luma currently limits the installer to ext4 and disables automated encryption. Review the target image's boot stack and validate a full install, kernel update, unlock and recovery in disposable VMs before enabling encryption. Treat these packages as references. Their copyright files include GPL-3+ and LGPL-3+ terms. No configuration or assets were imported. See [L34](checklist.md) for acceptance criteria.
