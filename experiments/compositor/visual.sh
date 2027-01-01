#!/usr/bin/env bash
# Compare two rendering paths on private synthetic desktops only.
set -eu
cd "$(dirname "$0")"
base=$PWD
out=${1:-"$base/../../docs/.local/visual-$(date +%Y%m%d-%H%M%S)"}
mkdir -p "$(dirname "$out")"
mkdir "$out" # Never overwrite a version or a baseline.
out=$(cd "$out" && pwd)
tmp=$(mktemp -d)
cleanup() {
    for i in {1..20}; do
        if ! grep -Fq " $tmp/" /proc/self/mountinfo; then
            rm -rf --one-file-system -- "${tmp:?}"
            return
        fi
        sleep .1
    done
    echo "Keeping directory with active mounts $tmp" >&2
}
trap cleanup EXIT
export HOME="$tmp" GSETTINGS_BACKEND=memory GIO_USE_VFS=local
export XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" XDG_DATA_HOME="$tmp/data"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_DATA_HOME"
if [ -n "${LUMA_FONT_DIR:-}" ]; then ln -s "$LUMA_FONT_DIR" "$XDG_DATA_HOME/fonts"; fi
unset DISPLAY WAYLAND_SOCKET SWAYSOCK LUMA_DIRECT LUMA_WALLPAPER LUMA_BACKGROUND_RGBA DBUS_SESSION_BUS_ADDRESS
export WAYLAND_DISPLAY=wayland-luma LUMA_PREVIEW=1 LUMA_KEYBOARD=pc WGPU_BACKEND=vulkan
for setting in 1280x800-1 1920x1080-1 1920x1080-1.25 1920x1080-1.5; do
    export LUMA_MODE="${setting%-*}" LUMA_SCALE="${setting#*-}"
    rsvg-convert -w "${LUMA_MODE%x*}" -h "${LUMA_MODE#*x}" ../extensions/wallpaper.svg -o "$tmp/wall.png"
    magick "$tmp/wall.png" -depth 8 "rgba:$tmp/wall.rgba"
    # Both captures should show the same minute on the panel clock.
    while [ "$(date +%S)" -ge 53 ]; do sleep 1; done
    for path in gpui texture; do
        export XDG_RUNTIME_DIR="$tmp/$setting-$path"
        mkdir -m 700 "$XDG_RUNTIME_DIR"
        export LUMA_CONTROL="$XDG_RUNTIME_DIR/luma-control"
        dbus-run-session -- bash -ec '
            if [[ "$1" = texture ]]; then export LUMA_BACKGROUND_RGBA="$HOME/wall.rgba"
            else export LUMA_WALLPAPER="$HOME/wall.png"; fi
            target/release/luma-compositor & c=$!
            trap "kill $c 2>/dev/null || true; wait || true" EXIT
            for n in {1..100}; do [ -S "$XDG_RUNTIME_DIR/preview.sock" ] && break; sleep .05; done
            kill -0 "$c"
            ../gpui/target/release/luma-gpui --panel & s=$!
            ../gpui/target/release/luma-gpui --notes & notes=$!
            trap "kill $notes $s $c 2>/dev/null || true; wait || true" EXIT
            sleep 1.7
            kill -0 "$s" "$notes"
            python3 probe.py --capture > "$XDG_RUNTIME_DIR/frame.rgba"
            magick -size "$LUMA_MODE" -depth 8 "rgba:$XDG_RUNTIME_DIR/frame.rgba" -strip "$2"
        ' _ "$path" "$out/$setting-$path.png" >"$tmp/$setting-$path.log" 2>&1 || {
            tail -10 "$tmp/$setting-$path.log" >&2
            exit 1
        }
    done
    if cmp -s "$tmp/wall.rgba" "$tmp/$setting-texture/frame.rgba"; then
        echo "Missing shell in $setting" >&2
        exit 1
    fi
    cmp "$tmp/$setting-gpui/frame.rgba" "$tmp/$setting-texture/frame.rgba"
    echo "$setting OK"
done
echo "Captures saved in $out"
