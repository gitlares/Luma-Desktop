#!/bin/bash
# Run only inside the disposable Luma preview's private session bus.
set -euo pipefail
test -S "${XDG_RUNTIME_DIR:?}/preview.sock"
test -n "${DBUS_SESSION_BUS_ADDRESS:?}"
bus=org.freedesktop.Notifications
path=/org/freedesktop/Notifications
call() {
    local method=$1
    shift
    gdbus call --session --timeout 4 --dest "$bus" --object-path "$path" --method "$bus.$method" "$@"
}
call GetServerInformation | grep -q Luma
call GetCapabilities | grep -q body
tmp=$(mktemp)
gdbus monitor --session --dest "$bus" --object-path "$path" > "$tmp" &
monitor=$!
trap 'kill "$monitor" 2>/dev/null || true; rm -f "$tmp"' EXIT
sleep .4
id=$(notify-send -a Calendar -p -t 0 "Appointment" "Plan the release")
test "$id" -gt 0
next=$(notify-send -a Calendar -p -r "$id" -t 0 "Rescheduled" "Review at noon")
test "$id" = "$next"
call CloseNotification "$id"
short=$(notify-send -a Calendar -p -t 150 "Temporary")
sleep .45
grep -Eq "NotificationClosed.*uint32 $id, uint32 3" "$tmp"
grep -Eq "NotificationClosed.*uint32 $short, uint32 1" "$tmp"
if call CloseNotification "$short" 2>/dev/null; then exit 1; fi
echo "Verified D-Bus registration, replacement, close signals and expiration"
