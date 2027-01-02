# Software Update

Open System Settings → Software Update or choose Software Update in the Luma menu. Both routes activate the same Settings window. Luma uses the shared luma-ui layout, an on-demand Rust view, and the existing Ubuntu package helper. There is no update terminal or new resident process. Emergency recovery after a failed graphical login remains available from the console on Luma OS.

## Channels

- Stable is the default for new installations. It receives a tested build promoted unchanged from Development.
- Development uses the existing signed repository at the apt-testing release URL. This keeps earlier installations on the same feed. There is no third channel.
- Changing the channel validates the new signed index before replacing the system source. It affects the whole computer. Switching to Stable while ahead waits for Stable to catch up. It does not downgrade the running system.
- A standalone installation updates luma-desktop only. A Luma OS installation updates both packages to the same version. The updater uses the installed package set to decide. The existing daily check on Luma OS continues to update the menu indicator. A desktop-only installation can check manually.

## Release procedure

Git tracks source changes. APT delivers packages. Feature branches merge into `main` after review. The separate `gh-pages` branch hosts the website. Neither merge publishes desktop packages.

1. Choose the next unused Alpha number and a clean reviewed commit. For Alpha 4 the local build command was `LUMA_ALPHA=4 ./packaging/build-deb.sh`. Keep the number increasing across candidates. Write short, matching notes in `packaging/deb/notes.en` and `notes.es` before building. Separate items with ` | `. Keep the two packages together.
2. Test the candidate locally. Record the source commit, package version, hashes, test results and limitations. Run `./packaging/publish.sh development` to verify the proposed repository. Only after approval, run `./packaging/publish.sh development --push`. Verify the published signed index and both hashes. Development users can then test the candidate while Stable stays unchanged.
3. **Wait for Daniel to name the Alpha he wants on Stable.** Tests have no authority to promote a release. Resolve that number to its exact Debian version in the [changelog](../../CHANGELOG.md). Verify that both Development hashes match the recorded pair.
4. For the approved version, set `LUMA_PROMOTE` to the exact Debian version, including the plus sign. Run `LUMA_PROMOTE="$version" ./packaging/publish.sh stable` for a dry run with the approved value in `version`. Add `--push` only for the approved promotion. The script downloads signed Development packages, checks them and selects that exact pair. Never rebuild or substitute a newer candidate.
5. Verify both published hashes again and update the changelog, README files and site. Preserve previous packages and rollback data. Cleanup requires separate approval.

## Recovery and verification

A release can add Ubuntu dependencies. A new live drive has no Ubuntu index, so apt cannot find them. The helper then exits with 11, Settings asks for permission, and the approved run downloads the index, about 32 MB on 2027-01-02, before installing. Exit 12 means a failed download and 2 any other failure. With `--progress` after the version, the helper prints `progress PERCENT download|install` lines before its report. The output of the last request stays in `/var/log/luma-update.log`. Alpha 4 and Alpha 5 lack this step. On those, run `sudo apt-get update` once before updating. After updating from them, restart with `sudo reboot`, because their menu cannot open Log Out or Restart once the program file changes.

Settings requests administrator authorization through sudo when needed. It sends a password only over stdin. No privileged command is constructed from release notes. Check, install and restore run off the render thread. The first update of a desktop-only machine needs the installed build available in its archive to seed recovery. Keep the current and previous package directories under /var/lib/luma/packages. Restoring an older release also restores its interface. Restart Luma in Settings loads the new desktop: a live drive opens it directly, other systems return to the login screen.

Run the integration test in a disposable Linux container, never on a workstation. Repeat with `-e TEST_OS=1` for the paired package test. It also covers a release that needs a new Ubuntu package on a system without Ubuntu's index.

```sh
docker run --rm --network none -v "$PWD:/src:ro" -w /src luma-image bash packaging/test-native-update.sh
```

## Interface verification

[English](../../docs/screenshots/0b798ed/native.png) · [Spanish](../../docs/screenshots/0b798ed/native-es.png)

The packaged Settings client ran in a private 1280 × 800 Wayland session on Magnolia. A fixture returned the release notes and three example versions, and recorded the commands issued by Settings. The signed APT installation and offline restore tests ran separately in disposable containers.
