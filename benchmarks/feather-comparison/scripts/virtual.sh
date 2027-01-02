#!/bin/bash
# Separate render-only check. No physical display, perf events or desktop clients.
set -eu
umask 077
unset DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS LUMA_DIRECT
export WAYLAND_DISPLAY=wayland-luma LUMA_PREVIEW=1 WGPU_BACKEND=vulkan
export GSETTINGS_BACKEND=memory GIO_USE_VFS=local
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.json
export PATH="$PWD/bin:$PWD/luma/experiments/compositor/target/release:$PATH"
mkdir -p virtual
for mode in 2560x1440 3840x2160;do
 for kind in gpui tiny;do
  export LUMA_MODE=$mode LUMA_SCALE=1
  lab=$PWD/virtual/$kind-$mode
  mkdir "$lab"
  export XDG_RUNTIME_DIR=$lab HOME=$lab/home XDG_CONFIG_HOME=$lab/config XDG_DATA_HOME=$lab/data XDG_CACHE_HOME=$lab/cache
  mkdir -p "$HOME" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
  export LUMA_CONTROL=$lab/luma-control
  timeout 18 dbus-run-session -- bash -eu -c '
   luma-compositor & c=$!
   pids=("$c")
   cleanup(){ kill "${pids[@]}" 2>/dev/null || :;wait || :; }
   trap cleanup EXIT
   for n in {1..120};do [ -S "$XDG_RUNTIME_DIR/preview.sock" ] && break;sleep .05;done
   "probe-$1" text "${LUMA_MODE%x*}" "${LUMA_MODE#*x}" 30 1 1 & p=$!
   pids+=("$p")
   sleep 2
   kill -0 "$p"
   grep -E "^(Pss|Rss|Private_Dirty|Pss_Anon):" "/proc/$p/smaps_rollup" >"$2/memory.txt"
   python3 luma/experiments/compositor/probe.py --capture |magick -size "$LUMA_MODE" -depth 8 rgba:- "$2/check.png"
  ' _ "$kind" "$lab" >"$lab/preview.log" 2>&1 || tail -4 "$lab/preview.log" |cut -c1-130
 done
done
