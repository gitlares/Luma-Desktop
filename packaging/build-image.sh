#!/bin/sh
# Assemble a live, installable image from packaging/out/repo. Writes only to packaging/out.
set -eu
cd "$(dirname "$0")/.."
volume=${LUMA_BUILD_VOLUME:-luma-image}
case "$volume" in
    luma-image|luma-iso-?*) ;;
    *) echo "Use a dedicated luma-iso-* Docker volume" >&2; exit 2 ;;
esac
case "$volume" in *[!a-zA-Z0-9_.-]*) exit 2 ;; esac
version=$(ls packaging/out/repo/luma-desktop_*_amd64.deb | sed 's/.*luma-desktop_\(.*\)_amd64.deb/\1/')
docker build -q --target image -t luma-image packaging >/dev/null
exec docker run --rm --cap-add SYS_ADMIN -e LUMA_VERSION="$version" -e LUMA_LOCALE -e LUMA_KEYBOARD_LAYOUT -e LUMA_ZSTD -e LUMA_CMDLINE -e LUMA_BROWSER \
    -v "$PWD:/src" -v "$volume:/work" -w /src luma-image bash packaging/image/build.sh
