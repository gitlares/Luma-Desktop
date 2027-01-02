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
base=${XDG_RUNTIME_DIR:-}
rt=$(mktemp -d "${base:-/tmp}/luma.XXXXXXXX")
WAYLAND_DISPLAY=wayland-luma
# AppArmor lets confined apps such as Firefox connect only to wayland-N in the
# user's runtime directory. Take the first number that no live compositor holds.
if [ -n "$base" ]; then
    for ((n=1; n<=32; n++)); do
        if flock -n "$base/wayland-$n.lock" true; then
            WAYLAND_DISPLAY=wayland-$n
            export LUMA_SOCKET="$base/$WAYLAND_DISPLAY"
            ln -s "$LUMA_SOCKET" "$rt/$WAYLAND_DISPLAY"
            break
        fi
    done
    # Terminals ask the user's service manager to start a shell, and the private
    # directory hides it.
    ln -s "$base/systemd" "$rt/systemd"
fi
# Sound servers keep their sockets in the user's runtime directory, not in the private one.
if [ -n "$base" ]; then
    export PIPEWIRE_RUNTIME_DIR="${PIPEWIRE_RUNTIME_DIR:-$base}" PULSE_RUNTIME_PATH="${PULSE_RUNTIME_PATH:-$base/pulse}"
fi
if [ -n "$base" ] && [ "${1:-}" != --greeter ]; then
    export LUMA_PDF_SOCKET="$base/luma-pdf.sock"
fi
export XDG_RUNTIME_DIR="$rt" WAYLAND_DISPLAY LUMA_CONTROL="$rt/luma-control"
export LUMA_DIRECT=1 LUMA_SCALE="${LUMA_SCALE:-auto}" LUMA_KEYBOARD="${LUMA_KEYBOARD:-pc}"
. ./keyboard.sh
luma_keyboard /etc/default/keyboard /etc/vconsole.conf
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=Luma WGPU_BACKEND=vulkan
# Only pass the display to D-Bus services in a dedicated lab bus.
if [ "${LUMA_PRIVATE_BUS:-0}" = 1 ]; then
    dbus-update-activation-environment XDG_RUNTIME_DIR WAYLAND_DISPLAY XDG_SESSION_TYPE XDG_CURRENT_DESKTOP
fi
output=$(target/release/luma-compositor --probe-output)
read -r LUMA_RENDER_NODE size <<<"$output"
export LUMA_RENDER_NODE
. ./wallpaper.sh
# The login screen draws the wallpaper itself.
if [ "${1:-}" = --greeter ]; then export LUMA_WALLPAPER_MODE=gpui LUMA_WALLPAPER_NAME=default; fi
luma_prepare_wallpaper "$rt" "$size"
echo "Runtime $rt"
if [ "${1:-}" = --greeter ]; then exec bash ./greeter.sh; fi
if [ "$#" -eq 0 ]; then set -- --on-demand; fi
exec bash ./session.sh "$@"
