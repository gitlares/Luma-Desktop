#!/usr/bin/env bash
# Lab launcher. Keep clients alive when the panel needs to be replaced.
set -eu
cd "$(dirname "$0")"
rt=${XDG_RUNTIME_DIR:?}
gui=../gpui/target/release/luma-gpui
server= panel= notes=
cleanup() {
    trap - EXIT INT TERM HUP
    for p in "$panel" "$notes" "$server"; do
        if [[ -n "$p" ]]; then kill "$p" 2>/dev/null || :; fi
    done
    # A bare wait can loop on a stale job after an interrupted wait -n.
    # Reap each tracked child once, including the pending Notes FIFO reader.
    for p in "$panel" "$notes" "$server"; do
        if [[ -n "$p" ]]; then wait "$p" 2>/dev/null || :; fi
    done
    rm -f "$rt"/{wall.png,wall.rgba,wayland-luma,wayland-luma.lock,luma-control,lab-input,luma-panel,luma-notes,luma-settings,start-notes}
    rm -f "$rt"/{wall-active,wall-active.tmp,wall-reply,preview-*.png,next-*.rgba}
    rmdir "$rt" 2>/dev/null || :
}
trap cleanup EXIT
trap 'exit 0' INT TERM HUP
# One theme for the compositor and for apps that still draw their own pointer.
themes=$PWD/target/cursors
if [[ -d "$themes/Luma" ]]; then
    export LUMA_CURSORS="$themes/Luma/cursors" XCURSOR_THEME=Luma XCURSOR_SIZE=24
    export XCURSOR_PATH="$themes:${XCURSOR_PATH:-$HOME/.icons:/usr/share/icons}"
else
    echo "Run tools/build_cursors.py for the Luma pointers. Using the plain arrow." >&2
fi
# Mesa device selection may otherwise connect back to our unserviced socket.
if [[ "${LUMA_VULKAN_LAB:-}" == 1 ]]; then
    env -u WAYLAND_DISPLAY target/release/luma-compositor &
else
    target/release/luma-compositor &
fi
server=$!
for ((i=0; i<200; i++)); do
    kill -0 "$server" || exit 1
    [[ -S "$rt/luma-control" && -S "$rt/wayland-luma" ]] && break
    sleep .05
done
test -S "$rt/luma-control"
start_panel() {
    rm -f "$rt/luma-panel"
    "$gui" --panel & panel=$!
    echo "Panel $panel"
}
start_notes() {
    rm -f "$rt/luma-notes"
    "$gui" --notes & notes=$!
    echo "Notes $notes"
}
start_panel
case "${1:-}" in
    --shell-only) ;;
    --on-demand)
        mkfifo -m 600 "$rt/start-notes"
        (
            read -r request <"$rt/start-notes"
            [[ "$request" == show ]] || exit 1
            rm -f "$rt/start-notes"
            exec "$gui" --notes
        ) & notes=$!
        echo "Notes $notes" ;;
    *) start_notes ;;
esac
echo "Compositor $server"
panel_retries=0 notes_retries=0
while :; do
    status=0
    wait -n -p child || status=$?
    [[ -n "${child:-}" ]] || exit "$status"
    case "$child" in
        "$server") server=; exit "$status" ;;
        "$panel")
            panel=
            if (( ++panel_retries <= 3 )); then
                sleep 0.3
                start_panel
            else
                echo "Panel restart limit reached. Keeping clients alive." >&2
            fi ;;
        "$notes")
            notes=
            if (( ++notes_retries <= 2 )); then
                sleep 0.3
                start_notes
            else
                echo "Notes restart limit reached." >&2
            fi ;;
    esac
done
