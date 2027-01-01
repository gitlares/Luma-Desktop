#!/usr/bin/env bash
# Measure an already running disposable HDMI lab. Never start or stop a session.
set -euo pipefail
cd "$(dirname "$0")"
log=$(realpath "${1:?pass the fresh session log}")
dest=${2:?pass a new archive directory}
card=${3:?pass the active lab DRM device}
test "$(cat /sys/class/tty/tty0/active)" = tty8
grep -q 'KMS flip confirmed' "$log"
rt=$(awk '/^Runtime /{print $2}' "$log")
panel=$(awk '/^Panel /{print $2}' "$log")
notes=$(awk '/^Notes /{print $2}' "$log")
server=$(awk '/^Compositor /{print $2}' "$log")
test -p "$rt/start-notes"
test -S "$rt/luma-control"
test -c "$card"
[[ $card =~ ^/dev/dri/card[0-9]+$ ]]
for pid in "$server" "$panel" "$notes"; do
    [[ $pid =~ ^[0-9]+$ ]]
    [[ $(ps -o tty= -p "$pid") == tty8 ]]
done
umask 077
mkdir "$dest"

measure() {
    local before
    for _ in 1 2 3; do
        before=$(grep -c '^flip ' "$log")
        sudo -n python3 -I ../gpui/measurements/sample.py 20 "$server" "$panel" "$notes"
        echo flips "$(( $(grep -c '^flip ' "$log") - before ))"
    done
}
capture() {
    test "$(cat /sys/class/tty/tty0/active)" = tty8
    test "$(cat "/proc/$server/comm")" = luma-compositor
    sudo -n timeout 5 ffmpeg -nostdin -hide_banner -loglevel warning -device "$card" \
        -f kmsgrab -i - -vf 'hwdownload,format=bgr0' -frames:v 1 -c:v png -f image2pipe - > "$dest/$1.png"
}
{
    echo empty
    measure
    capture empty
    python3 - "$rt" <<'PY'
import socket, sys
with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as control:
    control.sendto(b"show", sys.argv[1] + "/luma-control")
PY
    sleep 5
    test -S "$rt/luma-notes"
    echo notes
    measure
    capture notes
    python3 -u measure-effects.py "$log" --compare-renderers
    echo completed
} | tee "$dest/samples.txt"
