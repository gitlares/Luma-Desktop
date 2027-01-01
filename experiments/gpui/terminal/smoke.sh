#!/bin/sh
# Run interactively in the prototype from the source checkout.
set -eu
test -t 1
icon="$(dirname "$0")/../../../assets/brand/luma.png"
test -r "$icon"
printf '\033[36mLuma Terminal\033[0m    Native Wayland    •    Rust\n'
printf 'UTF-8    café    mañana    ✓\n'
stty size
printf '\033]1337;File=inline=1;width=14;height=7;preserveAspectRatio=0:'
base64 <"$icon" | tr -d '\n'
printf '\007\n'
