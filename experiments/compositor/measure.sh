#!/bin/sh
# Already inside an isolated virtual session. Pass the PID(s) of the shell and compositor.
set -eu
[ "$#" -gt 0 ] || { echo "Se necesitan los PID del escritorio" >&2; exit 2; }
: "${XDG_RUNTIME_DIR:?}"
: "${WAYLAND_DISPLAY:?}"
base=$(cd "$(dirname "$0")" && pwd)
sampler="$base/../gpui/measurements/sample.py"
result=$(mktemp -d)
echo "$result"
cd "$result"
GDK_BACKEND=wayland GSK_RENDERER=gl gnome-calculator >calc.log 2>&1 &
calc=$!
trap 'kill "$calc" 2>/dev/null || true' EXIT
sleep 8
for run in 1 2 3; do
    python3 "$sampler" 60 "$@" "$calc" > "idle-$run.txt"
    cat "idle-$run.txt"
done
WAYLAND_DEBUG=client weston-simple-shm 2>frames.log &
client=$!
trap 'kill "$client" "$calc" 2>/dev/null || true' EXIT
sleep 3
for run in 1 2 3; do
    python3 "$sampler" 30 "$@" "$calc" "$client" > "active-$run.txt"
    cat "active-$run.txt"
done
python3 "$base/intervals.py" frames.log
