# GPUI shell

For the current desktop, use the [Luma compositor lab](../compositor/README.md). The following instructions reproduce the earlier Sway experiment. Its panel and Dock use layer-shell. Notes is a regular Wayland window. Sway manages focus and receives commands through swaymsg.

## Build the earlier lab

Use stable Rust, the [GPUI Linux prerequisites](https://gpui.rs/docs/platforms/linux/), Sway, swaybg, rsvg-convert, a private D-Bus session and an accessible GPU render node. The two Wasm files are embedded at build time.

```sh
rustup target add wasm32-unknown-unknown
./experiments/extensions/build.sh
cd experiments/gpui
cargo test --locked -j 4
cargo build --locked -j 4
LUMA_LANGUAGE=en ./lab.sh
```

Use the printed runtime directory and only its Wayland and IPC sockets for inspection or shutdown. The default GPU is /dev/dri/renderD128 unless WLR_RENDER_DRM_DEVICE is set.

Open Calculator from the Dock, return to Notes and drag its title bar. Try the left window buttons, Escape, and the Dock. Use demo content because notes are temporary. Choose Simulate Clock Failure from Luma, then Reading Time from View and restart the clock.

The shell uses [English and Spanish catalogs](locales/) selected at startup. The Rust host uses Wasmi with a short-lived process, no imports, a fuel limit, bounded linear memory and a timeout. Only the two bundled examples are allowed. Whole-process limits, saturation handling and operating-system isolation remain open. See [earlier evaluation in Spanish](../../docs/es/investigacion/03-gpui.md).
