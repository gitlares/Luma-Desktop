#!/bin/bash
set -euo pipefail
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=$PWD/feather/target
manifest=microbench/tiny-skia/Cargo.toml
# Use Feather's release profile for a sensitivity test, keeping the client independent.
time cargo build --offline --locked --release --manifest-path "$manifest"
cp "$CARGO_TARGET_DIR/release/probe-tiny" bin/probe-speed
time cargo test --offline --locked --release --manifest-path "$manifest" --features row-cache
time cargo build --offline --locked --release --manifest-path "$manifest" --features row-cache
cp "$CARGO_TARGET_DIR/release/probe-tiny" bin/probe-cached
for p in bin/probe-{speed,cached};do
    stat --printf="%s " "$p";sha256sum "$p"
done >inventory/variants.txt
