#!/usr/bin/env bash
# Login screen. standalone.sh prepares the runtime and the output. Ends with success only
# after a login. Any failure returns to luma-greeter, which opens the text login.
set -u
cd "$(dirname "$0")" || exit 1
rt=${XDG_RUNTIME_DIR:?}
server="" screen=""
cleanup() {
    trap - EXIT INT TERM HUP
    for p in "$screen" "$server"; do
        if [ -n "$p" ]; then
            kill "$p" 2>/dev/null
            # A frozen program must not keep the seat.
            for ((i=0; i<30; i++)); do kill -0 "$p" 2>/dev/null || break; sleep .1; done
            kill -9 "$p" 2>/dev/null
            wait "$p" 2>/dev/null
        fi
    done
    if [ -n "${LUMA_SOCKET:-}" ]; then rm -f "$LUMA_SOCKET" "$LUMA_SOCKET.lock"; fi
    rm -rf "$rt"
}
trap cleanup EXIT
trap 'exit 143' INT TERM HUP
if [ -d target/cursors/Luma ]; then
    export LUMA_CURSORS="$PWD/target/cursors/Luma/cursors" XCURSOR_THEME=Luma XCURSOR_SIZE=24
fi
# The compositor then leaves only the console shortcuts.
export LUMA_GREETER=1 LUMA_GREETER_READY="$rt/ready"
target/release/luma-compositor & server=$!
for ((i=0; i<200; i++)); do
    kill -0 "$server" 2>/dev/null || exit 1
    [ -S "$rt/luma-control" ] && [ -S "$rt/$WAYLAND_DISPLAY" ] && break
    sleep .05
done
[ -S "$rt/luma-control" ] || exit 1
../gpui/target/release/luma-gpui --greeter & screen=$!
# No picture after a while means that nobody can log in here.
( for ((i=0; i<${LUMA_GREETER_WAIT:-60}; i++)); do [ -e "$rt/ready" ] && exit 0; sleep 1; done; exit 1 ) & watch=$!
while :; do
    status=0
    wait -n -p child || status=$?
    case "${child:-}" in
        "$watch")
            if [ "$status" != 0 ]; then echo "The login screen did not appear." >&2; exit 1; fi ;;
        "$screen") screen=; kill "$watch" 2>/dev/null; exit "$status" ;;
        *) echo "The compositor ended with status $status." >&2; kill "$watch" 2>/dev/null; exit 1 ;;
    esac
done
