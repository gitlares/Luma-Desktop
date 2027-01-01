# Luma compositor lab

Luma owns the Wayland server. Smithay handles protocol infrastructure and Luma implements window placement, focus, stacking, movement and desktop shortcuts. The compositor uses EGL/GLES and the GPUI client uses Vulkan on Magnolia. Neither Sway nor a host GNOME compositor is needed here.

**Use a trusted test environment and demo data.** There is no secure lock, crash recovery, complete popup handling or isolation from hostile clients. Notes disappear on exit. See [known limitations](../../docs/architecture.md) and [measurements](../../docs/development-log.md).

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

## Physical experiment

After building the shell, use the development packages for GBM, DRM, libinput, udev and libseat, plus a working seat provider. Use a local unprivileged console with seat access, no DISPLAY or WAYLAND_DISPLAY and one 1080p 75 Hz display. From this directory run

```sh
cargo build --release --locked --features monitor
./standalone.sh
```

F12 ends the experiment. The temporary Magnolia setup separately handled returning to the previous console. The script does not install a GDM entry or change the default desktop. Losing the seat ends the test. The physical default is the PC profile. The [physical report in Spanish](../../docs/es/investigacion/06-magnolia-hdmi.md) records the specific lab setup.

## Interaction and settings

- `LUMA_KEYBOARD=mac` uses Super as Command. The virtual lab defaults to this profile. `LUMA_KEYBOARD=pc` exchanges left Alt and Super through XKB so left Alt acts as Command. Control and AltGr remain separate.
- The compositor recognizes Command+Tab, Command+grave, Command+M/H/W/Q and Control+Command+F. Switching uses recent windows, client connection and app ID. Quit requests window closure without killing processes. Multi-process grouping and the visual switcher are pending.
- Notes handles Command+N/A/X/C/V/Z and Shift+Command+Z. The temporary editor supports whole-text selection and appending text. Linux client translation remains experimental in design.
- `LUMA_LANGUAGE=en` or `es` overrides LC_ALL, LC_MESSAGES and LANG for shell strings. Unsupported locales fall back to English. See [catalogs](../gpui/locales/).
- Output size and scale are selected at startup. The compositor advertises wl_output, xdg-output, viewporter and fractional scale. Check client buffers and pointer coordinates separately. Dynamic mode switching and per-monitor scaling remain open.
- `LUMA_WALLPAPER_NAME=default` uses the bundled SVG. For local testing place your own PNG in assets/wallpapers as eclipse.png, magnolia.png or indigo.png and use the matching name without the extension. ImageMagick 7 prepares a centered cover texture once at launch. The GPUI fallback is also available with `LUMA_WALLPAPER_MODE=gpui`.

## Measurement and visual checks

Run `./visual.sh` with release binaries, Python 3, Inter and ImageMagick 7. It creates disposable virtual sessions and compares every RGBA component between the GPUI and compositor wallpaper paths at 1280 × 800 at 100% and 1920 × 1080 at 100%, 125% and 150%. It rejects an empty background. Check clock changes and font loading if images differ. Use a new output directory as the first argument or the default under docs/.local. This is a within-build comparison. Review [versioned screenshots](../../docs/screenshots/README.md) for changes between builds.

Use `./components.sh --compare` for separate memory samples and `python3 latency.py` with weston-eventdemo for synthetic keyboard delivery. Neither measures physical input-to-display latency. LUMA_RENDER_NODE selects the render node.

The protocol delegation code adapts Smithay’s minimal example. See [its MIT notice](LICENSE-Smithay).
