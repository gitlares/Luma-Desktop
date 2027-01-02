# Package and live image

Builds Luma as Ubuntu packages and assembles a live, installable USB image for amd64 UEFI machines. Everything runs in containers. The scripts write only to `packaging/out` and named Docker volumes. They never write to a disk or publish anything. Only `write-usb-macos.sh` erases a drive, and it refuses one whose name and size differ from those you pass.

```sh
./packaging/prepare-live.sh                         # verify the signed Stable pair and build the installer
LUMA_LOCALE=en_US.UTF-8 LUMA_KEYBOARD_LAYOUT=us ./packaging/build-image.sh  # local ISO only
./packaging/check-live.sh packaging/out/luma-*-amd64.iso
```

Use a clean checkout with Docker, GitHub CLI and shasum. The live preparer verifies InRelease with the pinned public key, checks the Packages digest and both package hashes, then stages the newest matching Stable pair. It replaces Luma packages in packaging/out/repo. The installer is built locally from this checkout. Ubuntu packages resolve at build time. For a separate source build, use build-deb.sh instead. No GitHub Actions run.

Keep this modified Ubuntu image local pending redistribution review. Record the checkout, ISO SHA-256 and package manifest together. A successful live boot does not establish that a permanent installation is safe.

| Package | Contents |
|---|---|
| `luma-desktop` | Compositor, GPUI shell, session scripts and a login entry. Installs next to GNOME on any Ubuntu 26.04 amd64 system. |
| `luma-os` | What a machine with only Luma needs: login screen with a text login behind it, changing between people, automatic login on live media, Broadcom Wi-Fi driver selection. |
| `luma-installer` | Calamares configuration. Live media only. The installer removes it from the new system. |

The package keeps the repository layout under `/usr/lib/luma` because the session scripts use relative paths. Replace that with an explicit library directory once the scripts accept one.

Luma is a desktop for Ubuntu, not a new distribution. The image exists only to test the whole experience under controlled conditions. Ubuntu keeps delivering its own updates.

## Start the live drive

Use an amd64 UEFI machine or QEMU. Writing an image erases the chosen USB drive. Verify its identity, disconnect other external disks and back up any data first. On an Intel Mac choose EFI Boot. The menu waits ten seconds.

| Entry | Behavior |
| --- | --- |
| Try Luma | Default, no persistence or automatic disk installation. Open Install Luma in Applications to start setup. |
| Install Luma | Open Calamares in the live session. Review the disk plan before confirming. Closing the installer leaves the live desktop. |
| Try Luma (show startup messages) | Nonpersistent troubleshooting session. |
| Luma portable (save changes on USB) | Opt-in persistence for a prepared USB. Casper may create a writable partition. |
| Automatic check | Hardware diagnostics. Writes reports on the drive and shuts down. |
| Console and disk tools | Recovery tools for experienced users. |

The guided layout uses ext4 by default. Optional LUKS2 encryption leaves the EFI partition and a separate 4 GB boot partition unencrypted. Keep a backup of the unlock passphrase. The installer also offers Btrfs, XFS and manual partitioning. The live image includes LVM tools and ubuntu-drivers for hardware detection. Their presence does not guarantee a guided LVM setup or automatic driver installation. See [L34](../docs/checklist.md) for the remaining Ubuntu LTS acceptance tests.

SSH is installed but off, and accepts only keys. To allow remote help, run `sudo systemctl enable --now ssh` and `ssh-import-id gh:USER`.

### Personal setup for one drive

The image holds no account details. To prepare a drive for one person, put these files in a private folder and pass it as `LUMA_SETUP` to `write-usb-macos.sh`:

| File | Use |
|---|---|
| `user` | Account name |
| `password-hash` | SHA-512 crypt hash for that account |
| `authorized_keys` | Public keys for SSH. Turns SSH on |
| `ssh-password` | Empty marker. Also accepts the password over SSH, from private network addresses only |

The first start applies them once. Later password changes are kept. Anyone with the drive can read the folder, so choose a temporary password.

### Browser

`LUMA_BROWSER=brave-origin ./packaging/build-image.sh` installs Brave Origin from Brave's repository, makes it the default browser and adds it to the Dock. It is off by default, because the terms for redistributing Brave in a public image have not been reviewed.

The report leaves out serial numbers and MAC addresses. `luma-rescue-disk` erases one failing disk and looks for a healthy part. It runs only from a boot entry that names the computer model, the disk model and the exact size, so the image does not include one.

### New boot files for an existing drive

