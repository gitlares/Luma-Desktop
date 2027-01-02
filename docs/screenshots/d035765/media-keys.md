# Media keys · d035765

Magnolia, Radeon RX 6500 XT, virtual Wayland output, 1920 × 1080, English, project wallpaper.
The physical monitor was not used. Original captures at [100%](volume-1.png) and [175%](volume-1.75.png) show a single volume-up event from a simulated 42% sink. The panel requested 49% and restored the central 650 × 200 region pixel for pixel after the HUD expired.

## Input contract

The keyboard driver resolves Fn. F1–F12 remain available to clients. Only Control and Alt with a console-switch keysym request a VT. F12 no longer exits the monitor session. Brightness (224/225), keyboard illumination (229/230), mute (113) and volume (114/115) use Linux event codes. Mute is edge-triggered. Other keys repeat after 350 ms at 75 ms intervals until release, device removal or seat loss. Transport keys still pass through to clients.

The panel serializes commands off the UI thread. Audio uses the existing wpctl backend. Display and keyboard brightness use writable sysfs controls or the optional login1 SetBrightness method for the calling session. Screen brightness has a 2% floor. Keyboard illumination can turn off. No helper stays resident. Feedback is suppressed while menus or the app switcher occupy the surface.

## Verification

Run `python3 experiments/gpui/test-media.py experiments/compositor/target/release/luma-compositor` after building the compositor. This creates a temporary compositor with a private socket and no physical devices. The test checks the seven messages, held keys, release, reset and seat loss. GPUI tests cover simulated backlights. Separate virtual panel tests checked duplicate presses, volume changes and mute with a private wpctl stub.

Physical Fn translation, backlight authorization, speaker output, real display latency and resource measurements remain to be checked after installation. No physical performance claims are derived from the virtual output.
