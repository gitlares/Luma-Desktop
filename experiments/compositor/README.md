# Luma compositor lab

Luma owns the Wayland server. Smithay handles protocol infrastructure and Luma implements window placement, focus, stacking, movement and desktop shortcuts. The compositor uses EGL/GLES and the GPUI client uses Vulkan on Magnolia. Neither Sway nor a host GNOME compositor is needed here.

**Use a trusted test environment and demo data.** There is no secure lock, complete popup handling or isolation from hostile clients. Notes disappear on exit. See [known limitations](../../docs/architecture.md) and [measurements](../../docs/development-log.md).

The [renderer comparison](../../docs/renderer-lab.md) requires a disposable physical lab. The experimental feature flags replace the ordinary renderer for that build and support only two benchmark scenes. Keep the normal monitor build available separately.

## Virtual output

Use recent stable Rust, the [GPUI Linux build prerequisites](https://gpui.rs/docs/platforms/linux/), Inter, rsvg-convert, dbus-run-session, GNOME Calculator and an accessible Mesa render node. Magnolia uses /dev/dri/renderD128. Start at the repository root.

```sh
rustup target add wasm32-unknown-unknown
./experiments/extensions/build.sh
cargo build --release --locked --manifest-path experiments/gpui/Cargo.toml -j 3
cd experiments/compositor
cargo test --release --locked
cargo build --release --locked
LUMA_LANGUAGE=en LUMA_MODE=1920x1080 LUMA_SCALE=1.5 LUMA_KEYBOARD=mac ./lab.sh
```

This creates a private virtual output. Use the printed runtime directory and WAYLAND_DISPLAY=wayland-luma only in a separate test terminal to launch clients. Keep the host session environment unchanged. Pass `--shell-only` to omit Notes. Set LUMA_FONT_DIR to an absolute path for private fonts.

For an input test, start a fresh lab with `LUMA_PREVIEW=1 LUMA_SCALE=1.5 LUMA_MODE=1920x1080 LUMA_KEYBOARD=mac ./lab.sh`. With Notes in its initial state and no viewer connected, run `XDG_RUNTIME_DIR=/path/from/launcher python3 probe.py mac` in this directory. Use the same keyboard profile in both commands. The probe edits a temporary note, restores it and compares image samples.

The optional RFB preview uses a private Unix socket for noVNC. Keep it behind a trusted tunnel. It has no host clipboard integration. Its virtual keyboard has partial US layout support. Browsers may intercept shortcuts. Disable preview when measuring performance because it reads pixels back from the GPU.

## Pointers and the waiting ball

Run `python3 tools/build_cursors.py` from the repository root once. It needs rsvg-convert and ImageMagick, takes about two seconds and writes an Xcursor theme under `target/cursors`. The artwork is [one original SVG](../../assets/cursors/shapes.svg). Without the theme the session starts with a plain arrow.

Apps name a shape through cursor-shape-v1 and the compositor draws it at the exact output scale. GTK 3.24.52, GTK 4.22.4, Qt 6.10.2 and GPUI 0.3.0 on Magnolia contain client support. Apps that draw their own pointer keep it, and the session points older toolkits at the same theme with XCURSOR_THEME.

The ball replaces the pointer over an app that leaves an xdg-shell ping unanswered for two seconds. Apps are only asked after input reaches them, at most once per second, so an idle session has no timer. Each app receives at most one outstanding ping. The panel and the Dock are layer surfaces without a ping, so they never show the ball. An app can still request the `wait` or `progress` shape itself.

The pointer size ranges from 1× to 4×. Send `cursor 150 1` to the private control socket for 150% with shake to enlarge, or `cursor 100 0` for the normal size without it. The setting covers pointers that apps draw themselves, which are magnified and lose sharpness. Shaking is four changes of direction of at least 60 logical pixels within 600 ms and no button held. The pointer grows to 4×, then returns 400 ms after the last stroke. Still shapes stay sharp up to 8× output pixels. The ball is rendered up to 4×. The preferences that own these values are pending in the shell.

A virtual output leaves the pointer to the viewer. Set LUMA_CURSOR=1 to draw it. To repeat the check, start a lab with `LUMA_PREVIEW=1 LUMA_CURSOR=1`, then run `XDG_RUNTIME_DIR=/path/from/launcher python3 probe-cursor.py COMPOSITOR_PID NOTES_PID OUTPUT_DIR`. It pauses and resumes that Notes process.

## Physical experiment

After building the shell, use the development packages for GBM, DRM, libinput, udev and libseat, plus a working seat provider. Use a local unprivileged console with seat access, no DISPLAY or WAYLAND_DISPLAY and a connected display. From this directory run

```sh
cargo build --release --locked --features monitor
./standalone.sh
```

The launcher probes KMS through libseat, chooses a connected GPU and prefers an external monitor over the built-in display, then the preferred mode. Every connected display is used, see [Displays](#displays). If a display reports physical dimensions, the lab estimates a scale from pixel density and available logical area. Without usable dimensions it falls back to 1×. For reproducible tests use `LUMA_RENDER_NODE=/dev/dri/renderD128 LUMA_MODE=1920x1080 LUMA_REFRESH=75 LUMA_SCALE=1 ./standalone.sh` with values supported by the machine. The requested integer frequency matches rounded Hz. Wayland and the frame timer use the actual millihertz. Virtual previews retain a fixed 75 Hz clock. The Vulkan compositor experiments still require their original test configuration.

F12 ends the experiment. The temporary Magnolia setup separately handled returning to the previous console. The script does not install a GDM entry or change the default desktop. Losing the seat pauses output and input, and the clients keep running until it returns. Control + Option + F1 to F12 switches consoles. The physical default is the PC profile. The [physical report in Spanish](../../docs/es/investigacion/06-magnolia-hdmi.md) records the specific lab setup.

### Keyboard focus

## Displays

One display is the main one, with the menu bar and the Dock. The others extend the desktop or mirror the main one, each at its own size, refresh rate and scale. A monitor becomes the main display when it is plugged in, also during a session, and the built-in display extends it on the left. Unplugging it returns the desktop to the built-in display. Each combination of displays keeps its own layout in `luma/displays` in the configuration folder.

System Settings lists the sizes and refresh rates that each monitor reports. A change of mode returns after 15 seconds unless someone keeps it, and the compositor does the counting, so it works without a picture. Mirrors keep the shape of the main display and add black bars. Interlaced modes, rotation, brightness, colour profiles and independent desktops per display are not available.

`LUMA_MODE`, `LUMA_REFRESH` or a numeric `LUMA_SCALE` limit the session to one display and ignore the saved layout, which keeps measurements repeatable. `LUMA_VIRTUAL_DISPLAYS=2` simulates a laptop with a monitor in a virtual session. `python3 probe-displays.py` uses it to check plugging, arranging, mirroring, confirming and reverting. It needs only the release binary.

`python3 probe-focus.py` checks that typing always reaches the window in front while windows start, withdraw, minimize, enter full screen, change desktops and crash. It needs only the release binary and uses a private virtual session.

`python3 probe-dialogs.py` checks that dialogs stay above their parent, and that the group minimizes, changes desktop and enters full screen as one. A modal dialog keeps the keyboard when its parent is clicked. `python3 probe-autohide.py` compares how far the pointer can climb a raised Dock icon with and without automatic hiding. The second one also needs the GPUI binary from the same tree. `python3 probe-terminal.py` checks that `org.luma.Terminal` uses the Terminal icon like Ptyxis, and that the icon activates an open terminal instead of starting another.

The physical session reads the keyboard layout from `/etc/default/keyboard` or `/etc/vconsole.conf`. `XKB_DEFAULT_LAYOUT` and its companions override it, and an unavailable layout falls back to US. `python3 probe-keyboard.py` checks this. Changing the layout during a session is not supported yet.

### Recovery after a compositor failure

If the compositor stops with an error, `session.sh` starts it again with the panel, then reopens Notes, Finder and Settings if they were open. Other applications lose their display connection and close with any unsaved work. A clean exit or a termination signal ends the session as before. Four failures in a row also end it. Sixty seconds without one reset the count. A failure within ten seconds of starting does not reopen the apps, in case one of them is the cause. If another console is active, the new compositor waits for the return.

The compositor writes the codes of the open pinned apps to `open-apps` in the private runtime directory when that set changes. Window positions, desktops and Finder's location are not restored. Notes may keep its text in `notes-text`, mode 0600, in the same directory. The launcher leaves that file alone during a restart and deletes it at the end. The Notes side is pending, so its text is still lost.

`python3 probe-recovery.py` kills the compositor in private virtual sessions and checks the restart, the reopened apps, the limit and the cleanup. It needs both release binaries and says when the Notes build does not keep its text. A hung compositor that never exits is not detected.

### Display name

A physical session listens on the first free `wayland-N` in the user's runtime directory, with a link inside the private one. The AppArmor profile of Snap applications allows only that location. Virtual labs keep `wayland-luma` in their own directory, so confined applications cannot open there.

### Console switching

On loss the lab closes its input devices, clears keyboard and pointer focus, forgets every held key and button, then acknowledges the provider. It polls only the seat, Wayland and control descriptors while away and draws nothing. On return it reopens input, sets the mode again, redraws the whole output and gives focus back to the front window.

`python3 probe-seat.py` checks the input half with `weston-eventdemo` in a private virtual session. It holds keys and a button, loses the seat and verifies the events a real client receives, including 100 consecutive cycles. It does not exercise DRM, libinput or the seat provider. Repeat the [physical check](../../docs/development-log.md#january-1-2027--surviving-a-console-switch) after changing this path. Type in Notes, hold Control + Option and switch to another console and back at least 20 times. Check that the text survives, that no modifier sticks, that no foreign cursor or colors remain, and that the log pairs every `Seat paused` with `Seat resumed`, `KMS active` and `KMS flip confirmed`. Sample CPU while away.

## Interaction and settings

- Click the date or time to open Notification Center. A dot marks unseen events. Dismiss one with ×, choose Clear All, or close the center with Escape or a click outside. The current panel keeps up to 24 local notices in memory and shows a calendar. Restarting it clears history.
- Test with `python3 probe.py --notifications` on a fresh 1920 × 1080 preview at 1×. The probe sends two synthetic connection outcomes to the lab. It never requests a real connection.

- The menu bar follows the macOS one: 32 px high, transparent, with text that turns dark over a light wallpaper. Press a title and slide to another to switch menus. Release over a command to choose it, or click once to keep the menu open. Escape, a second press or a click outside closes it. Commands act on the app in front. **Edit** types the real shortcut into Notes, so the clipboard works the same as from the keyboard. Apps from other toolkits show only the commands the compositor can perform. Arrow keys inside menus are not supported yet.
- The first menu offers **About This Mac** (or **This Computer**), Software Update when `luma-os` is installed, System Settings, Restart, Shut Down and Log Out. The last three ask first. In a nested lab Restart and Shut Down do not act. Both use logind through the system bus. They work in an emulated machine but have not been exercised on hardware. Sleep stays out of the menu until suspend and resume pass on real hardware.
- **About** reads the model, processor, memory, graphics, system and kernel from world-readable files when it opens. Intel Macs are named from [macs.tsv](../gpui/src/macs.tsv), compiled from Apple's identification pages for [MacBook Pro](https://support.apple.com/en-us/108052), [MacBook Air](https://support.apple.com/en-us/102869), [MacBook](https://support.apple.com/en-us/103257), [iMac](https://support.apple.com/en-us/108054), [Mac mini](https://support.apple.com/en-us/102852) and [Mac Pro](https://support.apple.com/en-us/102887). An unlisted Mac shows its family and identifier. Apple silicon uses the name in the device tree. Serial numbers are never read.
- The Wi-Fi menu lists networks through [nmcli](https://networkmanager.dev/docs/api/latest/nmcli.html), shows the last results first and scans while it stays open. Known and open networks join directly. A new secured network opens System Settings for its password, because the panel never takes the keyboard. The adapter uses the system's profile and permission policies, and a passphrase goes to the interactive agent through a pipe. Enterprise configuration, hidden SSIDs and a full secret agent remain open. The virtual lab cannot join networks or turn Wi-Fi off. Sound uses `wpctl`. The battery appears only on machines that have one. Nothing polls except the battery, which shares the clock's wakeup each minute. Connection and power changes arrive as D-Bus signals in builds with `notifications`.
- Click Applications next to Finder or press Command + Space. Type to filter by localized name, press Command + 1 for the grid, Tab or Shift + Tab for categories, then arrows and Return to launch. Click the magnifier to fold the grid back into the search field. Escape dismisses it. The browser reads the same catalog as Finder and adds three native actions. Files, clipboard history and keyword indexing are pending.
- Run `XDG_RUNTIME_DIR=/path/from/launcher LUMA_KEYBOARD=pc python3 probe.py --launcher` in a clean 1920 × 1080 preview at 1× with the PC profile and English labels. The probe writes a temporary desktop entry under the lab runtime, launches a marker command through GIO and checks restoration of the initial Notes view.
- Open Finder → Applications or press Command + Shift + A in Finder. Use the arrow keys and Return or double-click an entry. Escape returns to files. This temporary view uses visible desktop entries and an installed `gio launch`. Only open trusted applications. A launcher can require services or display protocols missing from this lab.
- Test with `python3 probe.py --applications` in a fresh preview with two or more visible launchers. The probe browses without starting an application. Use `--dock` and `--dock-edges` in separate disposable previews at 1920 × 1080 and 1×. The latter changes the lab's local settings.
- Finder supports double-click, Return, Command + Up and Space for a short text preview. The lab home is isolated. Terminal launches [Luma Terminal](../../apps/terminal/experiment.md) when its binary is next to the panel or on PATH, and Ptyxis otherwise. Set `LUMA_NATIVE_TERMINAL=0` to use Ptyxis. For functional tests use `probe.py --network` with the measurements/network directory prepended to PATH only for the disposable lab, and `probe.py --finder` with a clean 1920 × 1080 preview at 1× and Documents/Example.txt in a disposable home.


- `LUMA_KEYBOARD=mac` uses Super as Command. The virtual lab defaults to this profile. `LUMA_KEYBOARD=pc` exchanges left Alt and Super through XKB so left Alt acts as Command. Control and AltGr remain separate.
- The compositor recognizes Command+Tab, Command+grave, Command+M/H/W/Q and Control+Command+F. Switching uses recent windows, client connection and app ID. Quit requests window closure without killing processes. Multi-process grouping and the visual switcher are pending.
- Notes handles Command+N/A/X/C/V/Z and Shift+Command+Z. The temporary editor supports whole-text selection and appending text. Linux client translation remains experimental in design.
- `LUMA_LANGUAGE=en` or `es` overrides LC_ALL, LC_MESSAGES and LANG for shell strings. Unsupported locales fall back to English. See [catalogs](../gpui/locales/).
- Output size and scale are selected at startup. The compositor advertises wl_output, xdg-output, viewporter and fractional scale. Check client buffers and pointer coordinates separately. Dynamic mode switching and per-monitor scaling remain open.
- **System Settings → Wallpaper** applies a background to every desktop. Click a tile, or use the arrow keys and Return or Space. The native compositor path requires ImageMagick 7 for live changes. The GPUI wallpaper fallback (`LUMA_WALLPAPER_MODE=gpui`) supports startup selection only.
- The original design is bundled. For private tests install your own images under `assets/wallpapers/` as `magnolia.png`, `eclipse.png` and `indigo.png`. Only available images get tiles. No optional artwork is embedded in the executable.
- The optional local HEIC slot reads `$XDG_DATA_HOME/luma/wallpapers/hello-grey.heic` (default `~/.local/share/luma/wallpapers/hello-grey.heic`). Supply your own authorized file. With an HEIC decoder, ImageMagick reads only the first image and uses a centered cover crop. No HEIC is distributed. The GPUI startup fallback does not guarantee HEIC decoding.
- The physical session remembers the last successfully applied name in `$XDG_CONFIG_HOME/luma/wallpaper` (default `~/.config/luma/wallpaper`). A missing local image falls back to the original. Use `LUMA_WALLPAPER_NAME=default` or the local image name without extension to override the initial selection for one launch. Virtual labs use disposable configuration.
- For a four-image test, use a fresh private lab with the optional PNGs, original background, English UI, preview enabled, 1920 × 1080 at scale 1. From this directory, run `XDG_RUNTIME_DIR=/path/from/launcher python3 probe.py --wallpapers`. The probe checks live changes, saved state, staging file cleanup and exact restoration of the original sky.

## Measurement and visual checks

Run `./visual.sh` with release binaries, Python 3, Inter and ImageMagick 7. It creates disposable virtual sessions and compares every RGBA component between the GPUI and compositor wallpaper paths at 1280 × 800 at 100% and 1920 × 1080 at 100%, 125% and 150%. It rejects an empty background. Check clock changes and font loading if images differ. Use a new output directory as the first argument or the default under docs/.local. This is a within-build comparison. Review [versioned screenshots](../../docs/screenshots/README.md) for changes between builds.

Use `./components.sh --compare` for separate memory samples and `python3 latency.py` with weston-eventdemo for synthetic keyboard delivery. Neither measures physical input-to-display latency. LUMA_RENDER_NODE selects the render node.

The protocol delegation code adapts Smithay’s minimal example. See [its MIT notice](LICENSE-Smithay).

## Two-desktop session

The physical and virtual launchers use the same lab session script. It needs Bash with wait -n -p support. The panel and Dock share one process. Notes keeps its in-memory document in another. An exited panel is restarted up to three times per lab session. A compositor failure [restarts the session](#recovery-after-a-compositor-failure). Notes does not persist across its own process failure. The older combined GPUI mode remains for direct comparisons.

- Control + Left / Right switches workspaces without wrapping. Control + Shift + Left / Right moves the front window and follows it as a lab convenience. The desktop list is managed internally. The visual overview is pending.
- Hold Command and press Tab repeatedly. The candidate list stays in its original order until release. Shift reverses direction. Escape cancels. The prototype cycles through apps on the current desktop, including minimized windows. Identity uses the Wayland client and app ID.
- Select the Luma symbol for System Settings. Dock size, date and weekday preferences use the isolated XDG profile. The panel reads the current connection when you open its menu. Use the Network page for active scans and connection requests. On unsupported systems the status may be unavailable.
- For functional testing only, start an isolated 1920 × 1080 virtual lab at scale 1 with the PC profile and preview enabled. Run `XDG_RUNTIME_DIR=/path/from/launcher python3 probe.py --workspaces`. This modifies a disposable note. Performance results for this milestone must come from physical sessions.

## Dock and effects lab

The physical launcher starts the desktop with Notes available on demand. Select Notes in the Dock to open a note. Use `--with-notes` for the original startup scene, `--on-demand` for the same behavior in the virtual lab or `--shell-only` to omit the Notes launcher. Session shutdown still discards all notes.

The Dock pins Finder, Applications, Notes, Terminal, GNOME Calculator and System Settings. It uses the installed Calculator desktop entry with a limited hicolor and pixmaps lookup. Install `ptyxis` for the Terminal fallback and `gnome-calculator` to test both launchers. Open **System Settings → Desktop & Dock → Reduce motion** to disable magnification and launch movement.

Set `LUMA_EFFECTS` to `off`, `shadows`, `glass` or `both` (default). Glass applies to the Dock, native sidebar strips and the expanded grid on the ordinary GLES path. Shadows apply to Finder, Notes, Settings and the launcher. Neither effect is applied in the full-screen path. The fallback retains the ordinary shell colors.

For a disposable physical benchmark only, start the launcher with `LUMA_EFFECTS_LAB=1 LUMA_TIMING=1 LUMA_SCALE=1 ./standalone.sh --with-notes > /path/to/private-log 2>&1`. Use a new private log, 1920 × 1080 at 75 Hz and medium Dock icons. From a second terminal as the same user, run `python3 measure-effects.py /path/to/private-log` in this directory. The sampler uses noninteractive sudo to read per-process memory and DRM counters on Magnolia. Inspect it before use. The script moves the foreground demo note and the pointer. Do not interact with the lab until it finishes. Keep lab controls disabled in regular sessions.

For Dock regression checks use a fresh virtual lab at scale 1 and 1920 × 1080 with the private preview enabled. Use the printed runtime directory to run `python3 probe.py --dock` and `python3 probe.py --workspaces` on separate fresh sessions. The first checks magnification and exact restoration of the lower 180 pixels after exit. The second moves a note between desktops and launches Calculator.

The GPUI build selects Wayland by default. Its optional `--features x11` flag restores the old client backend. It does not add XWayland support to the compositor. Run `python3 tools/measure_build.py` at the repository root after building both Linux binaries. Use the release output sizes together with the per-process measurements.

## External notifications

Build the GPUI client with `--features notifications`, or set `LUMA_NOTIFICATIONS=1` for the compact build tool. The panel registers `org.freedesktop.Notifications` only when the launcher marks a private bus. It leaves an existing owner alone. Run `notify-send -a Calendar -t 5000 "Appointment" "In five minutes"` inside that session and open the clock. The [protocol](https://specifications.freedesktop.org/notification/latest/protocol.html) subset covers plain text, replacement by ID, dismissal and expiration. Zero and server-default timeouts stay in memory until removed or evicted. The 24-entry limit applies to local and external notices together. Restarting the panel clears them.

In a disposable 1920 × 1080 preview at 1×, run `bash test-notifications.sh` and `python3 probe.py --external` with the preview runtime directory and its private session bus. These tests use notify-send and GDBus. They do not change system notification settings.

## Native appearance

Open **System Settings → Appearance**. Light and Dark change native surfaces. Auto follows the appearance GPUI reports, which can stay light on a private bus. The tint slider updates the preview while dragging and saves on release. Choose an accent for selections and switches. The panel and Notes reload preferences on notification. Finder refreshes on activation. Third-party apps keep their own themes. Use the arrow buttons or Command+[ and Command+] for Settings history.

Run `python3 probe.py --appearance` with a fresh preview runtime at 1920 × 1080, scale 1, default preferences and Python 3.11+. The probe clicks the enlarged Settings icon above the glass, switches appearance and checks saved preferences and back/forward navigation. Use separate fresh sessions for `--dock`, `--dock-edges`, `--applications` and `--wallpapers`.

## External windows

Use Control + Command + primary drag to move a window without a usable title bar. Right-click a running application in the Dock and choose **Keep in Dock**. Click a running icon to focus or restore a window. See [client observations and limits](../../docs/external-windows.md).

Run `python3 probe.py --drag` against a fresh isolated preview with Notes, 1920 × 1080, scale 1 and the PC keyboard profile. For `--running`, start a fresh GNOME Text Editor window on that private display and bus with no saved pins and English labels. This probe writes pins in the disposable profile and closes the blank editor. Never point it at a working session.
