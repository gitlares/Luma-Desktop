# External application checks

January 1, 2027. Luma on Magnolia, native Wayland. These are narrow smoke tests. A mapped window does not establish daily usability, sandbox integration, clipboard support or working web acceleration.

| Client | Observation | Next test |
| --- | --- | --- |
| Blender 5.3.1 | The factory window presented tools at the upper edge with no draggable title bar. Control + Command + primary drag moved the window 295 × 113 logical pixels in the isolated 1× preview. The Wayland trace contained no pointer button events for that drag. Its blender ID resolved the installed Snap artwork. | Render a scene and test pointer capture, dialogs and viewport navigation. |
| Brave 1.101.68 | A disposable profile opened a blank Wayland window. The client reported geometry (16, 10, 918, 602). Its frame is client-side. Dragging tab-strip space requested a move after the first motion. The compositor now measures from the press. The running pin used Brave artwork. | Inspect native frame options, scaling, video, popups and the secret portal separately. No credentials were entered. |
| GTK 4 | GNOME Text Editor 50.1 opened, minimized from the panel menu and restored from its Dock pin. The pin survived closing the application and replacing the panel. | Clipboard, save dialogs, focus across nested popovers, IME and accessibility. |
| Qt 6 | QDBusViewer with Qt 6.10.2 sent an app ID and window geometry using the Wayland plugin. | Verify real document workflows, dialogs, scaling and an exporter. |
| Firefox | The installed Snap could not track its process on the private bus. With a disposable profile on the host user bus the Wayland proxy first failed to find the display and then reported permission denied on a runtime-directory test. No Firefox window was mapped. The cause was the [display name](../experiments/compositor/README.md#display-name). Snap 162.0.2 now opens on HDMI with confinement enabled, a disposable profile and the user bus. Typing in the address bar, its suggestion list and Command + Q worked. | File dialogs, downloads, video, drag and drop, and frame timing. Control + O showed no dialog in this run, without a portal for the session. |
| Google Chrome, VS Code, Zed, Electron | No verified run. Brave results cannot certify these clients. | Test individually using a disposable profile for each, including GPU and popup behavior. |

## Window ownership

A legitimate [xdg_toplevel move](https://wayland.app/protocols/xdg-shell#xdg_toplevel:request:move) needs a live grab, the correct seat and a press originating on the toplevel or one of its subsurfaces. The compositor also reserves Control + Command + primary drag for windows without a usable title bar. This is a Luma fallback. Fullscreen content and active popup grabs are excluded. Test modifier conflicts with creative tools and remote clients.

Decorations drawn inside a client's surface belong to that application. Avoid clipping arbitrary clients, double shadows and overlays that consume title bar input. Review native shadow falloff on light and dark backgrounds separately. The existing style still needs more depth.

## Dock and panel

The first six shortcuts remain fixed. The panel adds pinned and running external IDs across spaces, including minimized windows. A primary click focuses an existing window or restores it. Secondary click offers Keep in Dock or Remove from Dock when the catalog has a matching launcher. Pins persist as identifiers in the lab profile at `$XDG_CONFIG_HOME/luma/dock-pins`. Closing an unpinned application's last window removes its tile. This tracks windows, not background processes.

The catalog lookup runs outside the UI thread. Exact desktop IDs take priority. The fallback accepts an unambiguous case-insensitive ID, StartupWMClass or duplicated Snap name. A missing match gets a generic tile and can only be focused. App IDs are client-provided labels, never authorization. There are at most 32 visible tiles, fewer on a short edge. Overflow, drag reordering and full customization of the six original shortcuts remain open.

The external application name opens a fallback menu for Minimize, Full Screen and Close Window. Commands are checked against the focused ID. The [optional protocol experiment](gtk-bridge.md) is independent of this menu.

## Session stability

The existing panel supervisor can restart the panel without replacing Notes, the compositor or independent clients. Losing the seat still ends the session. Keep secure lock, output hotplug, input removal, suspend/resume, mixed-display recovery after sleep and crash recovery as release blockers. Test a trustworthy lock before any real suspend experiment. Do not treat an overlay, screen blanking or an unlocked automatic restart as authentication.

## Clipboard

Build 5ca361f, January 1, 2027. [Reproduce the test](../experiments/compositor/probe-clipboard.py) with a release compositor, GTK 4, Python GI and Brave installed. Run `python3 -B probe-clipboard.py` in `experiments/compositor`. It opens a private Wayland display and a temporary browser profile. The demo includes ñ and uses the Latin American layout. Never point this test at a personal profile.

| Focus | Command+C / X / V | Evidence |
| --- | --- | --- |
| Luma | Original events | Native identity fixture |
| Desktop entry with ordinary editing conventions | Control+C / X / V | GTK 4 and Brave 1.101.68 on Wayland |
| TerminalEmulator category | Control+Shift+C / original X / Control+Shift+V | Protocol fixture, including unmodified physical Control+C |
| Game, RemoteAccess, Virtualization, Emulator, conflicting entries, absent metadata or keyboard grab | Original events | Role tests and protocol fixtures for game, remote and unknown IDs |

The panel and compositor share XDG entry discovery. The compositor indexes role metadata once outside the input loop. The role comes from the desktop ID or StartupWMClass. New installations may need a session restart. Set `X-Luma-Clipboard=native` in the main Desktop Entry section for clients with their own bindings. A desktop category cannot identify every context inside an application, such as a remote session in a browser tab.

Wayland transfers live content directly between clients. On explicit Command+C or Command+X, Luma can keep one format up to 1 MiB in session memory for use after the source disconnects. PNG, URI lists and plain text are eligible, in that order. Unknown or sensitive format hints suppress retention. Unmarked sensitive text is indistinguishable from ordinary text. The copy is discarded on replacement, explicit clearing or session exit. There is no disk history. Transfers have a three-second time limit for this fallback. The [format probe](../experiments/compositor/probe-formats.py) checks PNG and URI list bytes after exit, a live 1,200,000-byte text transfer and exclusion of an offer with a password manager hint. It checks URI transfer, not a file operation in Finder. Both the large text and the marked offer were available live and absent after exit.

With `LUMA_TEST_PANEL` set to the absolute path of the panel binary, the integration test also opens Notes. Notes pastes the recovered sample, appends a character and copies the modified text back to GTK. The editor verifies the complete result.
