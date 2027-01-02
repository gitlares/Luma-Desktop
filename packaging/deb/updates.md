# Software Update

Open System Settings → Software Update or choose Software Update in the Luma menu. Both routes activate the same Settings window. Luma uses the shared luma-ui layout, an on-demand Rust view, and the existing Ubuntu package helper. There is no update terminal or new resident process. Emergency recovery after a failed graphical login remains available from the console on Luma OS.

## Channels

- Stable is the default for new installations. It receives a tested build promoted unchanged from Development.
- Development uses the existing signed repository at the apt-testing release URL. This keeps earlier installations on the same feed. There is no third channel.
- Changing the channel validates the new signed index before replacing the system source. It affects the whole computer. Switching to Stable while ahead waits for Stable to catch up. It does not downgrade the running system.
- A standalone installation updates luma-desktop only. A Luma OS installation updates both packages to the same version. The updater uses the installed package set to decide. The existing daily check on Luma OS continues to update the menu indicator. A desktop-only installation can check manually.

## Release procedure

Git tracks source changes. APT delivers packages. Feature branches merge into `main` after review. The separate `gh-pages` branch hosts the website. Neither merge publishes desktop packages.

1. Build a specific reviewed revision locally. Record the commit, package version, release notes and hashes for both packages. Run the affected tests.
2. After approval, publish to Development. Verify the signed index and package hashes against the built files. Test the candidate on a disposable system, including startup, upgrade and rollback. Record hardware checks separately.
3. Before Stable promotion, compare the newest pair in the local `packaging/out/apt-testing` directory with the exact approved Development release. The script selects the last filename in sort order from that directory. It does not validate test results or choose an approved revision automatically. Stop on a mismatch or a blocking regression.
4. After Stable approval, promote that pair unchanged and verify both published package hashes against Development. If a fix is needed, build a new Development candidate and repeat the checks. Users can stay on their chosen channel throughout.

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
