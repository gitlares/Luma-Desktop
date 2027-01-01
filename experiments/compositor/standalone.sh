#!/usr/bin/env bash
# Single-seat lab for a local, unprivileged VT. Use a private session bus.
set -eu
cd "$(dirname "$0")"
if [ "$(id -u)" = 0 ] || [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
    echo "Se necesita una consola local sin escritorio anfitrión y sin root." >&2
    exit 1
fi
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    export LUMA_PRIVATE_BUS=1
    exec dbus-run-session -- ./standalone.sh "$@"
fi
test -x target/release/luma-compositor
test -x ../gpui/target/release/luma-gpui
unset LUMA_PREVIEW SWAYSOCK
umask 077
rt=$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/luma.XXXXXXXX")
export XDG_RUNTIME_DIR="$rt" WAYLAND_DISPLAY=wayland-luma LUMA_CONTROL="$rt/luma-control"
export LUMA_DIRECT=1 LUMA_MODE=1920x1080 LUMA_SCALE="${LUMA_SCALE:-1}" LUMA_KEYBOARD="${LUMA_KEYBOARD:-pc}"
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=Luma WGPU_BACKEND=vulkan
# Only pass the display to D-Bus services in a dedicated lab bus.
if [ "${LUMA_PRIVATE_BUS:-0}" = 1 ]; then
    dbus-update-activation-environment XDG_RUNTIME_DIR WAYLAND_DISPLAY XDG_SESSION_TYPE XDG_CURRENT_DESKTOP
fi
export LUMA_WALLPAPER="$rt/wall.png"
cleanup() {
    trap - EXIT INT TERM HUP
    if [ -n "${shellpid:-}" ]; then kill "$shellpid" 2>/dev/null || :; fi
    if [ -n "${server:-}" ]; then kill "$server" 2>/dev/null || :; fi
    wait || :
    rm -f "$rt"/{wall.png,wall.rgba,wayland-luma,wayland-luma.lock,luma-control}
    rmdir "$rt" 2>/dev/null || :
}
trap cleanup EXIT
trap 'exit 0' INT TERM HUP
GIO_USE_VFS=local rsvg-convert -w 1920 -h 1080 ../extensions/wallpaper.svg -o "$LUMA_WALLPAPER"
# Use the native texture when the local image converter is already available.
# Keep the GPUI path for machines without this utility.
unset LUMA_BACKGROUND_RGBA
if [ "${LUMA_WALLPAPER_MODE:-auto}" != gpui ] && command -v magick >/dev/null &&
   magick "$LUMA_WALLPAPER" -depth 8 "rgba:$rt/wall.rgba" &&
   [ "$(wc -c <"$rt/wall.rgba")" -eq 8294400 ]; then
    export LUMA_BACKGROUND_RGBA="$rt/wall.rgba"
    unset LUMA_WALLPAPER
fi
echo "Runtime $rt"
target/release/luma-compositor & server=$!
for ((i=0; i<200; i++)); do
    kill -0 "$server" || exit 1
    [ -S "$rt/luma-control" ] && break
    sleep .05
done
test -S "$rt/luma-control"
../gpui/target/release/luma-gpui "$@" & shellpid=$!
echo "Luma PIDs $server $shellpid"
wait -n "$server" "$shellpid"
