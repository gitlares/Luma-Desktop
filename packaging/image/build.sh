#!/bin/bash
# Runs in the image container. Needs CAP_SYS_ADMIN to mount proc inside the new system.
# Downloads and the base system stay in /work, so later builds only redo the Luma layer.
set -euo pipefail
src=/src/packaging out=/src/packaging/out root=/work/root iso=/work/iso
locale=${LUMA_LOCALE:-en_US.UTF-8}
version=${LUMA_VERSION:?}
mirror=http://archive.ubuntu.com/ubuntu
security=http://security.ubuntu.com/ubuntu
say() { printf '%(%H:%M:%S)T %s\n' -1 "$*"; }

base=(systemd-sysv systemd-resolved systemd-timesyncd dbus udev kmod sudo locales tzdata ca-certificates
    linux-generic initramfs-tools casper network-manager wpasupplicant iproute2 less nano pciutils usbutils
    keyboard-configuration console-setup xkb-data polkitd
    grub-efi-amd64-signed shim-signed efibootmgr dosfstools
    greetd tuigreet fonts-inter imagemagick librsvg2-bin libglib2.0-bin adwaita-icon-theme
    libgl1-mesa-dri libegl1 libgles2 libvulkan1 mesa-vulkan-drivers
    linux-headers-generic
    calamares qt6-wayland qt6-svg-plugins squashfs-tools)
key=$(printf '%s ' "${base[@]}" | sha256sum | cut -c1-12)
if [ ! -f "/work/base-$key.tar" ]; then
    say "Base system"
    rm -f /work/base-*.tar
    mmdebstrap --mode=root --arch=amd64 --variant=apt --components=main,restricted,universe,multiverse \
        --include="$(IFS=,; echo "${base[*]}")" --aptopt='APT::Install-Recommends "false"' \
        --dpkgopt='path-exclude=/usr/share/man/*' \
        resolute "/work/base.tmp.tar" "deb $mirror resolute main restricted universe multiverse" \
        "deb $mirror resolute-updates main restricted universe multiverse" \
        "deb $security resolute-security main restricted universe multiverse"
    mv /work/base.tmp.tar "/work/base-$key.tar"
fi

say "Luma layer"
umount -R "$root"/{proc,sys,dev} 2>/dev/null || :
rm -rf --one-file-system "$root" "$iso"
mkdir -p "$root" "$iso"/{casper,.disk,boot/grub,EFI/BOOT}
tar -C "$root" -xf "/work/base-$key.tar" --numeric-owner --xattrs --xattrs-include='*'
mount -t proc proc "$root/proc"; mount -t sysfs sys "$root/sys"; mount --rbind /dev "$root/dev"
trap 'umount -R -l "$root"/{proc,sys,dev} 2>/dev/null || :' EXIT
cp "$out"/repo/*.deb "$root/tmp/"
chr() { chroot "$root" env DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8 PATH=/usr/sbin:/usr/bin:/sbin:/bin "$@"; }
printf '#!/bin/sh\nexit 101\n' > "$root/usr/sbin/policy-rc.d"; chmod +x "$root/usr/sbin/policy-rc.d"
# The live user and host name come from casper.
sed -i -e 's/USERNAME=.*/USERNAME="luma"/' -e 's/USERFULLNAME=.*/USERFULLNAME="Luma"/' \
    -e 's/HOST=.*/HOST="luma"/' -e 's/BUILD_SYSTEM=.*/BUILD_SYSTEM="Ubuntu"/' "$root/etc/casper.conf"
# Without a flavour, casper replaces both names.
echo 'export FLAVOUR="Luma"' >> "$root/etc/casper.conf"
rm -f "$root/etc/resolv.conf"; cp /etc/resolv.conf "$root/etc/resolv.conf"
chr apt-get update -qq
# Private images only. Before the Luma packages, whose repository may not answer yet.
# Review the vendor's terms before distributing an image with it.
if [ "${LUMA_BROWSER:-}" = brave-origin ]; then
    say "Brave Origin"
    brave=https://brave-browser-apt-release.s3.brave.com
    fetch() { chr /usr/lib/apt/apt-helper download-file "$brave/$1" "$2" && chmod 644 "$root$2"; }
    fetch brave-browser-archive-keyring.gpg /usr/share/keyrings/brave-browser-archive-keyring.gpg
    fetch brave-browser.sources /etc/apt/sources.list.d/brave-browser-release.sources
    chr apt-get update -qq
    chr apt-get install -y -qq --no-install-recommends brave-origin
    ls "$root/etc/apt/sources.list.d"
    # Fails here when the package added the same repository with another key.
    chr apt-get update -qq
    mkdir -p "$root/etc/xdg" "$root/etc/skel/.config/luma"
    printf '[Default Applications]\n' > "$root/etc/xdg/mimeapps.list"
    for type in text/html application/xhtml+xml x-scheme-handler/http x-scheme-handler/https; do
        echo "$type=brave-origin.desktop" >> "$root/etc/xdg/mimeapps.list"
    done
    echo brave-origin > "$root/etc/skel/.config/luma/dock-pins"
