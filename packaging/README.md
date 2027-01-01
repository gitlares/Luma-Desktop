# Package and live image

Builds Luma as Ubuntu packages and assembles a live, installable USB image for amd64 UEFI machines. Everything runs in containers. The scripts write only to `packaging/out` and named Docker volumes. They never write to a disk or publish anything.

```sh
./packaging/build-deb.sh                            # packages in packaging/out/repo
LUMA_LOCALE=es_MX.UTF-8 ./packaging/build-image.sh  # image in packaging/out
```

The build accepts committed sources. The package version comes from the commit time, so a newer commit always sorts as an upgrade.

| Package | Contents |
|---|---|
| `luma-desktop` | Compositor, GPUI shell, session scripts and a login entry. Installs next to GNOME on any Ubuntu 26.04 amd64 system. |
| `luma-os` | What a machine with only Luma needs: text login through greetd, automatic login on live media, Broadcom Wi-Fi driver selection. |
| `luma-installer` | Calamares configuration. Live media only. The installer removes it from the new system. |

The package keeps the repository layout under `/usr/lib/luma` because the session scripts use relative paths. Replace that with an explicit library directory once the scripts accept one.

## Testing

`test-vm.py` boots the image in QEMU inside a container, with software graphics and an emulated processor. It checks that the system starts and responds. It says nothing about performance or real hardware.

```sh
docker build -q --target vm -t luma-vm packaging
docker run --rm -v "$PWD/packaging:/p" luma-vm python3 /p/test-vm.py --iso /p/out/IMAGE.iso --out /p/out/shots 120 shot=desktop
```

## Target hardware: MacBook Pro A1502

Apple used this model number for three machines. The EMC number printed on the bottom case tells them apart.

| Year | EMC | Identifier | Wi-Fi | Vulkan driver |
|---|---|---|---|---|
| Late 2013 | 2678 | MacBookPro11,1 | BCM4360, `wl` from `broadcom-sta-dkms` | hasvk, Haswell support incomplete |
| Mid 2014 | 2875 | MacBookPro11,1 | BCM4360, same driver | hasvk, Haswell support incomplete |
| Early 2015 | 2835 | MacBookPro12,1 | BCM43602, `brcmfmac` in the kernel | hasvk, Broadwell |

The model list comes from [EveryMac](https://everymac.com/ultimate-mac-lookup/?identify=A1502). The Wi-Fi and graphics columns are expected from chip documentation and need checking on the machine with `lspci -nn`. None has a T2 chip.

- On 2027-01-01 `broadcom-sta-dkms` 6.30.223.271-29ubuntu1 compiled against kernel 7.0.0-56 in a container. It has not been tried with the card. The module is proprietary and [its license](https://packages.ubuntu.com/resolute/broadcom-sta-dkms) needs review before publishing an image that includes it.
- GPUI needs Vulkan. Mesa 26.2.4 in Ubuntu ships `hasvk` for these graphics chips and [reports incomplete Haswell support](https://bugs.launchpad.net/bugs/2038313). This is the main risk for the 2013 and 2014 models. Software Vulkan is the fallback and would be slow on two cores.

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
