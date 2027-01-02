<p align="center"><img src="assets/brand/luma.png" width="112" alt="Luma Desktop icon"></p>

<h1 align="center">Luma Desktop</h1>

<p align="center"><strong>A Wayland desktop for Linux, built for people coming from macOS.</strong></p>

<p align="center"><a href="README.es.md">Español</a> · <a href="#try-it-and-contribute">Try Luma</a> · <a href="docs/roadmap.md">Roadmap</a> · <a href="CONTRIBUTING.md">Contribute</a></p>

Linux has sophisticated, capable desktops. Some of their workflows feel unfamiliar to those of us who spend our days on macOS. We started Luma to see how much of that everyday experience we can bring to Linux while preserving the behavior of Linux applications and UNIX tools.

Luma is also for Macs that Apple no longer supports. Many of them still work well. We want to give them a second life on Linux, with a desktop where their owners feel at home.

> **Luma is a desktop environment, not a Linux distribution.** Our Ubuntu-based image exists only so we can test comfortably and control the experience in our experiments. We do not intend to create another distribution or add to Linux fragmentation.

![Luma Desktop with Notes, Terminal, menu bar and Dock](docs/screenshots/2027-01-01-tour/desktop.webp)

*Notes, Terminal and the Dock in a virtual session on Magnolia, 2880 × 1800 at 2×, with demo files.* [Screenshot history](docs/screenshots/README.md)

## What we are building

We use [Apple’s Human Interface Guidelines for macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos/) as a reference for navigation, keyboard access and accessibility. Luma builds its own controls in Rust with luma-ui and GPUI. We use Inter and require original or compatibly licensed artwork, sounds and fonts. Closing a window should be different from quitting an app. In a terminal, Command+C should copy and Control+C should still reach the foreground program.

Our [workflow roadmap](docs/roadmap.md) covers virtual desktops, Overview and App Windows, hot corners, an application grid, keyboard search, full-screen spaces and gestures. We want to make these workflows feel familiar while keeping idle CPU and memory use low.

### A second life for older Macs

