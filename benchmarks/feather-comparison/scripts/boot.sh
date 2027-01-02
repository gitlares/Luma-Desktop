#!/bin/bash
# Executed as the experiment user on a dedicated VT, never as root.
set -eu
test "$UID" -gt 0
tag=$1
out=$PWD/runs/$tag
umask 077
export HOME="$out/home" XDG_RUNTIME_DIR="$out/run"
export XDG_CONFIG_HOME="$HOME/.config" XDG_CACHE_HOME="$HOME/.cache" XDG_DATA_HOME="$HOME/.local/share" XDG_STATE_HOME="$HOME/.local/state"
export XDG_CONFIG_DIRS="$HOME/config" GSETTINGS_BACKEND=memory SHELL=/bin/bash LANG=C.UTF-8
export LIBSEAT_BACKEND=logind VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json WGPU_BACKEND=vulkan
export LD_LIBRARY_PATH="$PWD/../../hdmi/lib" PATH="$PWD/feather/target/release:$PWD/luma/experiments/gpui/target/release:/usr/bin:/bin"
export LUMA_LANGUAGE=en LUMA_WALLPAPER_NAME=default LUMA_SCALE=$2 FEATHER_SCALE=$2
unset DISPLAY WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS SSH_AUTH_SOCK
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME/feather-de" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_CONFIG_DIRS" "$XDG_STATE_HOME"
echo "$XDG_SESSION_ID" >"$out/session"
cat /proc/self/cgroup >"$out/group.tmp"
mv "$out/group.tmp" "$out/group"
printf 'first_run_completed=true\nshow_about=false\nscale=%s\ndisplay=HDMI-A-1;1920;1080;74973\nwallpaper_image=file:%s\n' "$2" "$(printf %s "$PWD/wall.png"|od -An -tx1 |tr -d ' \n')" >"$XDG_CONFIG_HOME/feather-de/settings.conf"
for n in {1..100};do [ "$(cat /sys/class/tty/tty0/active)" = tty8 ] && break;sleep .1;done
test "$(cat /sys/class/tty/tty0/active)" = tty8
ulimit -c 0
ulimit -f 65536
cut -d' ' -f1 /proc/uptime >"$out/started"
exec >"$out/log" 2>&1
if [[ "$tag" = llens* ]]; then export LUMA_EFFECTS_LAB=1; fi
if [[ "$tag" = leoff* ]]; then export LUMA_EFFECTS=off; fi
case "$tag" in
 l*) exec luma/experiments/compositor/standalone.sh --on-demand;;
 f*) export XDG_CURRENT_DESKTOP=Feather
     exec dbus-run-session -- feather-de --drm --standalone;;
esac
