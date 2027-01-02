#!/bin/sh
# Use the exact signed Stable packages. Build the disposable installer separately.
set -eu
cd "$(dirname "$0")/.."
out=packaging/out
mkdir -p "$out"
stage=$(mktemp -d "$out/live.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
gh release download apt-stable -R gitlares/Luma-Desktop -p InRelease -p Packages -p '*.deb' -D "$stage"
docker build -q --target image -t luma-image packaging >/dev/null
docker run --rm -v "$PWD:/src:ro" -v "$PWD/$stage:/work" -w /work luma-image bash -ec '
    gpg --dearmor </src/packaging/os/files/usr/share/keyrings/luma-archive.asc >/tmp/key.gpg
    gpgv --keyring /tmp/key.gpg --output /tmp/release InRelease
    grep -Eq "^ $(sha256sum Packages | cut -d" " -f1) +$(wc -c <Packages) Packages$" /tmp/release
    python3 /src/packaging/image/select-stable.py
    cd repo
    version=$(dpkg-deb -f luma-desktop_*.deb Version)
    root=/tmp/installer
    cp -a /src/packaging/installer/files "$root"
    cp /src/assets/brand/luma-symbolic.svg "$root/etc/calamares/branding/luma/logo.svg"
    install -Dm644 /src/LICENSE "$root/usr/share/doc/luma-installer/copyright"
    mkdir "$root/DEBIAN"
    sed "s/@VERSION@/$version/g" /src/packaging/installer/control >"$root/DEBIAN/control"
    chmod -R go-w,a+rX "$root"
    dpkg-deb --root-owner-group -b "$root" .'
mkdir -p "$out/repo"
rm -f "$out"/repo/luma-*.deb
mv "$stage"/repo/*.deb "$out/repo/"
