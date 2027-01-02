# Package and live image

Builds Luma as Ubuntu packages and assembles a live, installable USB image for amd64 UEFI machines. Everything runs in containers. The scripts write only to `packaging/out` and named Docker volumes. They never write to a disk or publish anything. Only `write-usb-macos.sh` erases a drive, and it refuses one whose name and size differ from those you pass.

```sh
./packaging/build-deb.sh                            # packages in packaging/out/repo
LUMA_LOCALE=en_US.UTF-8 LUMA_KEYBOARD_LAYOUT=us ./packaging/build-image.sh  # image in packaging/out
```

The build accepts committed sources. The package version comes from the commit time, so a newer commit always sorts as an upgrade.

| Package | Contents |
|---|---|
| `luma-desktop` | Compositor, GPUI shell, session scripts and a login entry. Installs next to GNOME on any Ubuntu 26.04 amd64 system. |
| `luma-os` | What a machine with only Luma needs: login screen with a text login behind it, changing between people, automatic login on live media, Broadcom Wi-Fi driver selection. |
| `luma-installer` | Calamares configuration. Live media only. The installer removes it from the new system. |

The package keeps the repository layout under `/usr/lib/luma` because the session scripts use relative paths. Replace that with an explicit library directory once the scripts accept one.

Luma is a desktop for Ubuntu, not a new distribution. The image exists only to test the whole experience under controlled conditions. Ubuntu keeps delivering its own updates.

## Start the live drive

UEFI only. Choose `EFI Boot` on a Mac. Luma's mark appears while it loads, with a bar that follows the copy to memory. Escape switches between the mark and the startup messages.

Press Escape during the first three seconds, before the bar appears, for the menu:

| Entry | Use |
|---|---|
| Luma | The desktop, with `Install Luma` and `Wi-Fi` in the launcher. Loads into memory and keeps changes on the drive. |
| Luma, showing startup messages | The same start with text only, to see where a problem occurs. |
| Luma from the drive, without saving | For computers with little memory. |
| Automatic check | Identifies the hardware, samples the internal disks without writing to them, saves a report in `luma-reports` on the drive and turns the machine off. |
| Console and disk tools | Text console with large type. |

The default entry copies 1.7 GB to memory, so a slow drive only affects the start. It needs 4 GB of memory. On the first start casper turns the free space that `write-usb-macos.sh` leaves into an ext4 partition named `writable`, which holds files, settings and added packages. Writing the drive again erases them.

If the card is locked, Luma starts without saving and says so. macOS may still be able to write a card whose reader reports it as locked on the MacBook.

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

`Software Update…` in the Luma menu and `Software Update` in the launcher run `luma-update`. It checks Luma's own signed APT repository, shows the download size and installs `luma-desktop` and `luma-os`. An update is about 9 MB. It never touches the kernel, which the live drive loads from outside the saved changes, and asks before downloading anything from Ubuntu. Ubuntu's security updates are separate.

- The previous packages stay in `/var/lib/luma/packages`, so going back needs no network. The image includes its own packages there.
- Until a new version has ended one session normally, `luma-session` waits for it and offers the previous version if it fails. A session that hangs is not detected. Use `luma-update` from a text console.
- `luma-update.timer` checks once a day, about 3 KB, and never installs anything. When a new version exists, the menu entry shows `1 update`. The menu looks for that note only when it opens, so nothing stays running.
- A live drive that cannot save changes gets a warning instead of an update that would disappear.

The repository is a set of files in a [GitHub release](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases), one release per channel. It was chosen on January 1, 2027. GitHub Pages also works but needs the packages in a branch and allows 1 GB. A server of our own needs maintenance. Downloading a binary without APT would mean writing signature, dependency and rollback handling again.

| Channel | Contents |
|---|---|
| `apt-testing` | Each build that passes the checks. Images use it for now. |
| `apt-stable` | A version already used in testing, copied without rebuilding. |

```sh
./packaging/build-deb.sh
./packaging/publish.sh testing          # prepare packaging/out/apt-testing and review it
./packaging/publish.sh testing --push   # publish, with the owner's approval
./packaging/publish.sh stable --push    # promote the newest version in testing
```

Each channel keeps three versions. `publish.sh new-key` creates the signing key in `~/.config/luma-archive-key`. Only `public.asc` belongs in the repository, as `packaging/os/files/usr/share/keyrings/luma-archive.asc`. Without `secret.asc`, installed systems reject every later update, so keep a backup.

Checked on January 1, 2027 in containers and in QEMU with the live image: update, return, failed installation, version that cannot start, changed signature, no network. Not yet checked on the MacBook.

## Before publishing

- Canonical's [policy](https://canonical.com/legal/intellectual-property-policy) allows modifying Ubuntu for personal or internal use. Distributing a modified version under its trademarks needs approval, otherwise the trademarks must go. Get a proper review first. The image still identifies itself as Ubuntu internally.
- Complete the [license review](../THIRD_PARTY.md). The package collects crate notices automatically. That does not replace the review.
- The lock is experimental and has not been reviewed independently. Use the image for testing only.
