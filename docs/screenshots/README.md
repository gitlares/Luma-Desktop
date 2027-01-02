# Luma screenshot history

## Fluir · working tree based on 1ed8980

[Native screen saver, two scales](fluir-1ed8980/README.md), January 2, 2027.

## Print sheet · working tree based on 3778cae

[Printer capability and layout checks](print-3778cae/README.md), January 2, 2027.

## Printing · working tree based on 9d12f03

[Preview, options and Wayland parent windows](print-9d12f03/README.md), January 2, 2027.

## Luma PDF · working tree based on 188572e

[Save dialog and portal tests](pdf-portal-188572e/README.md) on Magnolia at 1× and 1.5×, January 2, 2027.

## Login screen, accounts and lock · aa2b544

QEMU with a virtual display, January 2, 2027. Original 1280 × 800 captures at 1×, software rendering, Luma's own artwork and disposable accounts.

[Login screen in Spanish](aa2b544/login-es.png), lock in [English](aa2b544/lock.png) and [Spanish](aa2b544/lock-es.png), [Users & Groups](aa2b544/users.png), [account details](aa2b544/info.png), Lock Screen settings in [English](aa2b544/lock-screen.png) and [Spanish](aa2b544/lock-screen-es.png), and the [menu to change users](aa2b544/menu.png).

## Files · 2d438e6

Magnolia, January 2, 2027. 1920 × 1080 at 1× from `probe-finder.sh` in a virtual Wayland session, English catalog, generated demo files. [Name conflict](2d438e6/conflict.png), [PDF preview](2d438e6/quick-look-pdf.png), [video still](2d438e6/quick-look-video.png), [editable Get Info](2d438e6/info-editable.png), [Connect to Server](2d438e6/connect-server.png) and [view options](2d438e6/view-own.png). No Spanish captures and no capture of the progress line.

## Files · 677ee15

Magnolia, January 1, 2027. Original 1920 × 1080 captures at 1× from `probe-finder.sh` in a virtual Wayland session, English catalog, demo files only. Luma artwork throughout. The Applications view was captured but is left out because it shows third-party icons. No Spanish captures were taken.

[Icons](677ee15/icons.png), [list](677ee15/list.png), [columns](677ee15/columns.png), [gallery](677ee15/gallery.png), [view options](677ee15/view-options.png), [search](677ee15/search-list.png), [batch rename](677ee15/batch-typed.png), [context menu](677ee15/item-menu.png), [Quick Look](677ee15/quick-look.png), [Trash](677ee15/trash.png), [settings](677ee15/settings.png) and [Smart Folder](677ee15/smart-saved.png). The folder holds the rest of the sequence.

## Clipboard · 5ca361f

Magnolia, January 1, 2027. Original 1440 × 900 captures at 1× from a virtual Wayland session with the GPUI panel, a disposable Brave profile and a GTK test editor. The local page appends `-ok` after verifying the pasted sample. Only demo content is shown.

| Browser field | Address bar | New GTK process |
| --- | --- | --- |
| ![Web paste](5ca361f/web-paste.png) | ![Address bar](5ca361f/address-paste.png) | ![Paste after source exit](5ca361f/after-exit.png) |

Notes then pasted the recovered text, appended a character and copied the result back to GTK.

![Luma Notes with the edited sample](5ca361f/notes.png)

## Trackpad and resizing · 921e766

Magnolia, January 1, 2027. Virtual Wayland at 1920 × 1080 with demo data. [Point and click](921e766/page.png), [scroll and zoom](921e766/scroll.png), [more gestures](921e766/gestures.png) and [desktop swipe](921e766/swipe.png) at 1×. Compare [Notes before](921e766/original-1.5.png) and [after resizing](921e766/anchored-1.5.png) at 1.5×. The [checklist](../checklist.md) links the complete sequence.

## Earlier prototypes

The two images below are real virtual Wayland captures on Magnolia, Ubuntu LTS, Radeon RX 6500 XT, GPUI 0.3.0 and Inter. Both show Notes, the menu bar and the Dock at 1920 × 1080 and 150% scale. Version numbers refer to prototype manifests.

## 0.1.0 · English catalog · fcf073a

The English demo uses the compositor wallpaper texture. The private wallpaper trials are excluded from the public archive.

