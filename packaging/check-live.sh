#!/bin/sh
# Verify a finished image and its installer without mounting any host disk.
set -eu
cd "$(dirname "$0")/.."
[ "$#" = 1 ] || { echo "Usage: $0 packaging/out/luma-VERSION-amd64.iso" >&2; exit 2; }
image=$(basename "$1")
case "$image" in luma-*-amd64.iso) ;; *) exit 2 ;; esac
(cd "$(dirname "$1")" && shasum -a 256 -c "$image.sha256")
docker run --rm --network none -v "$(cd "$(dirname "$1")" && pwd):/out:ro" -e IMAGE="$image" luma-image bash -ec '
  xorriso -osirrox on -indev "/out/$IMAGE" -extract /boot/grub/grub.cfg /tmp/menu -extract /casper/filesystem.squashfs /tmp/live.squashfs 2>/tmp/iso.log
  grep -A1 "^menuentry \"Try Luma\"" /tmp/menu | grep -w nopersistent
  grep -A1 "^menuentry \"Install Luma\"" /tmp/menu | grep -w luma.install=1
  grep -q "^set default=0" /tmp/menu
  read_file() { unsquashfs -cat /tmp/live.squashfs "$1"; }
  read_file etc/apt/sources.list.d/luma.sources | grep /apt-stable/
  read_file etc/calamares/modules/partition.conf | grep "luksGeneration: luks2"
  read_file etc/calamares/settings.conf | grep "partition, users, summary"
  read_file etc/calamares/modules/packages.conf | grep "remove:.*luma-installer"
  read_file usr/bin/luma-live-install | grep /usr/bin/luma-install
  read_file var/lib/dpkg/status >/tmp/status
  sed -n "/^Package: /h; /^Status: install ok installed$/{g;p;}" /tmp/status >/tmp/installed
  for pkg in calamares cryptsetup-initramfs btrfs-progs xfsprogs lvm2 ubuntu-drivers-common luma-os luma-desktop luma-installer; do
    grep -qx "Package: $pkg" /tmp/installed || { echo "Missing $pkg"; exit 1; }
  done
  if grep -qxE "Package: (ptyxis|broadcom-sta-dkms|brave-origin)" /tmp/installed; then exit 1; fi
  echo "PASS live filesystem and menu"'
