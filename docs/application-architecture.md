# Native application ownership

Decision, 2027-01-02. Keep the Rust monorepo, GPUI, luma-ui, Smithay, accelerated native Wayland and on-demand launch. Section boundaries follow product responsibilities. A crate is a compilation unit and a module organizes source. An executable is a launchable artifact. A process owns an address space and failure domain. One application is a user-facing identity that may use the same executable as another role.

## Shared capabilities

Implement each cross-cutting capability once behind a reusable API. Any application that needs the capability can use that API independently. Keep shared visual controls and theme primitives in `luma-ui` and shared application lifecycle behavior in `luma-app`. Use the smallest suitable existing module for other capabilities. Applications keep their own state and process boundaries. A shared library does not require a shared process.

Keep optional desktop integration behind an adapter. An application must be able to start outside Luma and tolerate the integration being unavailable. Test the shared behavior at its source and verify that restarting one consumer preserves the other consumers' work.

## Process ownership

A GPUI instance owns event dispatch and platform state. A graphics device submits work to a driver. A window owns presentation state and may involve several Wayland surfaces. A document owns editable data and history. A tab selects an in-window view or terminal session. A section selects part of an application. A dialog mediates a decision. A worker runs bounded work off the event loop. A helper service has a separate privilege or lifetime requirement.

## Process audit

Counts describe source paths on main, including direct starts bypassing the Dock. N is the number of launches within a display session. One GPUI initialization per graphical owner follows from the entry points. Driver device and thread counts outside measured rows remain unverified. The [measurements](../benchmarks/application-lifecycle/README.md) distinguish client and compositor costs.

| Identity and executable | Before → implemented | Windows and lifetime | Assessment and remaining verification |
|---|---|---|---|
| Trazo, luma-trazo | N → 1 | One editor per file or untitled window. Last close quits | Removed self-spawn, child wait threads and graphics duplication. Documents share crash risk. Verify physical focus and disk failure |
| Calculator, luma-calculator | N → 1 | Reactivate the single calculation. Last close quits | Duplicate direct starts corrected. No additional window action |
| Terminal, luma-terminal | N → 1 | Independent windows and tabs. End of last tab closes that window | Legitimate shell and PTY per tab, separate reader and bounded output path. Check concurrent foreground jobs, shell exit and inactive output |
| Files (org.luma.Finder), luma-gpui --finder | N → 1 | One window per requested folder, independent tabs and selection, background folder loads | External activation now shares the existing multi-window owner. Tab, window and last-close checks passed. Review synchronous preference and volume discovery |
| Settings, luma-gpui --settings | N → 1 | One org.luma.Settings window, sidebar and history. --settings-network routes to the same view | Concurrent CLI starts previously bypassed compositor deduplication. Only the elected owner replaces its legacy section socket. Keep privileged helpers separate |
| Notes, luma-gpui --notes | Supervised owner → 1 guarded owner | One private notebook per user, one writer across sessions. Closing the window keeps the supervised owner available for Show | [Local autosave and recovery](../experiments/gpui/notes.md). Validate physical logout and power loss under L61 |
| Panel, Dock, wallpaper, menus, calendar, control and notification surfaces, luma-gpui --panel | 1 → 1 | Layer surfaces and internal views, compositor session supervision | Appropriate reuse. Optional notification bus, status queries and plugin workers are separate tasks. Avoid blocking waits in the panel pool |
| Search and grid, luma-gpui --search or --applications | N direct launches → 1 while open | Two modes, transient catalog, quits on blur | Deduplicated. Measure retained caches and rapid reopen under L27 before joining the panel |
| About, confirmation and lock | On demand → unchanged | Temporary process or compositor-controlled privileged boundary | Preserve explicit confirmation and lock isolation. Review repeated About launches |
| Application switcher, desktop navigation and HUD | Existing shell and compositor → unchanged | Overlay state, no separate editor or toolkit | Keep input ownership and compositor recovery |
| Updates, network actions, XDG applications and plugins | Separate external programs or workers → unchanged | GIO launch, system commands, bounded plugin execution, privileged helpers | Isolation justified. External application lifetimes belong to their owners |

Settings appearance, wallpaper, desktop and Dock, displays, network, Wi-Fi, Bluetooth, audio, keyboard, mouse, trackpad, battery, users, security, updates, privacy, storage, lock screen and sharing remain internal sections as implemented. Menu and Dock requests use existing session control. Search and the grid use the native Settings entry. Section coverage remains incomplete. Add generic section routing in the owner as needed.

## Activation and safety

[The common adapter](../crates/luma-app/src/lib.rs) runs before GPUI, including before PTY construction. XDG entries and GIO identify the binary and supply paths. They do not serialize simultaneous launches. D-Bus is optional in the desktop, and compositor-specific datagrams require a Luma session. A per-application Unix listener works on other Wayland desktops without a central server or init dependency.

The private runtime directory and display socket device/inode scope ownership. The first process locks a file and replaces the stale endpoint. Subsequent clients send absolute native path bytes or app actions. A bounded queue wakes the event loop. An acknowledgement means dispatch, with errors reported separately during opening. A timeout or lost acknowledgement fails the request without starting a competing owner. The user can retry. The listener thread exits with the application. Stale lock files hold no ownership after process exit. No untrusted shell evaluation. The boundary assumes a trusted private XDG runtime and same-user peers. Limit requests to 64 KiB. Inherited WAYLAND_SOCKET-only sessions and unusually long socket paths require additional work.

The secondary client does not initialize GPUI. GPUI handles startup tokens and requests focus via activate_window. The compositor decides focus. Forwarding secondary XDG activation tokens and focus across Spaces need further work. The compositor routes Trazo Quit to the application for a single review. Other clients retain their existing close protocol. Only canonical paths are deduplicated. Hard-linked destinations fail the safe replacement check.

## Failure and resource ownership

The application uses the GPUI window list as a weak registry. A document owns GPDoc state, format, source bytes, selection, history, a snapshot lock and errors. Window-local subscriptions and keyboard interception follow its lifetime. Ordinary file work runs on the background executor after startup. Editor parsing, JSON generation and layout still have UI cost. A fault can affect every document in one application. Checkpoints limit loss to changes since the last successful write. Recovery requires confirmation and opens a detached copy. Reopening an app after a compositor failure cannot by itself recover edits.

GPUI 0.3.0 Wayland clones the shared graphics context into each renderer. WgpuRenderer checks surface compatibility, creating the context once on this device. It constructs a separate atlas and surface per window. No claim of cross-process GPU sharing. Retained allocator pages, anonymous state, mapped code, shared mappings, GPU memory and compositor buffers have distinct lifetimes. Validate marginal cost and repeated closes before changing defaults.
