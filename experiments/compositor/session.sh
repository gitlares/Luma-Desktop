#!/usr/bin/env bash
# Lab launcher. Keep clients alive when the panel needs to be replaced.
set -eu
cd "$(dirname "$0")"
rt=${XDG_RUNTIME_DIR:?}
gui=../gpui/target/release/luma-gpui
display=${WAYLAND_DISPLAY:-wayland-luma}
server= panel= notes=
. ./wallpaper.sh
stop_children() {
    for p in "$panel" "$notes" "$server"; do
        if [[ -n "$p" ]]; then kill "$p" 2>/dev/null || :; fi
    done
    # A bare wait can loop on a stale job after an interrupted wait -n.
    # Reap each tracked child once, including the pending Notes FIFO reader.
    for p in "$panel" "$notes" "$server"; do
        if [[ -n "$p" ]]; then wait "$p" 2>/dev/null || :; fi
    done
    server= panel= notes=
}
cleanup() {
    trap - EXIT INT TERM HUP
    stop_children
    if [[ -n "${LUMA_PDF_SOCKET:-}" && "$(readlink "$LUMA_PDF_SOCKET" || :)" = "$rt/luma-pdf.sock" ]]; then
        rm -f "$LUMA_PDF_SOCKET"
    fi
    rm -f "$rt/luma-pdf.sock" "$rt/luma-print.sock"
    rm -f "$rt"/{wall.png,wall.rgba,"$display","$display.lock",luma-control,lab-input,luma-panel,luma-notes,luma-settings,start-notes,open-apps,wall-top.raw,join-network,notes-text,notes-text.tmp,systemd,displays,displays.tmp,output-size}
    rm -f "$rt"/{wall-active,wall-active.tmp,wall-reply,preview-*.png,next-*.rgba,sized-*.rgba}
    if [[ -n "${LUMA_SOCKET:-}" ]]; then
        # Another compositor may already have taken over the released name.
        flock -n "$LUMA_SOCKET.lock" rm -f "$LUMA_SOCKET" "$LUMA_SOCKET.lock" || :
    fi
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
start_server() {
    # Mesa device selection may otherwise connect back to our unserviced socket.
    if [[ "${LUMA_VULKAN_LAB:-}" == 1 ]]; then
        env -u WAYLAND_DISPLAY target/release/luma-compositor &
    else
        target/release/luma-compositor &
    fi
    server=$!
    started=$SECONDS
    for ((i=0; i<200; i++)); do
        kill -0 "$server" 2>/dev/null || return 0
        [[ -S "$rt/luma-control" && -S "$rt/$display" ]] && break
        sleep .05
    done
}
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
offer_notes() {
    rm -f "$rt/start-notes"
    mkfifo -m 600 "$rt/start-notes"
    (
        read -r request <"$rt/start-notes"
        [[ "$request" == show ]] || exit 1
        rm -f "$rt/start-notes"
        exec "$gui" --notes
    ) & notes=$!
    echo "Notes $notes"
}
# The compositor lists Luma's open apps in open-apps once it is running.
# Clients cannot outlive their display connection, so start them again.
recover() {
    local ran=$((SECONDS - started))
    if [[ -f "$rt/open-apps" ]]; then
        # An app that brings the session down at once must not do it again.
        reopen=
        if (( ran >= 10 )); then reopen=$(<"$rt/open-apps"); fi
        worked=1
    elif [[ -z "$worked" ]]; then
        return 1
    fi
    if (( ran >= 60 )); then failures=0; fi
    if (( ++failures > 3 )); then
        echo "Compositor restart limit reached." >&2
        return 1
    fi
    echo "Compositor failed with status $1. Restart $failures of 3." >&2
    stop_children
    # A stale socket must not pass for a ready compositor. Keep the lock and the link.
    rm -f "${LUMA_SOCKET:-$rt/$display}"
    rm -f "$rt"/{luma-control,lab-input,luma-settings,start-notes,open-apps}
    if [[ -n "${LUMA_WALLPAPER_SIZE:-}" ]]; then
        # The display may have changed since the session began.
        size=$LUMA_WALLPAPER_SIZE
        if [[ -s "$rt/output-size" ]]; then size=$(<"$rt/output-size"); fi
        luma_prepare_wallpaper "$rt" "$size" || echo "Wallpaper unavailable." >&2
    fi
    sleep 0.3
    if [[ -n "${LUMA_DIRECT:-}" ]]; then export LUMA_RECOVERY=1; fi
    start_server
    echo "Compositor $server"
    start_panel
    case "$reopen" in
        *N*) start_notes ;;
        *) if [[ "$mode" != --shell-only ]]; then offer_notes; fi ;;
    esac
    if [[ "$reopen" == *F* ]]; then "$gui" --finder & fi
    if [[ "$reopen" == *S* ]]; then "$gui" --settings & fi
}
mode=${1:-}
start_server
kill -0 "$server" && test -S "$rt/luma-control" || exit 1
start_panel
case "$mode" in
    --shell-only) ;;
    --on-demand) offer_notes ;;
    *) start_notes ;;
esac
echo "Compositor $server"
panel_retries=0 notes_retries=0 failures=0 worked= reopen=
while :; do
    status=0
    wait -n -p child || status=$?
    [[ -n "${child:-}" ]] || exit "$status"
    case "$child" in
        "$server")
            server=
            # A clean exit or a request to stop ends the session.
            case "$status" in 0|129|130|143) exit "$status" ;; esac
            # After the display was ready, a failure must go to the login manager.
            # Never offer an interactive rollback prompt inside a failed lock.
            recover "$status" || exit 125 ;;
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
