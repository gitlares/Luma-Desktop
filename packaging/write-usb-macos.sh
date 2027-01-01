#!/bin/bash
# Erase one USB drive on macOS and copy the image contents to it. No administrator
# password needed, because UEFI starts directly from a FAT32 volume.
# Usage: write-usb-macos.sh diskN "exact media name" size-in-bytes image.iso
set -euo pipefail
disk=${1:?} name=${2:?} bytes=${3:?} image=${4:?}
[[ $disk =~ ^disk[0-9]+$ ]] || { echo "Expected a whole disk such as disk4" >&2; exit 1; }
info=$(diskutil info -plist "$disk")
field() { plutil -extract "$1" raw -o - - <<<"$info"; }
# Disk numbers change between connections. Match what the owner approved.
[[ $(field MediaName) == "$name" && $(field Size) == "$bytes" && $(field BusProtocol) == USB &&
   $(field Internal) == false && $(field WholeDisk) == true ]] ||
    { echo "$disk is not the approved drive. Nothing was written." >&2; exit 1; }
tar -tf "$image" casper/filesystem.squashfs EFI/BOOT/BOOTX64.EFI >/dev/null
# On the first start casper turns the free space into a partition that keeps changes.
size=$(( $(stat -f %z "$image") / 1000000 + 500 ))
diskutil partitionDisk "$disk" GPT FAT32 LUMA "${size}m" "Free Space" - R
target=$(diskutil info -plist "${disk}s2" | plutil -extract MountPoint raw -o - -)
[[ $target == /Volumes/LUMA* ]]
export COPYFILE_DISABLE=1
mdutil -i off "$target" >/dev/null 2>&1 || :
# macOS does not mount hybrid images, but its tar reads them.
time tar -xf "$image" -C "$target" --no-same-owner --no-same-permissions
sync
diskutil unmount "${disk}s2"
diskutil mount "${disk}s2"
echo "Comparing with the image"
(cd "$target" && md5sum -c --quiet md5sum.txt) || { echo "Verification failed" >&2; exit 1; }
diskutil eject "$disk"
echo "Ready"
