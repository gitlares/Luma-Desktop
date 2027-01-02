# Software Update

Open System Settings → Software Update or choose Software Update in the Luma menu. Both routes activate the same Settings window. Luma uses the shared luma-ui layout, an on-demand Rust view, and the existing Ubuntu package helper. There is no update terminal or new resident process. Emergency recovery after a failed graphical login remains available from the console on Luma OS.

## Channels

- Stable is the default for new installations. It receives a tested build promoted unchanged from Development.
- Development uses the existing signed repository at the apt-testing release URL. This keeps earlier installations on the same feed. There is no third channel.
- Changing the channel validates the new signed index before replacing the system source. It affects the whole computer. Switching to Stable while ahead waits for Stable to catch up. It does not downgrade the running system.
- A standalone installation updates luma-desktop only. A Luma OS installation updates both packages to the same version. The updater uses the installed package set to decide. The existing daily check on Luma OS continues to update the menu indicator. A desktop-only installation can check manually.

## Release procedure

Write short English and Spanish notes in packaging/deb/notes.en and notes.es for every build. Use one line per language with items separated by a space, a vertical bar and a space. The build embeds both fields in the desktop package. APT includes them in Packages, authenticated by InRelease. The page shows candidate notes when available and installed notes otherwise. Older builds may have no notes.

After testing and obtaining publication approval, publish with `packaging/publish.sh development --push`. To promote the tested version, use `packaging/publish.sh stable --push` in the same workspace. Verify that the desktop and OS package SHA-256 values match across both channels. Never rebuild for promotion.

## Recovery and verification

Settings requests administrator authorization through sudo when needed. It sends a password only over stdin. No privileged command is constructed from release notes. Check, install and restore run off the render thread. The first update of a desktop-only machine needs the installed build available in its archive to seed recovery. Keep the current and previous package directories under /var/lib/luma/packages. Restoring an older release also restores its interface. Sign out and back in to load a new desktop.

Run the integration test in a disposable Linux container, never on a workstation. Repeat with `-e TEST_OS=1` for the paired package test.

```sh
docker run --rm --network none -v "$PWD:/src:ro" -w /src luma-image bash packaging/test-native-update.sh
```

## Interface verification

[English](../../docs/screenshots/0b798ed/native.png) · [Spanish](../../docs/screenshots/0b798ed/native-es.png)

The packaged Settings client ran in a private 1280 × 800 Wayland session on Magnolia. A fixture returned the release notes and three example versions, and recorded the commands issued by Settings. The signed APT installation and offline restore tests ran separately in disposable containers.
