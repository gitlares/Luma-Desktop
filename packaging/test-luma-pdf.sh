#!/bin/bash
# Run only in an empty throwaway Ubuntu container with CUPS and the package
# files installed. Supply the path to a readable, synthetic PDF.
set -euo pipefail
test -f /.dockerenv && test "${LUMA_DISPOSABLE:-}" = 1 && test "$(id -u)" = 0 || exit 2
export CUPS_SERVER=/run/cups/cups.sock LC_ALL=C
test -x /usr/lib/luma/setup-pdf
test ! -e /var/lib/luma/pdf-queue
if lpstat -v Luma-PDF >/dev/null 2>&1; then exit 2; fi
source=$(realpath "$1")
test "$(head -c 5 "$source")" = '%PDF-'
before=$(lpstat -d)
for user in lumaone lumatwo; do useradd -m "$user"; done
/usr/lib/luma/setup-pdf
/usr/lib/luma/setup-pdf
test "$(lpstat -v Luma-PDF)" = 'device for Luma-PDF: lumapdf:/'
test "$(lpstat -d)" = "$before"
for user in lumaone lumatwo lumaone; do
    runuser -u "$user" -- lp -d Luma-PDF -t Informe.pdf "$source"
done
for attempt in {1..50}; do
    test -f '/home/lumaone/PDF/Informe (2).pdf' && break
    sleep .1
done
for user in lumaone lumatwo; do
    file=/home/$user/PDF/Informe.pdf
    test "$(stat -c '%U %a' "$file")" = "$user 600"
    cmp "$source" "$file"
done
cmp "$source" '/home/lumaone/PDF/Informe (2).pdf'
if runuser -u lumatwo -- lp -U lumaone -d Luma-PDF "$source" </dev/null; then
    exit 1
fi
test ! -e '/home/lumaone/PDF/Informe (3).pdf'
/usr/lib/luma/setup-pdf remove
if lpstat -v Luma-PDF >/dev/null 2>&1; then exit 1; fi
cmp "$source" '/home/lumaone/PDF/Informe.pdf'
echo 'Luma PDF local queue checks passed.'
