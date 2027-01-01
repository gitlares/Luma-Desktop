#!/usr/bin/env bash
# Measure isolated virtual variants without changing the physical session.
set -eu
cd "$(dirname "$0")"
base=$PWD
tmp=$(mktemp -d)
export XDG_RUNTIME_DIR="$tmp"
export HOME=$XDG_RUNTIME_DIR GSETTINGS_BACKEND=memory GIO_USE_VFS=local
export XDG_CONFIG_HOME="$HOME/config" XDG_CACHE_HOME="$HOME/cache" XDG_DATA_HOME="$HOME/data"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_DATA_HOME"
if [ -n "${LUMA_FONT_DIR:-}" ]; then ln -s "$LUMA_FONT_DIR" "$XDG_DATA_HOME/fonts"; fi
export WAYLAND_DISPLAY=wayland-luma LUMA_CONTROL="$XDG_RUNTIME_DIR/luma-control"
export LUMA_MODE=1920x1080 LUMA_SCALE=1 LUMA_KEYBOARD=pc WGPU_BACKEND=vulkan
unset LUMA_BACKGROUND_RGBA DISPLAY SWAYSOCK LUMA_DIRECT LUMA_PREVIEW LUMA_WALLPAPER
trap 'rm -rf --one-file-system -- "${tmp:?}"' EXIT
rsvg-convert -w 1920 -h 1080 ../extensions/wallpaper.svg -o "$HOME/wall.png"
variants=(bare background notes notes background bare background bare notes)
if [ "${1:-}" = "--compare" ]; then
    magick "$HOME/wall.png" -depth 8 "rgba:$HOME/wall.rgba"
    variants=(notes texture texture notes notes texture)
fi
for config in "${variants[@]}"; do
    dbus-run-session -- bash -ec '
        if [[ "$1" = texture ]]; then export LUMA_BACKGROUND_RGBA="$HOME/wall.rgba"; fi
        target/release/luma-compositor & c=$!
        trap "kill $c 2>/dev/null || true; wait || true" EXIT
        sleep .4
        kill -0 "$c"
        args=(--shell-only)
        if [[ "$1" = background || "$1" = notes ]]; then export LUMA_WALLPAPER="$HOME/wall.png"; fi
        if [[ "$1" = texture || "$1" = notes ]]; then args=(); fi
        ../gpui/target/release/luma-gpui "${args[@]}" & s=$!
        trap "kill $s $c 2>/dev/null || true; wait || true" EXIT
        sleep 2
        echo "variant $1"
        python3 "$2" 3 "$c" "$s"
    ' _ "$config" "$base/../gpui/measurements/sample.py"
    rm -f "$XDG_RUNTIME_DIR"/{wayland-luma,wayland-luma.lock,luma-control}
done
