#!/bin/sh
# Runs in the tools container, from the repository root. Leaves package trees in /stage.
set -eu
umask 022
: "${LUMA_VERSION:?}"
deb=$PWD/packaging/deb
apps="terminal calculator trazo"
if [ "${LUMA_SKIP_BUILD:-}" != 1 ]; then
    ./experiments/extensions/build.sh
    cargo build --release --locked --features worker,printer --bins \
        --target-dir crates/luma-pdf/target --manifest-path crates/luma-pdf/Cargo.toml
    cargo fetch --locked --manifest-path experiments/gpui/Cargo.toml
    cargo fetch --locked --manifest-path experiments/compositor/Cargo.toml
    cargo build --release --locked --offline --features monitor -j4 \
        --manifest-path experiments/compositor/Cargo.toml
    # Same variant as the physical measurements.
    LUMA_LAZY_FONTS=1 LUMA_NOTIFICATIONS=1 python3 tools/build_gpui_lab.py
    python3 "$deb/build-apps.py" $apps
fi
rm -rf /stage/*
root=/stage/luma-desktop
lib=$root/usr/lib/luma
# The session scripts use paths relative to the repository, so keep that layout.
install -Dm755 experiments/compositor/target/release/luma-compositor -t "$lib/experiments/compositor/target/release"
install -Dm755 experiments/gpui/target/luma-gpui-vulkan "$lib/experiments/gpui/target/release/luma-gpui"
# Native launchers look for sibling executables before searching PATH.
install -d "$root/usr/bin"
# Keep the dependency scan in sync with the binaries we install.
set -- "$lib/experiments/compositor/target/release/luma-compositor" "$lib/experiments/gpui/target/release/luma-gpui"
for app in $apps; do
    set -- "$@" "$lib/experiments/gpui/target/release/luma-$app"
    install -Dm755 "apps/$app/target/compact/luma-$app" -t "$lib/experiments/gpui/target/release"
    ln -s "../lib/luma/experiments/gpui/target/release/luma-$app" "$root/usr/bin/luma-$app"
    install -Dm644 apps/"$app"/org.luma.*.desktop -t "$root/usr/share/applications"
done
install -Dm644 apps/calculator/org.luma.Calculator.svg -t "$root/usr/share/icons/hicolor/scalable/apps"
install -Dm644 assets/brand/concepts/text-editor.svg "$root/usr/share/icons/hicolor/scalable/apps/org.luma.Trazo.svg"
install -Dm644 assets/brand/terminal.svg "$root/usr/share/icons/hicolor/scalable/apps/org.luma.Terminal.svg"
strip "$lib/experiments/compositor/target/release/luma-compositor" "$lib/experiments/gpui/target/release/luma-gpui"
install -m755 experiments/compositor/standalone.sh experiments/compositor/session.sh experiments/compositor/greeter.sh experiments/compositor/keyboard.sh \
    experiments/compositor/wallpaper.sh "$lib/experiments/compositor"
python3 tools/build_cursors.py
mkdir -p "$lib/experiments/compositor/target/cursors"
cp -a experiments/compositor/target/cursors/Luma "$lib/experiments/compositor/target/cursors/"
install -Dm644 experiments/extensions/wallpaper.svg -t "$lib/experiments/extensions"
# Only ship the reviewed designs, even when building from a personal checkout.
for design in magnolia eclipse indigo; do
    install -Dm644 "assets/wallpapers/$design.png" -t "$lib/assets/wallpapers"
done
install -Dm755 "$deb/luma-session" -t "$root/usr/bin"
install -Dm644 "$deb/luma-lock" -t "$root/etc/pam.d"
install -Dm644 "$deb/luma.desktop" -t "$root/usr/share/wayland-sessions"
# Luma's own apps open their file types in a Luma session. A person's choice still wins.
install -Dm644 "$deb/luma-mimeapps.list" "$deb/org.luma.Finder.desktop" -t "$root/usr/share/applications"
install -Dm644 assets/brand/finder.svg "$root/usr/share/icons/hicolor/scalable/apps/org.luma.Finder.svg"
doc=$root/usr/share/doc/luma-desktop
install -Dm644 LICENSE "$doc/copyright"
runtime="$lib/experiments/gpui/target/release"
install -m755 crates/luma-pdf/target/release/luma-pdf-worker "$runtime"
python3 "$deb/pdfium.py" "$runtime" "$doc/pdfium"
cp -r docs/licenses/krilla "$doc/"
# CUPS starts owner-only backends as root so the helper can switch to
# the authenticated account before it touches the user's files.
install -Dm700 crates/luma-pdf/target/release/lumapdf "$root/usr/lib/cups/backend/lumapdf"
install -Dm644 "$deb/luma-pdf.ppd" "$root/usr/share/luma/luma-pdf.ppd"
install -m755 "$deb/setup-pdf" "$lib/setup-pdf"
install -Dm644 "$deb/luma.portal" "$root/usr/share/xdg-desktop-portal/portals/luma.portal"
install -Dm644 "$deb/luma-portals.conf" "$root/usr/share/xdg-desktop-portal/luma-portals.conf"
units=$root/usr/lib/systemd/system
install -Dm644 "$deb/luma-pdf-setup.service" "$units/luma-pdf-setup.service"
mkdir -p "$units/cups.service.wants"
ln -s ../luma-pdf-setup.service "$units/cups.service.wants/"
set -- "$@" "$runtime/luma-pdf-worker" "$runtime/libpdfium.so" "$root/usr/lib/cups/backend/lumapdf"
install -m644 THIRD_PARTY.md docs/licenses/linux.tsv experiments/compositor/LICENSE-Smithay "$doc"
python3 "$deb/notices.py" > "$doc/third-party-notices"
gzip -9n "$doc/third-party-notices"

work=$(mktemp -d)
mkdir "$work/debian"
printf 'Source: luma-desktop\n\nPackage: luma-desktop\nArchitecture: amd64\n' > "$work/debian/control"
depends=$(cd "$work" && dpkg-shlibdeps -O --ignore-missing-info "$@")
depends=${depends#shlibs:Depends=}
mkdir "$root/DEBIAN"
install -m755 "$deb/postinst" "$deb/prerm" "$root/DEBIAN/"
install -m755 packaging/os/files/usr/bin/luma-update "$lib/update"
install -m644 packaging/os/files/usr/share/keyrings/luma-archive.asc "$lib/archive.asc"
install -m644 "$deb/stable.sources" "$lib/stable.sources"
echo /etc/pam.d/luma-lock > "$root/DEBIAN/conffiles"
sed -e "s|@VERSION@|$LUMA_VERSION|" -e "s|@DEPENDS@|$depends|" \
    -e "s|@SIZE@|$(du -sk "$root/usr" | cut -f1)|" "$deb/control" > "$root/DEBIAN/control"
for lang in en es; do
    notes=$(cat "$deb/notes.$lang")
    [ -n "$notes" ] && [ "$(printf '%s' "$notes" | wc -l)" = 0 ] || exit 1
    printf 'X-Luma-Notes-%s: %s\n' "$lang" "$notes" >> "$root/DEBIAN/control"
done
cat "$root/DEBIAN/control"

# Configuration-only packages.
for name in os installer; do
    root=/stage/luma-$name
    mkdir "$root"
    cp -r "packaging/$name/files/." "$root"
    if [ "$name" = installer ]; then
        cp assets/brand/luma-symbolic.svg "$root/etc/calamares/branding/luma/logo.svg"
    fi
    install -Dm644 LICENSE "$root/usr/share/doc/luma-$name/copyright"
    mkdir "$root/DEBIAN"
    if [ "$name" = os ]; then
        ln -sf /usr/lib/luma/update "$root/usr/bin/luma-update"
        mkdir -p "$root/usr/share/luma"
        sh packaging/os/boot/images.sh "$root/usr/share/plymouth/themes/luma" "$root/usr/share/luma"
        install -m755 packaging/os/boot/postinst packaging/os/boot/prerm "$root/DEBIAN"
    fi
    sed "s|@VERSION@|$LUMA_VERSION|" "packaging/$name/control" > "$root/DEBIAN/control"
    (cd "$root" && find etc -type f 2>/dev/null | sed 's|^|/|' > DEBIAN/conffiles)
    chmod -R go-w,a+rX "$root"
done
