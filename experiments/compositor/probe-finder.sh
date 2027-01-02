#!/usr/bin/env bash
# Private virtual session with demo files. Usage: ./probe-finder.sh OUTPUT_DIR
set -eu
cd "$(dirname "$0")"
mkdir -p "$1"
out=$(cd "$1" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf --one-file-system -- "${tmp:?}"' EXIT
# No accessibility bus: each one would outlive the session.
export NO_AT_BRIDGE=1 GTK_A11Y=none
export HOME="$tmp/home" GSETTINGS_BACKEND=memory GIO_USE_VFS=local LUMA_LANGUAGE="${LUMA_LANGUAGE:-en}"
export XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" XDG_DATA_HOME="$tmp/data" XDG_RUNTIME_DIR="$tmp/run"
mkdir -m 700 "$XDG_RUNTIME_DIR"
mkdir -p "$HOME"/{Desktop,Documents/Reports,Downloads,Pictures} "$XDG_CONFIG_HOME" "$XDG_DATA_HOME"
# The checks click fixed places, so the session adds no Music or Videos folders.
printf 'XDG_MUSIC_DIR="$HOME"\nXDG_VIDEOS_DIR="$HOME"\n' >"$XDG_CONFIG_HOME/user-dirs.dirs"
printf 'Quarterly numbers\n' >"$HOME/Documents/Reports/report.txt"
printf 'Demo notes for the Finder probe.\n' >"$HOME/notes.txt"
cp ../../assets/brand/finder.svg "$HOME/Pictures/mark.svg"
cp ../../assets/brand/finder.svg "$HOME/mark.svg"
head -c 2500000 /dev/zero >"$HOME/archive.zip"
# A hidden folder for the checks that rename and archive.
mkdir "$HOME/.lab"
printf one >"$HOME/.lab/img1.txt"
printf two >"$HOME/.lab/img2.txt"
# Files for the copy question and the system's preview tools.
mkdir -p "$HOME/.media/sub"
printf new >"$HOME/.media/a.txt"
printf old >"$HOME/.media/sub/a.txt"
magick -size 600x800 xc:white -fill '#3366cc' -draw 'rectangle 60,60 540,240' "$HOME/.media/page.pdf"
ffmpeg -loglevel error -f lavfi -i testsrc=size=640x360:rate=10 -t 2 -pix_fmt yuv420p "$HOME/.media/clip.mp4"
if [ "${LUMA_PROBE:-files}" = desktop ]; then
    mkdir "$HOME/Desktop/Projects"
    printf idea >"$HOME/Desktop/ideas.txt"
    # Notes stays out of the Dock, so running it shows the separator.
    mkdir -p "$XDG_CONFIG_HOME/luma"
    printf '# Luma Dock 2\norg.luma.Finder\norg.luma.Applications\norg.luma.Terminal\norg.luma.Settings\n' \
        >"$XDG_CONFIG_HOME/luma/dock-pins"
fi
unset DISPLAY WAYLAND_SOCKET SWAYSOCK LUMA_DIRECT LUMA_WALLPAPER LUMA_BACKGROUND_RGBA DBUS_SESSION_BUS_ADDRESS
export WAYLAND_DISPLAY=wayland-luma LUMA_PREVIEW=1 LUMA_KEYBOARD=mac WGPU_BACKEND=vulkan
export LUMA_MODE="${LUMA_MODE:-1920x1080}" LUMA_SCALE="${LUMA_SCALE:-1}" LUMA_CONTROL="$XDG_RUNTIME_DIR/luma-control"
dbus-run-session -- bash -ec '
    target/release/luma-compositor >"$1/compositor.log" 2>&1 & c=$!
    trap "kill $c 2>/dev/null || true; wait || true" EXIT
    for n in {1..100}; do [ -S "$XDG_RUNTIME_DIR/preview.sock" ] && break; sleep .05; done
    ../gpui/target/release/luma-gpui --panel >"$1/panel.log" 2>&1 & panel=$!
    sleep .5
    trap "kill $panel $c 2>/dev/null || true; wait || true" EXIT
    # Desktop icons are checked before any Files window opens.
    if [ "${LUMA_PROBE:-files}" = desktop ]; then
        python3 probe-desktop.py "$1"
        exit
    fi
    ../gpui/target/release/luma-gpui --finder >"$1/finder.log" 2>&1 & f=$!
    trap "kill $f $panel $c 2>/dev/null || true; wait || true" EXIT
    sleep 2
    python3 probe-finder.py "$1"
' _ "$out"
