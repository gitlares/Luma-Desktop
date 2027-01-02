# Tools only. Nothing here ships to users.
# "build" compiles for amd64. "image" assembles the disk image on the host architecture.
FROM ubuntu:26.04 AS build
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates rustup gcc g++ cmake pkg-config python3 dpkg-dev \
    libdrm-dev libgbm-dev libinput-dev libseat-dev libudev-dev libxkbcommon-dev libwayland-dev \
    libfontconfig-dev libfreetype-dev libssl-dev \
 && rm -rf /var/lib/apt/lists/*
# GPUI 0.3.0 needs a newer compiler than Ubuntu 26.04 packages.
ENV RUSTUP_HOME=/opt/rustup
RUN rustup toolchain install 1.101.0 --profile minimal --target wasm32-unknown-unknown && rustup default 1.101.0
# Pointer theme, and the terminal library that Cargo fetches with git.
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    git imagemagick librsvg2-bin \
 && rm -rf /var/lib/apt/lists/*

FROM ubuntu:26.04 AS image
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates mmdebstrap arch-test squashfs-tools xorriso mtools dosfstools apt-utils gnupg \
 && rm -rf /var/lib/apt/lists/*

FROM ubuntu:26.04 AS vm
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    qemu-system-x86 qemu-utils ovmf xorriso python3 python3-pil \
 && rm -rf /var/lib/apt/lists/*
