#!/bin/bash
set -euo pipefail
mkdir -p luma/experiments/{gpui,compositor}/target/release
for plugin in clock reading; do
    p=experiments/extensions/plugins/$plugin
    cmp luma/$p/lib.rs ../repo/$p/lib.rs
    cp ../repo/$p/plugin.wasm luma/$p/
done
time cargo build --offline --locked --release --manifest-path luma/experiments/compositor/Cargo.toml --features monitor -j4
cp "$CARGO_TARGET_DIR/release/luma-compositor" luma/experiments/compositor/target/release/
export CARGO_TARGET_DIR=$PWD/../repo/experiments/gpui/target
for a in experiments/gpui apps/terminal;do
    opt=();bin=luma-terminal
    if test "$a" = experiments/gpui;then opt=(--features notifications);bin=luma-gpui;fi
    time cargo build --locked --offline -j4 --profile compact --manifest-path luma/$a/Cargo.toml "${opt[@]}"
    cp "$CARGO_TARGET_DIR/compact/$bin" luma/experiments/gpui/target/release/
done
