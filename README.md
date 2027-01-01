<p align="center"><img src="assets/brand/luma.png" width="112" alt="Luma Desktop icon"></p>

<h1 align="center">Luma Desktop</h1>

<p align="center"><strong>A Wayland desktop for Linux, built for people coming from macOS.</strong></p>

<p align="center"><a href="README.es.md">Español</a> · <a href="experiments/compositor/README.md">Try Luma</a> · <a href="docs/roadmap.md">Roadmap</a> · <a href="CONTRIBUTING.md">Contribute</a></p>

Linux has sophisticated, capable desktops. Some of their workflows feel unfamiliar to those of us who spend our days on macOS. We started Luma to see how much of that everyday experience we can bring to Linux while preserving the behavior of Linux applications and UNIX tools.

![Luma Desktop with Notes, menu bar and Dock](docs/screenshots/0.1.0/desktop-en-1920x1080-150.png)

*The actual prototype on a virtual Wayland output at 1920 × 1080 and 150% scale.* [Screenshot history](docs/screenshots/README.md)

## What we are building

We use [Apple’s Human Interface Guidelines for macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos/) to guide the implementation of menus, typography, window controls, shortcuts and accessible interaction. The details matter. Closing a window should be different from quitting an app. In a terminal, Command+C should copy and Control+C should still reach the foreground program.

Our [workflow roadmap](docs/roadmap.md) covers virtual desktops, Mission Control and App Exposé interactions, hot corners, an application grid, keyboard search, full-screen spaces and gestures. We want to make these workflows feel familiar while keeping idle CPU and memory use low.

## What works today

**Experimental prototype.** Luma has driven a physical monitor on Ubuntu LTS without GNOME Shell or Sway hosting it. The lab has no secure lock or session recovery. Notes are temporary. Use test data only.

| Area | Demonstrated | Still needed |
|---|---|---|
| Compositor | Rust and Smithay, HDMI at 1080p and 75 Hz, keyboard, mouse and two virtual desktops | Nested popup validation, multiple displays and seat recovery |
| Shell | GPUI panel, Dock, separate Notes process, initial System Settings and English/Spanish catalogs | Third-party menus, application discovery and document recovery |
| Applications | GNOME Calculator opens from the Dock | Real workflows in editors, browsers and terminals, plus XWayland |
| Extensions | Rust/WebAssembly clock and reading time examples | Broader extension points, stronger isolation and resource limits |

Ubuntu LTS is the first platform. We aim to remain independent of any specific init system. [Architecture and compatibility](docs/architecture.md) explains the tradeoffs. Our [measurements](docs/development-log.md) distinguish physical sessions from virtual tests and report graphics memory alongside CPU and PSS.

See the [freedesktop.org compatibility audit](docs/freedesktop-audit.md) and [menu protocol review](docs/gtk-bridge.md) for the next integration tests.

## Try it and contribute

Start with the [virtual lab](experiments/compositor/README.md). It leaves the default desktop in place. Use `LUMA_LANGUAGE=en` or `LUMA_LANGUAGE=es` to override the session language.

**We need contributors to write code, design features and test Luma on more hardware.** Bring a specific workflow, a small patch or a reproducible result.

- Help with Rust, Wayland focus handling, session recovery and graphics performance.
- Describe the keyboard, pointer and accessibility behavior of a workflow you rely on.
- Test a Linux app you use every day. Report how menus, dialogs, clipboard operations and shortcuts behave.
- Share repeatable measurements, translation fixes or screenshots of scaling and contrast issues.

[Open an issue](https://github.com/gitlares/Luma-Desktop/issues/new) or read the [contribution guide](CONTRIBUTING.md).

## License

Original software and documentation are licensed under [MIT](LICENSE). See [third-party notices and asset scope](THIRD_PARTY.md).

Luma Desktop is an independent project unaffiliated with Apple. macOS is a trademark of Apple Inc.