![Notes and the English shell](0.1.0/desktop-en-1920x1080-150.png)

## 0.1.0 · Original Spanish prototype · da84df3

![Notes and the Spanish shell](0.1.0/desktop-es-1920x1080-150.png)

## Adding a build

Save the original, unedited capture under a new version or build identifier. Record the revision, hardware, resolution, scale, scene and visible changes. Never overwrite previous images. Use demo content and check privacy and rights before publishing.

## Physical HDMI lab · 8aaa382

Magnolia, Ubuntu 26.04.1 LTS, RX 6500 XT, 1920 × 1080 at 75 Hz and 100% scale. Original frames captured from the active KMS output outside performance sampling.

- [Before, a0b8b35](8aaa382/before2-hdmi.png) and [after, 8aaa382](8aaa382/desktop-final.png)
- [First Tab](8aaa382/cycle-one.png), [second Tab](8aaa382/cycle-two.png) and [Command released](8aaa382/cycle-release.png)
- [Edited note before panel exit](8aaa382/edited-before.png) and [after recovery](8aaa382/edited-after.png)
- [Calculator on the second desktop](8aaa382/workspace-two.png) and [System Settings](8aaa382/settings-hdmi.png)

## Physical HDMI lab · 998132a

Same Magnolia output and scale. This revision keeps Notes documents in memory after closing a window and adjusts icon contrast and popup placement. The foreground applications in the two captures are [System Settings](998132a/settings-final.png) and [Calculator](998132a/second-final.png).

## Glass and Dock development builds

These unedited, disposable Wayland previews on Magnolia use the English catalog, 1920 × 1080 and 100% scale. They document visual changes only. All performance data comes from HDMI.

- [First glass and shadow preview](dd74bd6/glass-preview.png) shows the development build immediately before the diagnostic controls were split from timing in dd74bd6.
- [Four pinned applications and magnification](10abc46/dock-hover.png) shows 10abc46. Calculator and Ptyxis artwork is rendered from locally installed desktop entries. No icon theme is bundled.

## Physical HDMI lab · 33e5fd8 and a0e4296

Magnolia on Ubuntu 26.04.1 LTS, Radeon RX 6500 XT, original Luma wallpaper, 1920 × 1080 HDMI at 75 Hz, scale 1, English. These are direct captures outside the measurement intervals.