fi
chr sh -c 'apt-get install -y -qq --no-install-recommends zstd \
    cryptsetup cryptsetup-initramfs lvm2 btrfs-progs xfsprogs ubuntu-drivers-common \
    rsync tmux curl plymouth plymouth-label openssh-server ssh-import-id hdparm pipewire-audio alsa-utils bluez upower libspa-0.2-bluetooth smartmontools nvme-cli gdisk parted hfsprogs apfsprogs libfsapfs-utils gddrescue testdisk /tmp/*.deb'
# Let luma-update return to this version after the first update.
install -d "$root/var/lib/luma/packages/current"
mv "$root"/tmp/luma-desktop_*.deb "$root"/tmp/luma-os_*.deb "$root/var/lib/luma/packages/current"
rm "$root"/tmp/*.deb
sed -i "s/^# *\(${locale} \)/\1/; s/^# *\(en_US.UTF-8 \)/\1/" "$root/etc/locale.gen"
chr locale-gen; chr update-locale LANG="$locale"
sed -i "s/^XKBLAYOUT=.*/XKBLAYOUT=\"${LUMA_KEYBOARD_LAYOUT:-us}\"/" "$root/etc/default/keyboard"
# Luma Installer runs the same program with the session environment it needs.
rm -f "$root/usr/share/applications/calamares.desktop"
echo luma > "$root/etc/hostname"
mkdir -p "$root/etc/netplan"
printf 'network:\n  version: 2\n  renderer: NetworkManager\n' > "$root/etc/netplan/01-network-manager.yaml"
chmod 600 "$root/etc/netplan/01-network-manager.yaml"
printf 'GRUB_DEFAULT=0\nGRUB_TIMEOUT_STYLE=hidden\nGRUB_TIMEOUT=2\nGRUB_DISTRIBUTOR=Luma\nGRUB_CMDLINE_LINUX_DEFAULT="quiet splash vt.global_cursor_default=0"\n' > "$root/etc/default/grub"
# Remote help is off until someone runs: sudo systemctl enable --now ssh
chr systemctl disable ssh.service ssh.socket
rm -f "$root"/etc/ssh/ssh_host_*
mkdir -p "$root/etc/ssh/sshd_config.d"
echo 'PasswordAuthentication no' > "$root/etc/ssh/sshd_config.d/10-luma.conf"
# Each computer makes its own host keys. sshd checks them before it starts.
mkdir -p "$root/etc/systemd/system/ssh.service.d"
printf '[Service]\nExecStartPre=\nExecStartPre=/usr/bin/ssh-keygen -A\nExecStartPre=/usr/sbin/sshd -t\n' \
    > "$root/etc/systemd/system/ssh.service.d/luma.conf"
