#!/bin/bash
set -euo pipefail
export CARGO_BUILD_JOBS=4
dev=$PWD/dev/usr/lib/x86_64-linux-gnu
for lib in libpipewire-0.3 libpam libpam_misc libpamc;do
  if [ -f "/usr/lib/x86_64-linux-gnu/$lib.so.0" ];then ln -sfn "/usr/lib/x86_64-linux-gnu/$lib.so.0" "$dev/$lib.so.0";fi
done
sed -i "s|^prefix=/usr$|prefix=$PWD/dev/usr|" "$dev"/pkgconfig/*.pc
export LIBRARY_PATH="$dev:${LIBRARY_PATH:-}" PKG_CONFIG_PATH="$dev/pkgconfig:${PKG_CONFIG_PATH:-}"
export LIBCLANG_PATH=/usr/lib/x86_64-linux-gnu
export BINDGEN_EXTRA_CLANG_ARGS="-I$PWD/dev/usr/include/pipewire-0.3 -I$PWD/dev/usr/include/spa-0.2"
export CARGO_TARGET_DIR="$PWD/feather/target"
cd feather
time cargo build -j4 --release --locked --workspace
