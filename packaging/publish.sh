#!/bin/sh
# Prepare and publish one channel of the signed APT repository as files of a GitHub release.
#   publish.sh new-key                create the signing key, once, outside the repository
#   publish.sh development|stable         verify a proposed index without publishing
#   publish.sh development|stable --push  also upload it. Needs the owner's approval.
# Stable requires LUMA_PROMOTE with the exact approved Debian version.
set -eu
cd "$(dirname "$0")/.."
channel=${1:?development, stable or new-key}
# Existing installations already trust this address.
if [ "$channel" = development ]; then channel=testing; fi
keys=${LUMA_KEY_DIR:-$HOME/.config/luma-archive-key}
project=gitlares/Luma-Desktop
tag=apt-$channel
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
if [ "$channel" = stable ]; then
    : "${LUMA_PROMOTE:?Specify the exact approved Development version}"
    case "$LUMA_PROMOTE" in *[!0-9a-zA-Z.+~-]*) exit 2 ;; esac
fi
mkdir -p packaging/out
stage=$(mktemp -d packaging/out/release.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/index"
out=$stage/index
# Start with the public channel. Never sign stale packages from a local cache.
gh release download "$tag" -R "$project" -p '*.deb' -p Packages -p InRelease -D "$out"
verify_index() {
    docker run --rm --network none -v "$PWD/$1:/repo:ro" -v "$PWD/packaging/os/files/usr/share/keyrings/luma-archive.asc:/key.asc:ro" luma-image bash -ec '
        cd /repo
        gpg --dearmor </key.asc >/tmp/key.gpg
        gpgv --keyring /tmp/key.gpg --output /tmp/release InRelease
        grep -Eq "^ $(sha256sum Packages | cut -d" " -f1) +$(wc -c <Packages) Packages$" /tmp/release
        python3 - <<PY
from hashlib import file_digest
from pathlib import Path
indexed = {}
for item in Path("Packages").read_text().strip().split("\n\n"):
    fields = dict(line.split(": ", 1) for line in item.splitlines() if not line.startswith(" ") and ": " in line)
    indexed[Path(fields["Filename"]).name] = fields["SHA256"]
for path in Path(".").glob("*.deb"):
    with path.open("rb") as stream:
        if file_digest(stream, "sha256").hexdigest() != indexed.pop(path.name):
            raise SystemExit("Invalid digest for " + path.name)
if indexed:
    raise SystemExit("Missing packages")
PY'
}
verify_index "$out"
if [ "$channel" = testing ]; then
    from=packaging/out/repo
    version=$(basename "$from"/luma-desktop_*_amd64.deb _amd64.deb)
    case "$version" in *.alpha[0-9]*) ;; *) echo "Build with LUMA_ALPHA first" >&2; exit 1 ;; esac
    version=${version#luma-desktop_}
else
    from=$stage/development
    gh release download apt-testing -R "$project" -p '*.deb' -p Packages -p InRelease -D "$from"
    verify_index "$from"
    version=$(printf %s "$LUMA_PROMOTE" | tr + .)
fi
newest="$from/luma-desktop_${version}_amd64.deb"
actual=$(docker run --rm --network none -v "$PWD/$from:/source:ro" luma-image dpkg-deb -f "/source/$(basename "$newest")" Version)
if [ "$channel" = stable ]; then
    [ "$actual" = "$LUMA_PROMOTE" ] || exit 1
else
    [ "$actual" = "$version" ] || exit 1
fi
docker run --rm --network none -v "$PWD/$from:/source:ro" -v "$PWD/$out:/current:ro" luma-image sh -ec '
    test "$(dpkg-deb -f "/source/luma-os_${1}_all.deb" Version)" = "$2"
    for file in /current/luma-desktop_*; do
        previous=$(dpkg-deb -f "$file" Version)
        dpkg --compare-versions "$2" ge "$previous" || exit 1
        case "$previous" in
            *.alpha[0-9]*) if [ "$2" != "$previous" ]; then
                [ "${2##*.alpha}" -gt "${previous##*.alpha}" ] || exit 1
            fi ;;
        esac
    done' sh "$version" "$actual"
for package in "$newest" "$from/luma-os_${version}_all.deb"; do
    name=$(basename "$package" | tr + .)
    if [ -e "$out/$name" ]; then
        cmp "$package" "$out/$name" || exit 1
    else
        cp "$package" "$out/$name"
        echo "$name" >> "$stage/upload"
    fi
done
docker run --rm -v "$PWD/$out:/repo" -v "$keys:/key:ro" -e CHANNEL="$channel" luma-image sh -ec '
    export GNUPGHOME=$(mktemp -d); cd /repo; rm -f InRelease
    apt-ftparchive packages . > Packages
    apt-ftparchive -o APT::FTPArchive::Release::Origin=Luma -o APT::FTPArchive::Release::Suite="$CHANNEL" \
        -o APT::FTPArchive::Release::Architectures=amd64 release . > /tmp/Release
    gpg -q --batch --import /key/secret.asc
    gpg -q --batch --clearsign -o InRelease /tmp/Release'
verify_index "$out"
ls -l "$out"
[ "${2:-}" = --push ] || { echo "Dry run verified. No changes published."; exit; }
label=Stable
prerelease=false
if [ "$channel" = testing ]; then label=Development; prerelease=true; fi
title="Luma Desktop for Ubuntu · $label"
case "$actual" in
    *.alpha[0-9]*) display="0.1 Alpha ${actual##*.alpha}" ;;
    *) display=$actual ;;
esac
# Read notes from the promoted package, even if the working tree has moved on.
notes=$(docker run --rm -v "$PWD/$from:/packages:ro" luma-image dpkg-deb -f "/packages/$(basename "$newest")" X-Luma-Notes-en)
[ -n "$notes" ] || { echo "Release notes required" >&2; exit 1; }
body=$(printf 'Luma Desktop · %s · %s\n\n%s\n\nSigned Ubuntu 26.04 packages. Luma is experimental. Third-party notices are included in each package.' "$label" "$display" "$notes")
if [ -s "$stage/upload" ]; then
    while IFS= read -r name; do
        gh release upload "$tag" -R "$project" "$out/$name"
    done < "$stage/upload"
fi
gh release upload "$tag" -R "$project" "$out/Packages" --clobber
gh release upload "$tag" -R "$project" "$out/InRelease" --clobber
gh release edit "$tag" -R "$project" --title "$title" --notes "$body"
