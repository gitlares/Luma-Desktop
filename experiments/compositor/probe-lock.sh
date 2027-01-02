#!/bin/sh
# Private, unprivileged test fixture. No host PAM configuration or accounts are changed.
set -eu
cd "$(dirname "$0")"
test "$(id -u)" != 0
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
mkdir "$d/pam"
cp /etc/pam.d/common-auth /etc/pam.d/common-account "$d/pam/"
cp ../../packaging/deb/luma-lock "$d/pam/"
touch "$d/pam/luma-test-only"
printf 'tester:x:%s:%s:Test:/tmp:/bin/bash\nroot:x:0:0:root:/root:/bin/bash\n' "$(id -u)" "$(id -g)" >"$d/passwd"
echo "tester:$(echo abcdef | openssl passwd -6 -stdin):20000:0:99999:7:::" >"$d/shadow"
bwrap --ro-bind / / --dev-bind /dev /dev --proc /proc --tmpfs /tmp \
    --ro-bind "$d/pam" /etc/pam.d --ro-bind "$d/passwd" /etc/passwd \
    --ro-bind "$d/shadow" /etc/shadow --bind "$d" /tmp/results \
    -- python3 -B probe-lock.py /tmp/results/frame
if [ -n "${LUMA_LOCK_CAPTURE:-}" ]; then cp "$d/frame" "$LUMA_LOCK_CAPTURE"; fi
