#!/bin/sh
# New virtual seat, private runtime directory, no physical display or host keyboard.
set -eu
cd "$(dirname "$0")"
test -x target/release/luma-compositor
test -x ../gpui/target/release/luma-gpui
run=$(mktemp -d)
chmod 700 "$run"
export XDG_RUNTIME_DIR="$run" XDG_CONFIG_HOME="$run/config" XDG_CACHE_HOME="$run/cache" XDG_DATA_HOME="$run/data"
export GSETTINGS_BACKEND=memory LUMA_CONTROL="$run/luma-control" WAYLAND_DISPLAY=wayland-luma
mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_DATA_HOME"
if [ -n "${LUMA_FONT_DIR:-}" ]; then
    ln -s "$(realpath "$LUMA_FONT_DIR")" "$XDG_DATA_HOME/fonts"
fi
unset DISPLAY SWAYSOCK LUMA_DIRECT WAYLAND_SOCKET
export WGPU_BACKEND=vulkan
. ./wallpaper.sh
luma_prepare_wallpaper "$run" "${LUMA_MODE:-1280x800}"
echo "Runtime $run"
export LUMA_PRIVATE_BUS=1
exec dbus-run-session -- bash ./session.sh "$@"