Our first real case is a 13-inch MacBook Pro from 2015 (`MacBookPro12,1`). Luma has started on it from a USB drive. The BenQ GW2780 now works over HDMI as the main display at 1920 × 1080 and 60 Hz. The built-in 2560 × 1600 panel extends the desktop to the left at 1.75×. [Hardware notes](docs/development-log.md#january-1-2027--extended-displays-and-clipboard) cover the initial detection issue and follow-up checks.

This is a goal, not a compatibility promise. We do not list any Mac as supported yet, and there is no installer for everyday use. The [roadmap](docs/roadmap.md#older-macs) lists what we need to check first.

## What works today

**Experimental prototype.** Luma has driven a physical monitor on Ubuntu LTS without GNOME Shell or Sway hosting it. The packaged session supports [manual screen locking](docs/screenshots/28bd8c2/lock.png) with Control+Command+Q and PAM authentication. Do not rely on automatic locking or full recovery after a crash. Notes is temporary in Alpha 3. Use test data only.

| Area | Demonstrated | Still needed |
|---|---|---|
| Compositor | Rust and Smithay, several displays with their own mode, scale and position, HDMI at 60 and 75 Hz, keyboard, mouse and two virtual desktops | Nested popup validation, repeated HDMI reconnects and seat recovery |
| Shell | GPUI panel with bounded restarts, animated Dock, on-demand Notes, System Settings and English/Spanish catalogs | Third-party menus and notification actions, global search and document recovery |
| Applications | Files with file management, four views, search and Trash ([parity list](docs/finder-parity.md)), Notes, Luma Terminal, Trazo, Luma Calculator and System Settings | Real workflows in editors, browsers and terminals, plus XWayland |
| Extensions | Rust/WebAssembly reading time example | Broader extension points, stronger isolation and resource limits |

Ubuntu LTS is the first platform. We aim to remain independent of any specific init system. [Architecture and compatibility](docs/architecture.md) explains the tradeoffs. Our [measurements](docs/development-log.md) distinguish physical sessions from virtual tests and report graphics memory alongside CPU and PSS.

See the [freedesktop.org compatibility audit](docs/freedesktop-audit.md) and [menu protocol review](docs/gtk-bridge.md) for the next integration tests.

## Recent changes

[Changelog](CHANGELOG.md) · [Stable](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-stable) · [Development](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-testing)

| Channel | Version | Highlights |
| --- | --- | --- |
| Stable · default | 0.1 Alpha 3 | Updates and rollback in Settings, four Files views and recovery from Trash. Notes is temporary. |
| Development · early access | 0.1 Alpha 4 | Notes saves locally. Trazo supports whole-word and case-insensitive search. Software Update displays Alpha numbers. |

The project owner approves each specific promotion to Stable. Both packages stay unchanged. Users & Groups is on `main` and is outside Alpha 4.

### Earlier screenshots

These captures show builds `5ca361f` and `921e766`. The [new Luma icons](assets/brand/README.md#application-icons) landed afterwards.

| Paste into Brave with ⌘V | Edit the recovered text in Notes |
| --- | --- |
| ![Brave field after paste](docs/screenshots/5ca361f/web-paste.png) | ![Luma Notes with recovered text](docs/screenshots/5ca361f/notes.png) |

Luma handles copy, cut and paste by application role. The [clipboard checks](docs/external-windows.md#clipboard) cover GTK and Brave on native Wayland, a Latin American layout and physical Control shortcuts. The screenshots show Notes, the test page and a small GTK fixture running in a private virtual session on Magnolia.

| Trackpad settings | Resize from corners |
| --- | --- |
| ![Desktop swipe preferences](docs/screenshots/921e766/gestures.png) | ![Notes after resizing](docs/screenshots/921e766/anchored-1.5.png) |

Use two fingers to scroll and three to change desktops. Choose four fingers in **System Settings → Trackpad → More Gestures**. Drag a window edge or corner to resize and press Escape to cancel. [Original captures by build](docs/screenshots/README.md) · [Open issues](docs/checklist.md)

## Explore the desktop

| Terminal | Applications |
|---|---|
| ![Luma Terminal with demo files](docs/screenshots/2027-01-01-tour/terminal.webp) | ![Application grid with search and categories](docs/screenshots/2027-01-01-tour/launcher.webp) |
| **Files** | **System Settings** |
| ![Files showing a demo home folder](docs/screenshots/2027-01-01-tour/finder.webp) | ![Appearance page in System Settings](docs/screenshots/2027-01-01-tour/settings.webp) |
| **Luma menu** | **About This Computer** |
| ![Open Luma menu with Restart, Shut Down and Log Out](docs/screenshots/2027-01-01-tour/menu.webp) | ![About window on the Magnolia test computer](docs/screenshots/2027-01-01-tour/about.webp) |

Luma draws its own pointers, including a waiting ball for apps that stop responding.

<img src="docs/screenshots/2027-01-01-pointers/shapes.png" width="544" alt="Luma pointer shapes, enlarged">

- [External windows](docs/external-windows.md) appear in the Dock. Right-click a matched app to **Keep in Dock**. Click to focus or restore. Hold **Control + Command** and drag inside a window to move it without a title bar.
- Click **Applications** next to Files in the Dock, or press **⌘Space** and type part of an app name. **⌘1** opens the grid. Tab and Shift+Tab cycle categories. Use the arrows and Return to launch, or Escape to dismiss. This first search covers applications only.
- Open **Files → Applications** or press **⌘⇧A** in Files. Browse installed launchers, move with the arrow keys and press Return to open one. Files reads desktop entries on demand and uses local icons when available.
- [Build and test the Stable Live image](packaging/README.md) locally for amd64 UEFI. The default live session runs without persistence. Installation is experimental.
- Open **System Settings → [Software Update](docs/screenshots/alpha4/en.png)** to read release notes, switch between Stable and Development, update or restore the previous version.
- Open **[System Settings → Appearance](docs/screenshots/2027-01-01-tour/settings.webp)** to change the native theme, adjust glass tint and choose an accent color. Back and forward arrows revisit previous pages. [Design notes](docs/native-appearance.md) describe which applications follow these choices.
- In **System Settings → Desktop & Dock**, choose the left, bottom or right edge. Adjust the icon size and magnification, or have the Dock hide until the pointer reaches its edge.
- Open **Notes** to try the revised Inter typography. The editor uses 17 px text with 25 px line spacing at 1×. The Dock uses a translucent material with highlights along the edges.
- Press the **Luma mark** for About, System Settings, Restart, Shut Down and Log Out. [About](experiments/compositor/README.md#interaction-and-settings) names the Mac model.
- Click the **date and time** for [Notification Center](docs/screenshots/2027-01-01-center/center-en.png). It shows the current month and local Luma alerts. The example uses simulated network results. The [optional D-Bus receiver](experiments/compositor/README.md#external-notifications) accepts plain text from Linux apps in the private Luma session. [Physical measurements](docs/physical-desktops.md#external-notifications) include both builds.

The physical session opens on an empty desktop. Click Notes to start its independent document process. Hover over a Dock icon to magnify it and its neighbors. Running applications have indicators. **System Settings → Desktop & Dock → Reduce motion** disables the animation. The Dock, launcher and app switcher share Luma’s full-color application icons. External applications keep their installed artwork. The Wi-Fi menu lists networks and joins them. Changing networks on hardware still needs validation.

Open **System Settings → Wallpaper** to change the background across desktops. Choose Luma, Magnolia at Dusk, Pastel Eclipse or Indigo Glass. The physical session remembers the selection. **System Settings → Screen Saver** lets you preview Fluir with that wallpaper in Gentle or Abstract mode. [Local image setup](experiments/compositor/README.md) explains how to add optional local images.

Native windows share shaded controls. The Dock and sidebars sample the content behind them. The compositor caches these regions and keeps the editor text at output resolution. Enlarged Dock icons remain clickable above the shelf. [See the physical results](docs/physical-desktops.md#native-appearance).

On the same HDMI display, the compositor and panel in the earlier frame pacing trial used **77.89 MiB** of proportional memory at startup. GNOME Shell used **158.76 MiB**. While toggling the Notes sidebar, the Luma core used 0.200% of one CPU core versus 0.595% for GNOME, but spent more time on the graphics engine (12.88 vs 8.76 ms per ten seconds).

In the [Dock test](docs/physical-desktops.md#dock-frame-pacing), letting the display pace the animation brought the median presentation interval down from 40.02 to 13.34 ms. CPU use during the sweep rose from 2.10% to 4.40% of one core.

That Luma test session used 98.75 MiB at startup and 119.33 MiB with Notes. The desktops offer different services, and the GNOME run used an earlier Notes build. The optional font experiment is separate from the default Cargo build. See the [physical comparison, raw samples and limitations](docs/physical-desktops.md), [renderer trials](docs/renderer-lab.md) and [build inventory](tools/measure_build.py).

## Try it and contribute

**Ubuntu 26.04 LTS · amd64 (64-bit Intel or AMD).** Use a test machine. Luma is experimental even on Stable.

1. **Already running Ubuntu?** From [Stable → Assets](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-stable), save only the newest `luma-desktop_…_amd64.deb` in an empty folder. Open a terminal there and run `sudo apt install ./luma-desktop_*_amd64.deb`. Sign out and choose **Luma** in the session menu. Choose **GNOME** to return. Skip `luma-os` to keep your login manager.
2. **Want to try it without installing?** [Build the ISO locally](packaging/README.md) and [boot it in a VM](packaging/README.md#testing). Choose **Try Luma** for a temporary session. There is no public ISO download.
3. **Testing the installer?** Choose **Install Luma** in a VM with a blank virtual disk. [We tested Calamares through user setup](docs/screenshots/live-0b798ed/verification.md). Full installation and booting from the installed disk still need verification.
4. **Already using Luma?** Open **System Settings → Software Update** for release notes, updates, rollback when available and switching between Stable and Development. Returning to Stable does not downgrade your installation.

[How updates reach your computer](packaging/deb/updates.md#release-procedure) · Stable and Development are update channels. Merging code into `main` publishes neither.

For development, use the [virtual lab](experiments/compositor/README.md#virtual-output). Set `LUMA_LANGUAGE=en` or `LUMA_LANGUAGE=es` to override the session language.

**We need contributors to write code, design features and test Luma on more hardware.** Bring a specific workflow, a small patch or a reproducible result.

- Help with Rust, Wayland focus handling, session recovery and graphics performance.
- Describe the keyboard, pointer and accessibility behavior of a workflow you rely on.
- Test a Linux app you use every day. Report how menus, dialogs, clipboard operations and shortcuts behave.
- Share repeatable measurements, translation fixes or screenshots of scaling and contrast issues.

[Open an issue](https://github.com/gitlares/Luma-Desktop/issues/new) or read the [contribution guide](CONTRIBUTING.md).

## License

Original software and documentation are licensed under [MIT](LICENSE). See [third-party notices and asset scope](THIRD_PARTY.md).

Luma Desktop is an independent project unaffiliated with Apple. macOS is a trademark of Apple Inc.
