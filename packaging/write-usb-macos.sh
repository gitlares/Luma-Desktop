#!/bin/bash
# Erase one USB drive or SD card on macOS and copy the image contents to it. No administrator
# password needed, because UEFI starts directly from a FAT32 volume.
# Usage: write-usb-macos.sh diskN "exact media name" size-in-bytes image.iso [PRODUCT:DISK_MODEL:BYTES]
# The last argument adds a first start that ERASES that internal disk while trying to
# recover it. See luma-rescue-disk.
# LUMA_SETUP=folder adds a private account and SSH access to this drive only. The folder holds
# user, password-hash, authorized_keys and, to also accept the password, an empty ssh-password.
set -euo pipefail
disk=${1:?} name=${2:?} bytes=${3:?} image=${4:?} rescue=${5:-}
[[ $disk =~ ^disk[0-9]+$ ]] || { echo "Expected a whole disk such as disk4" >&2; exit 1; }
info=$(diskutil info -plist "$disk")
field() { plutil -extract "$1" raw -o - - <<<"$info"; }
# Disk numbers change between connections. Match what the owner approved.
# macOS calls its own card reader internal, so rely on the bus and on removable media.
bus=$(field BusProtocol)
[[ $(field MediaName) == "$name" && $(field Size) == "$bytes" && $(field WholeDisk) == true &&
   $(field RemovableMedia) == true && ($bus == USB || $bus == "Secure Digital") ]] ||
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
tar -xf "$image" -C "$target" --exclude casper/filesystem.squashfs --no-same-owner --no-same-permissions
# tar writes 10 KB at a time, which cheap drives slow down to under 1 MB/s.
time tar -xOf "$image" casper/filesystem.squashfs | dd of="$target/casper/filesystem.squashfs" obs=4m
diskutil unmount "${disk}s2"
diskutil mount "${disk}s2"
echo "Comparing with the image"
(cd "$target" && md5sum -c --quiet md5sum.txt) || { echo "Verification failed" >&2; exit 1; }
if [ -n "$rescue" ]; then
    [[ $rescue =~ ^[A-Za-z0-9,]+:[A-Za-z0-9_-]+:[0-9]+$ ]]
    cat >> "$target/boot/grub/grub.cfg" <<EOF
menuentry "Erase and recover the internal disk" --id rescue {
    linux /casper/vmlinuz boot=casper ignore_uuid toram nopersistent noprompt quiet fsck.mode=skip systemd.unit=luma-rescue.target systemd.gpt_auto=0 systemd.swap=0 libata.force=noncq luma.rescue=$rescue ---
    initrd /casper/initrd
}
if [ ! -f /luma-reports/rescue-done ]; then set default=rescue; fi
EOF
    sync
fi
if [ -n "${LUMA_SETUP:-}" ]; then
    user=$(<"$LUMA_SETUP/user")
    [[ $user =~ ^[a-z][a-z0-9_-]*$ ]]
    mkdir "$target/luma-setup"
    for file in password-hash authorized_keys ssh-password; do
        if [ -f "$LUMA_SETUP/$file" ]; then cp "$LUMA_SETUP/$file" "$target/luma-setup/"; fi
    done
    # The quirk skips the write protection switch, which Apple's card reader can misreport.
    sed -i '' "s/ ---\$/ username=$user userfullname=$user usb-storage.quirks=05ac:8406:w ---/" "$target/boot/grub/grub.cfg"
    grep -q " username=$user " "$target/boot/grub/grub.cfg"
    sync
fi
diskutil eject "$disk"
echo "Ready"
