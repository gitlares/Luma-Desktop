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
source=$(mktemp -d)
trap 'hdiutil detach -quiet "$source" || :; rmdir "$source" || :' EXIT
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$source" "$image"
diskutil eraseDisk FAT32 LUMA GPT "$disk"
target=$(diskutil info -plist "${disk}s2" | plutil -extract MountPoint raw -o - -)
[[ $target == /Volumes/LUMA* ]]
export COPYFILE_DISABLE=1
mdutil -i off "$target" >/dev/null 2>&1 || :
time cp -RX "$source/" "$target/"
sync
diskutil unmount "${disk}s2"
diskutil mount "${disk}s2"
echo "Comparing with the image"
(cd "$target" && md5sum -c --quiet md5sum.txt 2>/dev/null) || { echo "Verification failed" >&2; exit 1; }
diskutil eject "$disk"
echo "Ready"
