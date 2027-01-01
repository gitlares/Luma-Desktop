#!/bin/sh
# New virtual seat, private runtime directory, no physical display or host keyboard.
set -eu
cd "$(dirname "$0")"
base=$PWD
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
unset DISPLAY SWAYSOCK
export LUMA_WALLPAPER="$run/wall.png" WGPU_BACKEND=vulkan
rsvg-convert -w 1920 -h 1200 ../extensions/wallpaper.svg -o "$LUMA_WALLPAPER"
echo "Runtime $run"
export COMP="$base/target/release/luma-compositor" SHELL_BIN="$base/../gpui/target/release/luma-gpui"
exec dbus-run-session -- sh -eu -c '
    "$COMP" & server=$!
    trap "kill $server 2>/dev/null || true" EXIT
    for try in $(seq 1 100); do
       [ -S "$LUMA_CONTROL" ] && [ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ] && break
       sleep .05
    done
    kill -0 "$server"
    "$SHELL_BIN" "$@"
' sh "$@"
