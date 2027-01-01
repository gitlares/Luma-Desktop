#!/bin/sh
# Start only in a private headless seat. No changes to the current desktop.
set -eu
cd "$(dirname "$0")"
base=$PWD
for program in sway swaymsg swaybg rsvg-convert dbus-run-session; do
    command -v "$program" >/dev/null || { echo "Missing $program" >&2; exit 1; }
done
test -x target/debug/luma-gpui || { echo "Compila luma-gpui primero" >&2; exit 1; }
lab=$(mktemp -d)
cleanup() {
    # Wait for temporary portal and GVfs mounts to leave the private directory.
    for attempt in 1 2 3 4 5; do
        if ! grep -Fq " $lab/" /proc/self/mountinfo; then
            rm -rf --one-file-system -- "$lab"
            return
        fi
        sleep 1
    done
    printf 'Temporary directory still mounted: %s\n' "$lab" >&2
}
trap cleanup EXIT
rsvg-convert -w 1728 -h 1080 ../extensions/wallpaper.svg -o "$lab/wall.png"
cp sway.conf "$lab/"
export XDG_RUNTIME_DIR="$lab" XDG_CONFIG_HOME="$lab/config" XDG_DATA_HOME="$lab/data" XDG_CACHE_HOME="$lab/cache"
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=gles2
export WLR_RENDER_DRM_DEVICE="${WLR_RENDER_DRM_DEVICE:-/dev/dri/renderD128}"
export GSETTINGS_BACKEND=memory WGPU_BACKEND=vulkan
unset SWAYSOCK DISPLAY WAYLAND_DISPLAY
cd "$lab"
export LUMA_BINARY="$base/target/debug/luma-gpui"
echo 'exec "$LUMA_BINARY"' >> sway.conf
printf 'XDG_RUNTIME_DIR=%s\n' "$lab"
dbus-run-session -- sway -c "$lab/sway.conf"