- The first [empty desktop](33e5fd8/glass-cold.png) and [animated Dock](33e5fd8/glass-dock.png) show the on-demand launch build.
- The final [desktop](a0e4296/desktop-hdmi.png), [hover](a0e4296/hover.png), [pointer exit](a0e4296/exit.png) and [Settings](a0e4296/settings.png) show the Wayland-only client build.
- With Notes crossing the Dock, compare [plain](a0e4296/off.png), [shadows](a0e4296/shadows.png), [glass](a0e4296/glass.png) and [both](a0e4296/both.png).
- See [asset provenance](../../THIRD_PARTY.md#locally-resolved-dock-artwork) before external distribution. Diagnostic builds with identical runtime code share their corresponding runtime capture.

## Wallpaper selection · ab4525c and db3dceb

The physical HDMI captures from Magnolia (1920 × 1080 at 75 Hz and 100% scale, English) include the three private wallpapers, even when only shown as previews. Originals remain in the ignored local archive under `docs/.local/hdmi/ab4525c/` and `docs/.local/hdmi/db3dceb/`. See the [recorded checks](../development-log.md#wallpaper-selection-on-magnolia). External distribution requires review of the artwork.

## Renderer comparison on Magnolia · 1 January 2027

Original HDMI captures at 1920 × 1080, 75 Hz, 100% scale, English and the default sky. Each pair shows the empty desktop and Notes with the pointer at the same location. The live clock changes between captures. [Measurements and scope](../renderer-lab.md).

| Revision and build | Empty | Notes |
|---|---|---|
| db3dceb · control | [Desktop](db3dceb/control-empty.png) | [Notes](db3dceb/control-notes.png) |
| 695e281 · GPUI trial | [Desktop](695e281/gpui-empty.png) | [Notes](695e281/gpui-notes.png) |
| 46c33cc · ash | [Desktop](46c33cc/ash-empty.png) | [Notes](46c33cc/ash-notes.png) |
| 46c33cc · wgpu | [Desktop](46c33cc/wgpu-empty.png) | [Notes](46c33cc/wgpu-notes.png) |
| a08e1ea · tuned ash | [Desktop](a08e1ea/ash-empty.png) | [Notes](a08e1ea/ash-notes.png) |
| a08e1ea · tuned wgpu | [Desktop](a08e1ea/wgpu-empty.png) | [Notes](a08e1ea/wgpu-notes.png) |

The additional [ash restart](a08e1ea/ash-restart.png) and [wgpu restart](a08e1ea/wgpu-restart.png) show the identical Notes scene. The restored physical session with the private Magnolia wallpaper is archived locally under `docs/.local/hdmi/695e281/magnolia.png`. Failed starts produced no usable desktop capture. An earlier partial ash test and a preliminary wgpu check are retained locally and excluded from the comparison.

## Finder and Network · network2 and hidpi1

Magnolia, 1 January 2027, RX 6500 XT. These original virtual frames use English demo content. Physical network screenshots stay private to avoid publishing nearby SSIDs.

- [Finder text preview](2027-01-01-network2/preview.png) at 1920 × 1080 and 1×.
- [Before the lens fix](2027-01-01-network2/network.png) at 2560 × 1600 and 2×. The initial fixture lost its escaped BSSIDs.
- [Corrected Dock corners and network fixture](2027-01-01-network2/network-hidpi.png) at 2560 × 1600 and 2×. These networks are test data.

## Dock and typography · dock2

Magnolia, 1 January 2027, Radeon RX 6500 XT. Unmodified HDMI captures at 1920 × 1080, 75 Hz and 1×. The previous build is hidpi1 from 81129cb. The dock2 binaries are identified in the [comparison](../physical-desktops.md).

- [Earlier Notes](2027-01-01-dock/ab-hidpiready-notes.png)
- [Empty desktop](2027-01-01-dock/ab-dockready-empty.png)
- [Updated Notes and Dock](2027-01-01-dock/ab-dockready-notes.png)
- [Finder with the lab home](2027-01-01-dock/dockready-finder.png)

Application grids showing third-party marks and local software stay in the private visual archive.

### Font loading experiment · font1

Magnolia, 1 January 2027. Same HDMI setup and scenes as dock2, captured with the optional typeface selection patch. Both [empty desktop](2027-01-01-dock/ab-fontready-empty.png) and [Notes](2027-01-01-dock/ab-fontready-notes.png) match the previous build outside the clock rectangle.

## Notification Center · alerts1

Magnolia, 1 January 2027, Radeon RX 6500 XT. These original **virtual** captures at 1920 × 1080 and 1× use the same binaries as the separate physical test. The probe simulates two network outcomes. No credentials, real network names or desktop files are included.

- [Empty history and calendar](2027-01-01-center/calendar.png)
- [English notices](2027-01-01-center/center-en.png)
- [Spanish notices](2027-01-01-center/center-es.png)

The [clock extension failure](2027-01-01-center/clock-notice.png) shows a real local notice after the built-in fault test and a successful restart. This is a separate virtual capture. The [empty desktop](2027-01-01-center/ab-alertsready-empty.png), [Notes](2027-01-01-center/ab-alertsready-notes.png) and [Dock hover](2027-01-01-center/alertsready-hover.png) are physical HDMI captures on the same machine at 1920 × 1080, 75 Hz and 1×.

## Dock cadence · pace1

Magnolia, 1 January 2027, Radeon RX 6500 XT. Physical HDMI captures at 1920 × 1080, 75 Hz and 1× with the compact font experiment. Compare [empty desktop](2027-01-01-cadence/ab-paceready-empty.png), [Notes](2027-01-01-cadence/ab-paceready-notes.png) and [Terminal hover](2027-01-01-cadence/paceready-hover.png) against alerts1. See the [frame intervals](../physical-desktops.md#dock-frame-pacing) for the cost of the animation.

## 2027-01-01 · Private-bus receiver

[Original KMS captures](2027-01-01-appearance) on Magnolia HDMI at 1920 × 1080, 75 Hz, scale 1. zbase is b396189 with the desktop, Notes and Settings. zbus1 repeats the first two scenes with the optional notification service and unchanged compositor.

## 2027-01-01 · Native appearance

Magnolia HDMI, 1920 × 1080, 75 Hz at scale 1. [First pass](2027-01-01-appearance/zglass1-settings.png) used text hover marks. The second pass used inline paths. [Notes](2027-01-01-appearance/ab-zglass2-notes.png), [Dock](2027-01-01-appearance/zglass2-dock.png), [Settings](2027-01-01-appearance/zglass2-settings.png) and [Finder](2027-01-01-appearance/zglass2-finder.png) use the original sky and isolated lab profile. Full build identifiers and caveats are in the [physical report](../physical-desktops.md#native-appearance). The earlier virtual layout draft and private HEIC trial remain local.

## 2027-01-01 · Application browser

Magnolia HDMI, 1920 × 1080 at 75 Hz, scale 1, original sky. [Startup](2027-01-01-appearance/ab-appsready-empty.png), [Notes](2027-01-01-appearance/ab-appsready-notes.png) and [Applications pin](2027-01-01-appearance/appsready-dock.png) use the [appsready build](../physical-desktops.md#application-browser). Installed applications, third-party marks, the private wallpaper and the initial virtual grid and shadow comparison remain in the local archive.

## 2027-01-01 · Running applications

Magnolia HDMI, 1920 × 1080, 75 Hz at 1×. The [startup](2027-01-01-appearance/ab-running2-empty.png) and [Notes](2027-01-01-appearance/ab-running2-notes.png) scenes use the original sky. See [build identifiers](../physical-desktops.md#running-applications-and-move-requests). Screenshots with installed application marks and the user's wallpaper are retained privately.

## 2027-01-01 · Console switching

Magnolia HDMI, 1920 × 1080, 75 Hz at 1×, original sky, demo note. [Notes after 20 console round trips](2027-01-01-console/notes-after-20-switches.png), identical to the capture taken before them. See the [physical check](../development-log.md#january-1-2027--surviving-a-console-switch).

## 2027-01-01 · Recovery

Magnolia HDMI, 1920 × 1080, 75 Hz at 1×, original sky, demo note. [Notes reopened after a forced compositor failure](2027-01-01-recovery/notes-after-compositor-failure.png), with one character typed afterwards. The Firefox captures show account paths and web suggestions, so they remain private. No capture was taken of the dialog tests, which use plain test surfaces.

## 2027-01-01 · Menu bar and About

Magnolia HDMI, 1920 × 1080, 75 Hz at 1×, original sky, demo note, English. [Before, a67cbea](2027-01-01-menubar/base1-desktop.png), [after](2027-01-01-menubar/new1-desktop.png), [Luma menu](2027-01-01-menubar/new1-menu.png) and [About](2027-01-01-menubar/new1-about.png). Comparisons that use Apple wallpapers stay private. See the [log entry](../development-log.md#january-1-2027--a-menu-bar-that-follows-macos-and-about).

## 2027-01-01 · Pointers

Virtual Wayland on Magnolia at 1920 × 1080. The [shape sheet](2027-01-01-pointers/shapes.png) enlarges the theme files for 2× and 1×. The [captures](2027-01-01-pointers/virtual-1x-and-1.5x.png) alternate 1× and 1.5× and show the desktop, Notes, the Dock, a paused Notes process and its recovery. [GTK 4](2027-01-01-pointers/gtk4-virtual-1x.png) at 1280 × 800 shows the text beam, an app-drawn pointer and the window edge. [Sizes](2027-01-01-pointers/sizes-and-shake.png) alternate 1× and 1.5× at 100, 150, 200 and 400 percent, then shaken.

Physical HDMI captures at 1920 × 1080, 75 Hz, 100% scale and Spanish, from a local test merge of 31550fc and 273732c: [desktop](2027-01-01-pointers/hdmi-desktop.png), [Notes](2027-01-01-pointers/hdmi-notes.png), [shaken](2027-01-01-pointers/hdmi-shaken.png), [200%](2027-01-01-pointers/hdmi-size-200.png), [400%](2027-01-01-pointers/hdmi-size-400.png) and the [waiting ball](2027-01-01-pointers/hdmi-ball.png). The compositor was paused for the shaken capture.

## 2027-01-02 · Power commands on the live image

QEMU with llvmpipe, 1280 × 800 at 1×, package 2ffe812, English. The folder uses the guest clock, which is UTC. [Log Out](2027-01-02-power/log-out.png), [login](2027-01-02-power/login.png), [Restart](2027-01-02-power/restart.png) and [Shut Down](2027-01-02-power/shut-down.png). Incomplete tiles in the bar come from the virtual display.

## 2027-01-01 · README tour

Virtual Wayland on Magnolia, Radeon RX 6500 XT, main 6a99edd, 2880 × 1800 at 2×, English, original sky, lossless WebP. [Desktop](2027-01-01-tour/desktop.webp), [Terminal](2027-01-01-tour/terminal.webp), [Applications](2027-01-01-tour/launcher.webp), [Finder](2027-01-01-tour/finder.webp), [System Settings](2027-01-01-tour/settings.webp), [Luma menu](2027-01-01-tour/menu.webp) and [About](2027-01-01-tour/about.webp). The home folder, shell prompt and files are demo data. The application list was limited to Luma's apps and GNOME Calculator to keep other marks out. These captures make no performance claim.

Terminal shows a bare glyph in the Applications grid because its installed icon lacks the tile that the Dock draws.

## 2027-01-02 · Start screen

QEMU, 1280 × 800 at 1×, live image built from afda33e plus the start screen, English. [Loading](2027-01-02-start/loading.png), [locked drive](2027-01-02-start/locked.png), [messages after Escape](2027-01-02-start/messages.png), [boot menu](2027-01-02-start/menu.png) and [Shut Down](2027-01-02-start/shut-down.png).

## Software Update in the Luma menu · January 1, 2027

QEMU with llvmpipe, 1280 × 800 at 1×, package f436dd6 with the new menu and updater, English. [Menu](2027-01-01-software-update/menu.png). Incomplete tiles on this virtual display hide the top of the menu. Demo data only.

## 2027-01-01 · Displays

Virtual Wayland on Magnolia, a simulated 2560 × 1600 laptop at 2× and a 1920 × 1080 monitor at 1×, original sky, working tree based on ee00eec. Spanish: [page](2027-01-01-displays/panel-es.png), [refresh rates](2027-01-01-displays/refresh-rates-es.png) and [confirmation](2027-01-01-displays/confirm-es.png). English: [built-in display](2027-01-01-displays/built-in-en.png) and [arrangement](2027-01-01-displays/arrange-en.png).

Physical HDMI, 1920 × 1080, 75 Hz at 1×, English: [desktop after the monitor returned](2027-01-01-displays/hdmi-after-replug.png).

## cde42a7 · Desktop icons and Dock

Magnolia, virtual session, 1920×1080 at scale 1, demo files.

- `cde42a7/dock-before.png`: Dock before this change.
- `cde42a7/dock-after.png`: same pins with the new rim, sheen and shadow (captured before merging the login screen work).
- `cde42a7/dock-separator.png`: a running, unpinned application past the separator.
- `cde42a7/desktop-menu.png`: desktop icons and their menu.

The Applications panel is not archived because it shows third party icons.

## 074244d · Files toolbar and Quick Look

Magnolia, virtual session, 1920×1080 at scale 1, demo files.

- `074244d/icons-before.png`: toolbar and status bar before this change.
- `074244d/icons.png`: grouped toolbar buttons, status bar hidden.
- `074244d/quick-look.png`: the preview without dimming, with Close and Open.

## Updates that need Ubuntu packages · January 2, 2027

QEMU with llvmpipe, 1280 × 800 at 1×, live image f436dd6, Alpha 4 packages with the fixed shell and updater, English. [Failed download](2027-01-02-update-dependencies/download-failed.png), [Ubuntu packages](2027-01-02-update-dependencies/ubuntu-packages.png), [done](2027-01-02-update-dependencies/done.png) and [Log Out after an update](2027-01-02-update-dependencies/log-out-after-update.png). Incomplete tiles belong to this virtual display. Demo data only.

## Update progress and restart · January 2, 2027

QEMU with llvmpipe, 1280 × 800 at 1×, live image f436dd6, English, with a local stand-in called Alpha 6 that was never published. [Downloading](2027-01-02-update-progress/downloading.png), [installing](2027-01-02-update-progress/installing.png) and [Restart Luma](2027-01-02-update-progress/restart.png). Incomplete tiles belong to this virtual display. Demo data only.