# The start screen picks its own image size. Plymouth doubling it would make the mark jump
# when the graphics driver reports a retina display.
printf '[Daemon]\nDeviceScale=1\n' > "$root/etc/plymouth/plymouthd.conf"
chr systemctl enable greetd NetworkManager systemd-resolved
chr systemctl set-default graphical.target
chr update-initramfs -u -k all
chr apt-get clean
rm -rf "$root"/var/lib/apt/lists/* "$root/usr/sbin/policy-rc.d" "$root"/var/log/*.log
: > "$root/etc/machine-id"
ln -sfn ../run/systemd/resolve/stub-resolv.conf "$root/etc/resolv.conf"
umount -R -l "$root"/{proc,sys,dev}; trap - EXIT
chroot "$root" dpkg-query -W > "$out/luma.manifest"

say "Image"
mv "$root"/boot/initrd.img-* "$iso/casper/initrd"
cp "$root"/boot/vmlinuz-* "$iso/casper/vmlinuz"
rm -f "$root"/boot/initrd.img*
mksquashfs "$root" "$iso/casper/filesystem.squashfs" -noappend -quiet -no-progress -comp zstd -Xcompression-level "${LUMA_ZSTD:-15}"
du -sx --block-size=1 "$root" | cut -f1 > "$iso/casper/filesystem.size"
echo "Luma $version amd64" > "$iso/.disk/info"
cat > "$iso/boot/grub/grub.cfg" <<EOF
# Choose an action before starting the nonpersistent live session.
set timeout_style=menu
set timeout=10
set default=0
set gfxmode=auto
set gfxpayload=keep
if loadfont /boot/grub/luma.pf2; then
    terminal_output gfxterm
    background_image /boot/grub/luma.png
    clear
fi
menuentry "Try Luma" {
    linux /casper/vmlinuz boot=casper ignore_uuid nopersistent noprompt systemd.gpt_auto=0 systemd.swap=0 noswap quiet splash vt.global_cursor_default=0 ${LUMA_CMDLINE:-} ---
    initrd /casper/initrd
}
menuentry "Install Luma" {
    linux /casper/vmlinuz boot=casper ignore_uuid nopersistent noprompt systemd.gpt_auto=0 systemd.swap=0 noswap luma.install=1 quiet splash vt.global_cursor_default=0 ${LUMA_CMDLINE:-} ---
    initrd /casper/initrd
}
menuentry "Try Luma (show startup messages)" {
    linux /casper/vmlinuz boot=casper ignore_uuid nopersistent noprompt systemd.gpt_auto=0 systemd.swap=0 noswap  ${LUMA_CMDLINE:-} ---
    initrd /casper/initrd
}
menuentry "Luma portable (save changes on USB)" {
    linux /casper/vmlinuz boot=casper ignore_uuid persistent noprompt systemd.gpt_auto=0 systemd.swap=0 noswap toram quiet splash ${LUMA_CMDLINE:-} ---
    initrd /casper/initrd
}
menuentry "Automatic check" {
    linux /casper/vmlinuz boot=casper ignore_uuid nopersistent noprompt quiet fsck.mode=skip systemd.unit=luma-check.target systemd.gpt_auto=0 systemd.swap=0 ---
    initrd /casper/initrd
}
menuentry "Console and disk tools" {
    linux /casper/vmlinuz boot=casper ignore_uuid nopersistent noprompt fsck.mode=skip systemd.unit=multi-user.target systemd.gpt_auto=0 systemd.swap=0 ${LUMA_CMDLINE:-} ---
    initrd /casper/initrd
}
EOF
cp "$root/usr/share/luma/boot.png" "$iso/boot/grub/luma.png"
# Large enough for a retina display.
chroot "$root" grub-mkfont -s 28 -o /tmp/luma.pf2 /usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf
mv "$root/tmp/luma.pf2" "$iso/boot/grub/luma.pf2"
efi=$root/usr/lib
cp -L "$efi/shim/shimx64.efi.signed" "$iso/EFI/BOOT/BOOTX64.EFI" 2>/dev/null ||
    cp -L "$efi/shim/shimx64.efi.signed.latest" "$iso/EFI/BOOT/BOOTX64.EFI"
cp "$efi/grub/x86_64-efi-signed/gcdx64.efi.signed" "$iso/EFI/BOOT/grubx64.efi"
cp "$efi/shim/mmx64.efi" "$iso/EFI/BOOT/mmx64.efi"
rm -f /work/efi.img; truncate -s 8M /work/efi.img; mkfs.vfat -n LUMA-EFI /work/efi.img >/dev/null
mcopy -s -i /work/efi.img "$iso/EFI" ::/
(cd "$iso" && find . -type f ! -name md5sum.txt -print0 | sort -z | xargs -0 md5sum > md5sum.txt)
xorriso -as mkisofs -quiet -r -V LUMA -iso-level 3 -J -joliet-long -partition_offset 16 \
    -append_partition 2 C12A7328-F81F-11D2-BA4B-00A0C93EC93B /work/efi.img -appended_part_as_gpt \
    -e '--interval:appended_partition_2:all::' -no-emul-boot -o "$out/luma.iso.tmp" "$iso"
mv "$out/luma.iso.tmp" "$out/luma-$version-amd64.iso"
(cd "$out" && sha256sum "luma-$version-amd64.iso" > "luma-$version-amd64.iso.sha256")
say "Done"; ls -lh "$out"
