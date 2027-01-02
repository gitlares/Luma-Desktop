#!/bin/sh
# Prepare and publish one channel of the signed APT repository as files of a GitHub release.
#   publish.sh new-key                create the signing key, once, outside the repository
#   publish.sh development|stable         prepare packaging/out/apt-CHANNEL without publishing
#   publish.sh development|stable --push  also upload it. Needs the owner's approval.
# testing takes packaging/out/repo. stable takes the newest version in testing, unchanged.
set -eu
cd "$(dirname "$0")/.."
channel=${1:?development, stable or new-key}
# Existing installations already trust this address.
if [ "$channel" = development ]; then channel=testing; fi
keys=${LUMA_KEY_DIR:-$HOME/.config/luma-archive-key}
project=gitlares/Luma-Desktop
tag=apt-$channel
out=packaging/out/$tag
docker build -q --target image -t luma-image packaging >/dev/null

if [ "$channel" = new-key ]; then
    [ ! -e "$keys/secret.asc" ] || { echo "$keys already has a key." >&2; exit 1; }
    mkdir -p "$keys"; chmod 700 "$keys"
    docker run --rm -v "$keys:/key" luma-image sh -ec '
        umask 077; export GNUPGHOME=$(mktemp -d)
        gpg -q --batch --passphrase "" --quick-gen-key "Luma package archive" ed25519 sign never
        gpg --armor --export-secret-keys > /key/secret.asc
        gpg --armor --export > /key/public.asc; chmod 644 /key/public.asc'
    echo "Back up $keys/secret.asc. Copy public.asc to packaging/os/files/usr/share/keyrings/luma-archive.asc."
    exit
fi
case $channel in testing|stable) ;; *) echo "Unknown channel $channel" >&2; exit 1 ;; esac
mkdir -p "$out"
# The last three versions stay available. Fetch those that this computer lacks.
if [ "${LUMA_OFFLINE:-}" != 1 ] && gh release view "$tag" -R "$project" >/dev/null 2>&1; then
    gh release download "$tag" -R "$project" -p '*.deb' -D "$out" --skip-existing
fi
if [ "$channel" = testing ]; then from=packaging/out/repo; else from=packaging/out/apt-testing; fi
newest=$(ls "$from"/luma-desktop_*.deb | sort | tail -1)
version=$(basename "$newest" .deb); version=${version#luma-desktop_}; version=${version%_amd64}
for package in "$newest" "$from/luma-os_${version}_all.deb"; do
    # GitHub renames files with a plus sign.
    cp "$package" "$out/$(basename "$package" | tr + .)"
done
for name in luma-desktop luma-os; do
    ls "$out/$name"_*.deb | sort -r | tail -n +4 | while read -r old; do rm "$old"; done
done
docker run --rm -v "$PWD/$out:/repo" -v "$keys:/key:ro" -e CHANNEL="$channel" luma-image sh -ec '
    export GNUPGHOME=$(mktemp -d); cd /repo; rm -f InRelease
    apt-ftparchive packages . > Packages
    apt-ftparchive -o APT::FTPArchive::Release::Origin=Luma -o APT::FTPArchive::Release::Suite="$CHANNEL" \
        -o APT::FTPArchive::Release::Architectures=amd64 release . > /tmp/Release
    gpg -q --batch --import /key/secret.asc
    gpg -q --batch --clearsign -o InRelease /tmp/Release'
ls -l "$out"
[ "${2:-}" = --push ] || { echo "Prepared only. Add --push to publish."; exit; }
gh release view "$tag" -R "$project" >/dev/null 2>&1 ||
    gh release create "$tag" -R "$project" --prerelease --title "Luma desktop packages for Ubuntu ($channel)" \
        --notes "Packages of Luma, an experimental desktop for Ubuntu 26.04. Luma is not a Linux distribution, and Ubuntu keeps updating from its own repositories. Test builds without a secure screen lock. Third-party notices are inside each package."
# The signed index goes last, so it never lists a package that is not there yet.
gh release upload "$tag" -R "$project" "$out"/*.deb --clobber
gh release upload "$tag" -R "$project" "$out/Packages" --clobber
gh release upload "$tag" -R "$project" "$out/InRelease" --clobber
gh release view "$tag" -R "$project" --json assets -q '.assets[].name' | grep '\.deb$' | while read -r name; do
    [ -e "$out/$name" ] || gh release delete-asset "$tag" "$name" -R "$project" -y
done
