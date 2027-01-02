#!/bin/bash
# Only run inside a disposable, network-isolated Ubuntu builder container.
set -euo pipefail
test -f /.dockerenv && test "$PWD" = /src && ! test -e /usr/lib/luma || exit 2
mkdir -p /usr/lib/luma /etc/apt/sources.list.d /tmp/archive/{apt-testing,apt-stable}
export GNUPGHOME=$(mktemp -d)
gpg -q --batch --passphrase "" --quick-gen-key "Local test" ed25519 sign never
gpg --armor --export > /usr/lib/luma/archive.asc
sed 's|https://github.com/gitlares/Luma-Desktop/releases/download|http://127.0.0.1:18083|' packaging/deb/stable.sources >/usr/lib/luma/stable.sources
cp packaging/os/files/usr/bin/luma-update /usr/lib/luma/update
helper=/usr/lib/luma/update
source=/etc/apt/sources.list.d/luma.sources
bash packaging/deb/postinst configure
for v in 1 2; do
  dir=/tmp/archive/apt-testing
  mkdir -p /tmp/p/DEBIAN
  printf 'Package: luma-desktop\nVersion: %s\nArchitecture: all\nMaintainer: Lab <a@example.org>\nDescription: test\nX-Luma-Notes-en: Changes %s\nX-Luma-Notes-es: Cambios %s\n' "$v" "$v" "$v" >/tmp/p/DEBIAN/control
  dpkg-deb -b /tmp/p "$dir" >/dev/null
  if [ "${TEST_OS:-}" = 1 ]; then
      sed -i 's/Package: luma-desktop/Package: luma-os/' /tmp/p/DEBIAN/control
      dpkg-deb -b /tmp/p "$dir" >/dev/null
  fi
done
cp "$dir"/*_1_all.deb /tmp/archive/apt-stable/
dpkg -i "$dir"/*_1_all.deb >/dev/null
index() {
  (cd "$1"; apt-ftparchive packages . > Packages
   apt-ftparchive release . >/tmp/release
   gpg --batch --yes --clearsign -o InRelease /tmp/release)
}
for repo in /tmp/archive/*;do index "$repo"; done
python3 -m http.server 18083 -b 127.0.0.1 -d /tmp/archive >/tmp/http.log 2>&1 &
server=$!
sleep .5
"$helper" --refresh >/tmp/result
grep -qx stable /tmp/result
"$helper" --development >/tmp/result
grep -qx development /tmp/result
grep -qx 'Cambios 2' /tmp/result
bash packaging/deb/postinst configure
grep -q apt-testing "$source"
if "$helper" --install 3; then exit 1; fi
"$helper" --install 2 >/tmp/result
test "$(dpkg-query -W -f='${Version}' luma-desktop)" = 2
if [ "${TEST_OS:-}" = 1 ]; then
    test "$(dpkg-query -W -f='${Version}' luma-os)" = 2
elif dpkg-query -W luma-os 2>/dev/null; then exit 1; fi
"$helper" --stable >/tmp/result
test "$(sed -n '2p' /tmp/result)" = 2
cp "$source" /tmp/old
echo broken > /tmp/archive/apt-testing/InRelease
if "$helper" --development;then exit 1;fi
cmp /tmp/old "$source"
kill "$server"
"$helper" --restore 1 >/tmp/result
test "$(sed -n '2p' /tmp/result)" = 1
if [ "${TEST_OS:-}" = 1 ]; then
    test "$(dpkg-query -W -f='${Version}' luma-os)" = 1
fi
# A new Ubuntu dependency, on a system that never read Ubuntu's index. First ask, then install.
mkdir -p /tmp/ubuntu
printf 'Package: luma-test-extra\nVersion: 1\nArchitecture: all\nMaintainer: Lab <a@example.org>\nDescription: test\n' >/tmp/p/DEBIAN/control
dpkg-deb -b /tmp/p /tmp/ubuntu >/dev/null
(cd /tmp/ubuntu; apt-ftparchive packages . > Packages)
echo 'deb [trusted=yes] file:/tmp/ubuntu ./' >/etc/apt/sources.list.d/extra.list
for name in luma-desktop $([ "${TEST_OS:-}" != 1 ] || echo luma-os); do
  printf 'Package: %s\nVersion: 3\nArchitecture: all\nDepends: luma-test-extra\nMaintainer: Lab <a@example.org>\nDescription: test\n' "$name" >/tmp/p/DEBIAN/control
  dpkg-deb -b /tmp/p /tmp/archive/apt-testing >/dev/null
done
index /tmp/archive/apt-testing
code=0; "$helper" --install 3 >/dev/null || code=$?
test "$code" = 12
grep -q 'Failed to fetch' /var/log/luma-update.log
python3 -m http.server 18083 -b 127.0.0.1 -d /tmp/archive >/tmp/http.log 2>&1 &
server=$!
sleep .5
"$helper" --development >/dev/null
code=0; "$helper" --install 3 >/dev/null || code=$?
test "$code" = 11
grep -q luma-test-extra /var/log/luma-update.log
test "$(dpkg-query -W -f='${Version}' luma-desktop)" = 1
before=$(grep -c luma-desktop_3 /tmp/http.log)
test "$before" -gt 0
"$helper" --with-dependencies 3 --progress >/tmp/result
test "$before" = "$(grep -c luma-desktop_3 /tmp/http.log)"
grep '^progress ' /tmp/result | cut -d' ' -f2 >/tmp/percent
sort -nc /tmp/percent
test "$(tail -1 /tmp/percent)" = 99
test "$(wc -l </tmp/percent)" -gt 5
grep -q '^progress [0-9]* install$' /tmp/result
test "$(grep -v '^progress ' /tmp/result | sed -n '2p')" = 3
dpkg-query -W luma-test-extra >/dev/null
kill "$server"
echo "PASS signed channel switching, notes, version pin, new Ubuntu dependency without a second download, progress, offline reason, upgrade (OS=${TEST_OS:-0}), failed signature and offline rollback"
