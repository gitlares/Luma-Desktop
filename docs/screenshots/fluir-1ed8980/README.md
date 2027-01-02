# Fluir on Magnolia

January 2, 2027. Virtual Wayland sessions on Linux, GPU render node, 1920 × 1080, development binaries built from the working tree based on `1ed8980`. The source landed locally as `ef71e25` after rebasing onto the Files toolbar update.

- [100%](luma.png) shows the default Luma wallpaper after launching the preview with Enter in Spanish.
- [150%](luma-150.png) shows an earlier run with the same wallpaper in English, before the key release and frame pacing changes.

The Settings and lock screen captures include the local account name and are excluded from the public archive. Private wallpaper previews are excluded too. The Spanish Settings capture passed the four-corner probe at 100%.

## Reproduction

Open System Settings → Screen Saver. Preview with the switch off. Return with Escape and switch to Gentle at 75% speed. Check the saved value in `$XDG_CONFIG_HOME/luma/screen-saver`. Enable a one-minute delay, leave the session untouched and then wake it. Lock during a separate preview and verify the lock screen replaces the animation. Check another activation against the first. Expect different paths and continuous motion. Changing the background uses the same gallery as Wallpaper.

The compositor creates shader programs on first use and retains a desktop snapshot only for the entrance and return transitions. The animation targets 30 fps on AC and 20 fps on battery. Automatic activation on battery is opt-in. Reduce Motion suspends the effect. The screen saver itself does not authenticate users.

## Results

A continuous 150% capture showed the desktop at 58 seconds, the transition at 62 seconds and Fluir at 65 seconds. Escape at 66 seconds restored the desktop by 68 seconds. A separate lock command took precedence over the preview. A preview request with Reduce Motion set stayed on the desktop. The Linux monitor and notifications test suites passed 52 and 91 tests respectively, with one compositor test ignored. The Linux inventory matched 564 package versions.

## Virtual measurements

A single warmed run sampled the compositor alone with Settings open at 150%, without a viewer. Each three-second sample followed four seconds of settling. CPU is summed thread runtime as a percentage of one core. PSS comes from smaps_rollup and GPU totals from a single DRM client in fdinfo.

| Phase | CPU | PSS KiB | GTT KiB | VRAM KiB |
| --- | ---: | ---: | ---: | ---: |
| Idle | 0.00% | 37441 | 14256 | 81920 |
| Gentle | 1.46% | 37447 | 6156 | 90608 |
| Returned | 0.29% | 37479 | 6156 | 90608 |

These are virtual observations with a warmed allocator. Physical display timing, input devices, battery, suspend, multi-monitor behavior and comparison with a release baseline remain unverified.
