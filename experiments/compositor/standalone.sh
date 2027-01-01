#!/usr/bin/env bash
# Single-seat lab for a local, unprivileged VT. Use a private session bus.
set -eu
cd "$(dirname "$0")"
if [ "$(id -u)" = 0 ] || [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
    echo "Use a local console without a host desktop as a regular user." >&2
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
export LUMA_DIRECT=1 LUMA_SCALE="${LUMA_SCALE:-auto}" LUMA_KEYBOARD="${LUMA_KEYBOARD:-pc}"
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=Luma WGPU_BACKEND=vulkan
# Only pass the display to D-Bus services in a dedicated lab bus.
if [ "${LUMA_PRIVATE_BUS:-0}" = 1 ]; then
    dbus-update-activation-environment XDG_RUNTIME_DIR WAYLAND_DISPLAY XDG_SESSION_TYPE XDG_CURRENT_DESKTOP
fi
output=$(target/release/luma-compositor --probe-output)
read -r LUMA_RENDER_NODE LUMA_MODE <<<"$output"
export LUMA_RENDER_NODE LUMA_MODE
. ./wallpaper.sh
luma_prepare_wallpaper "$rt" "$LUMA_MODE"
echo "Runtime $rt"
if [ "$#" -eq 0 ]; then set -- --on-demand; fi
exec bash ./session.sh "$@"
