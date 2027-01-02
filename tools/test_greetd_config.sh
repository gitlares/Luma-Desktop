#!/bin/sh
# Check how the login manager is configured. Runs as root in a throwaway container:
# docker run --rm -v "$PWD:/src:ro" ubuntu:26.04 sh /src/tools/test_greetd_config.sh
set -eu
files=/src/packaging/os/files
[ -f /.dockerenv ] || { echo "Run this in a container." >&2; exit 1; }
mkdir -p /etc/greetd /usr/sbin
cp "$files/etc/greetd/luma.toml" /etc/greetd/luma.toml
install -m755 "$files/usr/bin/luma-greeter" /usr/bin/luma-greeter
printf '#!/bin/sh\necho "$2" >/tmp/used\n' >/usr/sbin/greetd; chmod +x /usr/sbin/greetd
useradd -m ana; useradd -m luma
start() { rm -f /run/luma-greetd.toml; "$files/usr/lib/luma/start-greetd"; used=$(cat /tmp/used); }
check() { if ! eval "$2"; then echo "FAILED: $1"; cat "$used"; exit 1; fi; echo "ok: $1"; }
auto() { sed -n '/^\[initial_session\]/,$ s/^user = "\(.*\)"/\1/p' "$used"; }
start; check "graphical login" 'grep -q luma-greeter "$used" && ! grep -q tuigreet "$used" && [ -z "$(auto)" ]'
printf '\n[initial_session]\ncommand = "/usr/bin/luma-session"\nuser = "luma"\n' >>/etc/greetd/luma.toml
start; check "live media keeps its automatic login" '[ "$(auto)" = luma ]'
"$files/usr/lib/luma/set-autologin" ana
start; check "the chosen account replaces it" '[ "$(auto)" = ana ] && [ "$(grep -c initial_session "$used")" = 1 ]'
"$files/usr/lib/luma/set-autologin" -
start; check "off removes it" '[ -z "$(auto)" ] && grep -q default_session "$used" && grep -q "vt = 7" "$used"'
for bad in root nobody missing 'a;b' '../x' 'a"b'; do
    if "$files/usr/lib/luma/set-autologin" "$bad" 2>/dev/null; then echo "FAILED: accepted $bad"; exit 1; fi
done; echo "ok: rejects other names"
echo 'x"; evil' >/etc/luma/autologin
start; check "a damaged file means no automatic login" '[ -z "$(auto)" ]'
userdel ana; echo ana >/etc/luma/autologin
start; check "a deleted account does not log in" '[ -z "$(auto)" ]'
rm /usr/bin/luma-greeter
start; check "without the login screen the original file is used" '[ "$used" = /etc/greetd/luma.toml ]'
