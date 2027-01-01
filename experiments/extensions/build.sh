#!/bin/sh
set -eu
cd "$(dirname "$0")"
for name in clock reading; do
  rustc --edition 2021 --crate-type cdylib --target wasm32-unknown-unknown \
    -C opt-level=s -C panic=abort -C strip=symbols \
    "plugins/$name/lib.rs" -o "plugins/$name/plugin.wasm"
done
