#!/bin/sh
# Build the amd64 package inside the tools container. Output goes to packaging/out.
set -eu
cd "$(dirname "$0")/.."
# Commit time keeps versions increasing, so apt always recognizes the newer build.
version="0.1.0+git$(TZ=UTC git show -s --date=format-local:%Y%m%d%H%M --format=%cd).$(git rev-parse --short=7 HEAD)"
if [ -n "${LUMA_ALPHA:-}" ]; then
    case "$LUMA_ALPHA" in 0*|*[!0-9]*) echo "Expected a positive Alpha number" >&2; exit 2 ;; esac
    version="${version%.*}.alpha$LUMA_ALPHA"
fi
builder=$(docker build --platform linux/amd64 -q --target build -t luma-build packaging)
mkdir -p packaging/out
docker run --rm --platform linux/amd64 -e LUMA_BUILD_IMAGE="$builder" -e LUMA_VERSION="$version" -e LUMA_SKIP_BUILD -e CARGO_HOME=/cargo \
    -v "$PWD:/src" -v luma-cargo:/cargo \
    -v luma-gpui:/src/experiments/gpui/target -v luma-comp:/src/experiments/compositor/target \
    -v luma-term:/src/apps/terminal/target -v luma-trazo:/src/apps/trazo/target -v luma-calc:/src/apps/calculator/target \
    -v luma-stage:/stage -w /src "$builder" sh packaging/deb/build.sh
# xz makes each update about a quarter smaller than zstd. Pack on the host architecture. tar fails under amd64 emulation on Apple silicon.
docker build -q --target image -t luma-image packaging >/dev/null
exec docker run --rm -v "$PWD/packaging/out:/out" -v luma-stage:/stage luma-image sh -ec '
    mkdir -p /out/repo; rm -f /out/repo/luma-*.deb
    for tree in /stage/*; do dpkg-deb --root-owner-group -Zxz -z9 -b "$tree" /out/repo; done'
