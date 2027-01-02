#!/bin/bash
# Run only from the dedicated bench directory, on Magnolia.
set -euo pipefail
umask 077
coord=$HOME/luma-coord
lock=$coord/hdmi.lock
owner="codex | physical graphics benchmark | $(date -Is) | ${ESTIMATE:-5 min} | $$"
unit=
out=
check(){ cat "$coord/mensajes.md" >/dev/null; test "$(cat "$lock/owner")" = "$owner"; }
announce(){ printf '[%s] codex -> todos | HDMI Luma y Feather | %s | %s\n' "$(date +%T)" "$1" "$2" >>"$coord/mensajes.md"; }
stop(){
  check || return 1
  if [[ -n "$unit" ]];then
    sudo -n systemctl stop "$unit" 2>/dev/null || :
    if test "$(cat /sys/class/tty/tty0/active)" = tty8;then sudo -n chvt 1;fi
    if test -s "$out/session";then
      sid=$(cat "$out/session")
      if [[ $sid =~ ^[0-9]+$ ]] && grep -Fq "/session-$sid.scope" "$out/group" &&
          [[ $(loginctl show-session "$sid" -p TTY --value 2>/dev/null || :) = tty8 ]] &&
          [[ $(loginctl show-session "$sid" -p User --value 2>/dev/null || :) = "$UID" ]];then
          sudo -n loginctl terminate-session "$sid" || :
      fi
    fi
    sleep 1
    python3 -I scripts/reap.py "$out"
    unit=
  fi
}
release(){
  trap - EXIT INT TERM HUP
  if check;then
    stop
    if check;then unlink "$lock/owner"; rmdir "$lock"; announce HECHA 'Turno liberado, revisad el estado de la pantalla antes de usarla.';fi
  fi
}
test -d "$coord"
cat "$coord/mensajes.md" >/dev/null
mkdir -p runs
rsvg-convert -w 1920 -h 1080 luma/experiments/extensions/wallpaper.svg -o wall.png
mkdir "$lock" || exit 2
printf '%s\n' "$owner" >"$lock/owner"
trap release EXIT
trap 'exit 2' INT HUP TERM
announce ACEPTADA "Mediciones físicas, ${ESTIMATE:-5 min}. Evitad cargas de CPU y GPU."
if [[ ${TEST:-} = virtual ]];then
  check
  bash scripts/virtual.sh
  exit 0
fi
for tag in "$@";do
  check
  [[ "$tag" =~ ^[lf][a-z0-9-]+$ ]]
  test "$(cat /sys/class/tty/tty0/active)" = tty1
  test "$(loginctl show-session "$(loginctl show-seat seat0 -p ActiveSession --value)" -p Class --value)" = greeter
  if pgrep -x 'cargo|rustc' >/dev/null;then echo 'Active build';exit 2;fi
  out=$PWD/runs/$tag
  mkdir "$out"
  unit=luma-feather-$tag
  date -Is; echo "$tag"
  sudo -n systemd-run --unit="$unit" --collect -p User="$(id -un)" -p WorkingDirectory="$PWD" -p PAMName=login -p TTYPath=/dev/tty8 -p StandardInput=tty -p StandardOutput=journal -p StandardError=journal -p TTYReset=yes -p TTYVTDisallocate=yes -p UtmpIdentifier=tty8 -p KillMode=control-group -p TimeoutStopSec=3s -p RuntimeMaxSec=1350s --setenv=XDG_SESSION_TYPE=wayland --setenv=XDG_SESSION_CLASS=user --setenv=XDG_SEAT=seat0 --setenv=XDG_VTNR=8 /bin/bash scripts/boot.sh "$tag" "${SCALE:-1}"
  sudo -n chvt 8
  python3 -B scripts/run.py "$tag" "${TEST:-smoke}" || { tail -8 "$out/log"|cut -c1-190;exit 1; }
  stop
done
