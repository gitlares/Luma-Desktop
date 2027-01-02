#!/bin/bash
# Both probes use the same compiler, target and profile.
set -euo pipefail
export CARGO_TARGET_DIR=$PWD/../repo/experiments/gpui/target CARGO_BUILD_JOBS=4
mkdir -p bin inventory
for app in tiny-skia gpui;do
    manifest=microbench/$app/Cargo.toml
    [ -f "microbench/$app/Cargo.lock" ] || cargo generate-lockfile --offline --manifest-path "$manifest"
    time cargo build -j4 --profile compact --manifest-path "$manifest" --locked
    binary=probe-gpui
    if test "$app" = tiny-skia;then binary=probe-tiny;fi
    cp "$CARGO_TARGET_DIR/compact/$binary" "bin/$binary"
done
g++ -fPIC -O2 scripts/qt.cpp -o bin/qt $(pkg-config --cflags --libs Qt6Widgets)
ffmpeg -nostdin -y -hide_banner -loglevel error -f lavfi -i testsrc2=duration=10:size=640x360:rate=30 -c:v libx264 -preset veryfast -pix_fmt yuv420p bin/clip.mp4
for path in feather luma/apps/terminal luma/experiments/gpui luma/experiments/compositor microbench/tiny-skia microbench/gpui;do
    flags=()
    case "$path" in
        */compositor) flags=(--features monitor);;
        */experiments/gpui) flags=(--features notifications);;
    esac
    cargo tree --offline --locked --manifest-path "$path/Cargo.toml" "${flags[@]}" --edges normal --prefix none --format '{p}|{l}|{f}' |sed -E 's@ \(/[^)]*\)@@g;s/ \(\*\)$//'|LC_ALL=C sort -u >inventory/"${path//\//-}".txt
done
for p in bin/{probe-*,qt} luma/experiments/{compositor,gpui}/target/release/luma-* feather/target/release/feather-{de,files,terminal,notes};do
    stat --printf="%s " "$p";sha256sum "$p"
done >inventory/binaries.txt
