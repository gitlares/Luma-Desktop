#!/bin/sh
# Draw the start screen from the Luma mark. Arguments: theme folder, folder for the rest.
set -eu
mark=$(sed -n 's/.*<path/<path fill="#fff"/p' assets/brand/luma-symbolic.svg)
draw() { rsvg-convert -o "$1"; }
for size in 96 128 192; do
    w=$((size * 2)) h=$((size / 48 * 2))
    echo "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' width='$size' height='$size'>$mark</svg>" | draw "$1/logo-$size.png"
    # Raw pixels for hold-screen.
    convert "$1/logo-$size.png" -background black -flatten -depth 8 "bgra:$2/mark-$size.bgra"
    for bar in track:#3a3a3c fill:#fff; do
        echo "<svg xmlns='http://www.w3.org/2000/svg' width='$w' height='$h'><rect width='$w' height='$h' rx='$((h / 2))' fill='${bar#*:}'/></svg>" | draw "$1/${bar%%:*}-$size.png"
    done
done
# GRUB stretches it to the screen. 16:10 like the MacBook, with the mark where the theme puts it.
echo "<svg xmlns='http://www.w3.org/2000/svg' width='2560' height='1600'><rect width='2560' height='1600'/><svg x='1184' y='704' width='192' height='192' viewBox='0 0 24 24'>$mark</svg></svg>" | draw "$2/boot.png"
