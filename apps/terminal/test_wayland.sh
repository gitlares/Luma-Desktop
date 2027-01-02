#!/bin/sh
# Run inside a disposable Wayland session. No compositor-specific control socket.
set -eu
: "${WAYLAND_DISPLAY:?Start a Wayland session first}"
bin=${1:-./target/compact/luma-terminal}
test -x "$bin"
home=$(mktemp -d)
trap 'rm -rf -- "$home"' EXIT
cat >"$home/.bash_profile" <<'PROFILE'
test -t 0 && test -t 1 && stty size > "$HOME/geometry"
printf '\033[36mTerminal integration test\033[0m\n'
sleep 1
exit
PROFILE
unset LUMA_LANGUAGE LUMA_NATIVE_TERMINAL LUMA_CONTROL LUMA_PANEL
HOME="$home" SHELL=/bin/bash XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" \
    XDG_CACHE_HOME="$home/cache" timeout 15 "$bin"
awk 'NF==2 && $1>0 && $2>0{ok=1} END{exit !ok}' "$home/geometry"
echo "PASS: standalone Wayland launch, interactive PTY and exit"