`luma-update` cannot change the kernel, the start screen or the boot menu, because they load before the saved changes. Copy `casper/initrd`, `boot/grub/luma.png`, `boot/grub/luma.pf2` and `boot/grub/grub.cfg` from a newer image to the `LUMA` volume. This keeps the files and settings on the drive, and works only while both images have the same kernel. Apply the kernel options that `write-usb-macos.sh` added to the old `grub.cfg` again, or the drive starts with another account. The mark appears while turning off once `plymouth` and `plymouth-label` are installed.

## Move a new build to an installed system

Copy the new package and install it. Luma keeps the user's files.

```sh
sudo apt install ./luma-desktop_VERSION_amd64.deb
```

## Testing

`test-vm.py` boots the image in QEMU inside a container, with software graphics and an emulated processor. It checks that the system starts and responds. It says nothing about performance or real hardware.

```sh
docker build -q --target vm -t luma-vm packaging
docker run --rm -v "$PWD/packaging:/p" luma-vm python3 /p/test-vm.py --iso /p/out/IMAGE.iso --out /p/out/shots 120 shot=desktop
```

For the [offline installer smoke test](../docs/screenshots/live-0b798ed/verification.md), use a disposable disk and a read-only image. Keep exactly one ISO in the output directory. Adjust the Down key timing to the boot menu on your host. The temporary disk disappears when the container exits.

```sh
mkdir -p packaging/out/trial
docker run --rm --network none -v "$PWD/packaging:/p:ro" -v "$PWD/packaging/out/trial:/shots" luma-vm bash -ec '
  qemu-img create -f qcow2 /tmp/trial.qcow2 36G
  python3 /p/test-vm.py --iso /p/out/luma-*-amd64.iso --disk /tmp/trial.qcow2 --memory 3G --out /shots 8 key=down 1 shot=menu 2 key=ret 240 shot=installer'
```

## Target hardware: MacBook Pro A1502

The machine in use is the early 2015 model, MacBookPro12,1. The automatic check read these on January 1, 2027.

| Part | Result |
|---|---|
| Graphics | Iris 6100, `i915`. Luma's desktop appeared. |
| Wi-Fi | BCM43602 with `brcmfmac` from the kernel. It lists networks. Connecting is untested. |
| Keyboard, trackpad, Bluetooth, sound | Detected with kernel drivers. ISO keyboard. |
| Camera | No driver in Ubuntu. |
| External monitor | The kernel sees it on HDMI. The Mac does not offer `EFI Boot` while it is connected, so connect it after choosing. |
| Internal SSD | Refused every write and TRIM in the first rewrite test, without link errors. A second attempt with `luma-rescue-disk` is pending. |

Apple used the same number for two earlier machines, MacBookPro11,1 from 2013 and 2014. Those need `wl` from `broadcom-sta-dkms` for Wi-Fi, a proprietary module whose [license](https://packages.ubuntu.com/resolute/broadcom-sta-dkms) needs review before publishing an image, and have [incomplete Vulkan support](https://bugs.launchpad.net/bugs/2038313) in Mesa. Neither has been tried. See [EveryMac](https://everymac.com/ultimate-mac-lookup/?identify=A1502) for the differences.

## Updates

[Software Update](deb/updates.md) in Settings controls the system-wide channel. New installations use [Stable](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-stable). [Development](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-testing) retains the historical URL. The repository publishes the same tested binaries to Stable without rebuilding. A nonpersistent live session cannot retain updates.

Published package binaries are retained. Follow the [manual release procedure](deb/updates.md#release-procedure) for each channel. `publish.sh new-key` creates the signing key in `~/.config/luma-archive-key`. Only `public.asc` belongs in the repository, as `packaging/os/files/usr/share/keyrings/luma-archive.asc`. Without `secret.asc`, installed systems reject every later update, so keep a backup.

Checked on January 1, 2027 in containers and in QEMU with the live image: update, return, failed installation, version that cannot start, changed signature, no network. Not yet checked on the MacBook.

## Before publishing

- Canonical's [policy](https://canonical.com/legal/intellectual-property-policy) allows modifying Ubuntu for personal or internal use. Distributing a modified version under its trademarks needs approval, otherwise the trademarks must go. Get a proper review first. The image still identifies itself as Ubuntu internally.
- Complete the [license review](../THIRD_PARTY.md). The package collects crate notices automatically. That does not replace the review.
- The lock is experimental and has not been reviewed independently. Use the live image for testing only. Verify automatic locking and permanent installation on hardware before relying on them.
