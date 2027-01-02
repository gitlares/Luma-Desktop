#!/bin/bash
# Deliberately omit hostnames, user paths, credentials, network and monitor identifiers.
set -eu
grep ^PRETTY_NAME /etc/os-release
uname -srmo
ldd --version|head -1
rustc -Vv
cargo -V
grep -m1 '^model name' /proc/cpuinfo
cat /sys/devices/system/cpu/online
grep '^MemTotal:' /proc/meminfo
cat /sys/devices/system/cpu/cpu0/cpufreq/{scaling_governor,energy_performance_preference}
for f in /sys/class/drm/card1-*/status;do printf '%s ' "$f";cat "$f";done
sort -u /sys/class/drm/card1-HDMI-A-1/modes
grep -E 'DRIVER|PCI_ID' /sys/class/drm/card1/device/uevent
for f in /sys/class/drm/card1/device/{mem_info_vram_total,mem_info_gtt_total,hwmon/hwmon*/{freq1_label,freq2_label,power1_label}};do
    printf '%s ' "$f"
    cat "$f"
done
dpkg-query -W mesa-vulkan-drivers libgl1-mesa-dri libegl-mesa0 libdrm2 libinput10 libpipewire-0.3-0t64 libwayland-client0 libgtk-4-1 libqt6gui6t64 2>/dev/null || :
for b in dev/*.deb;do dpkg-deb --show "$b";done
fc-match -f "%{file}\\n" "DejaVu Sans Mono"
sha256sum /usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf luma/experiments/extensions/plugins/*/*.wasm luma/experiments/extensions/wallpaper.svg feather/Cargo.lock luma/experiments/{compositor,gpui}/Cargo.lock luma/apps/terminal/Cargo.lock microbench/*/Cargo.lock
git -C feather status --short --untracked-files=no
