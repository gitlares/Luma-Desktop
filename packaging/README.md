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
| `luma-os` | What a machine with only Luma needs: text login through greetd, automatic login on live media, Broadcom Wi-Fi driver selection. |
| `luma-installer` | Calamares configuration. Live media only. The installer removes it from the new system. |

The package keeps the repository layout under `/usr/lib/luma` because the session scripts use relative paths. Replace that with an explicit library directory once the scripts accept one.

## Start the live drive

UEFI only. Choose `EFI Boot` on a Mac. The menu waits five seconds and offers:

| Entry | Use |
|---|---|
| Luma | The desktop, with `Install Luma` and `Wi-Fi` in the launcher. Loads into memory and keeps changes on the drive. |
| Luma from the drive, without saving | For computers with little memory. |
| Automatic check | Identifies the hardware, samples the internal disks without writing to them, saves a report in `luma-reports` on the drive and turns the machine off. |
| Console and disk tools | Text console with large type. |

The default entry copies 1.4 GB to memory, so a slow drive only affects the start. It needs 4 GB of memory. On the first start casper turns the free space that `write-usb-macos.sh` leaves into an ext4 partition named `writable`, which holds files, settings and added packages. Writing the drive again erases them.

SSH is installed but off, and accepts only keys. To allow remote help, run `sudo ssh-keygen -A`, `sudo systemctl enable --now ssh` and `ssh-import-id gh:USER`.

The report leaves out serial numbers and MAC addresses. `luma-rescue-disk` erases one failing disk and looks for a healthy part. It runs only from a boot entry that names the computer model, the disk model and the exact size, so the image does not include one.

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

## Updates (proposal, not approved)

Ubuntu keeps delivering the kernel, drivers and security fixes from its own archive. Luma adds one signed APT repository with two suites.

- `testing` receives each build that passes the automated checks. It is for the project's own machines.
- `stable` receives a build already used in `testing`, copied without rebuilding.

Both keep the previous versions, so `apt install luma-desktop=VERSION` goes back. The installed system needs one source entry with the public key in `Signed-By`. The repository consists of static files, so any web host works. Keep the private key out of the repository and off the web host.

New images are needed only for new hardware support or a new Ubuntu release. An installed system never needs reinstalling for a Luma update.

Open decisions: the host, who holds the key, and whether updates install automatically.

## Before publishing

- Canonical's [policy](https://canonical.com/legal/intellectual-property-policy) allows modifying Ubuntu for personal or internal use. Distributing a modified version under its trademarks needs approval, otherwise the trademarks must go. Get a proper review first. The image still identifies itself as Ubuntu internally.
- Complete the [license review](../THIRD_PARTY.md). The package collects crate notices automatically. That does not replace the review.
- Luma still lacks a secure lock. Use the image for testing only.
