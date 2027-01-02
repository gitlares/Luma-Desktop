#!/bin/sh
set -eu
gcc -O2 measure.c -o poppler -l:libpoppler-glib.so.8 -l:libcairo.so.2 -l:libgobject-2.0.so.0
gcc -O2 -DPDFIUM=1 measure.c -o pdfium -Llib/pypdfium2_raw -Wl,-rpath,'$ORIGIN/lib/pypdfium2_raw' -lpdfium
gcc -O2 -DMU=1 measure.c -o mupdf -Imu/usr/include -Lmu/usr/lib/x86_64-linux-gnu -Wl,--disable-new-dtags,-rpath,'$ORIGIN/mu/usr/lib/x86_64-linux-gnu' -Wl,-rpath-link,mu/usr/lib/x86_64-linux-gnu -lmupdf
gcc -O2 pango.c -o pango -l:libpangocairo-1.0.so.0 -l:libpango-1.0.so.0 -l:libgobject-2.0.so.0 -l:libcairo.so.2
for name in pure write; do
    mkdir -p "$name/src"
    if [ "$name" = pure ]; then
        cp hayro.rs "$name/src/main.rs"
    else
        cp krilla.rs "$name/src/main.rs"
    fi
    cp "$name.toml" "$name/Cargo.toml"
    cp "$name.lock" "$name/Cargo.lock"
    cargo build --release --locked -j3 --manifest-path "$name/Cargo.toml"
done
cp pure/target/release/pure hayro
cp write/target/release/krillabench krilla
