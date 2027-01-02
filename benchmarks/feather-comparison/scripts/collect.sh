#!/bin/bash
# Copy only counters, device identifiers, timings and the specified test captures.
set -euo pipefail
mkdir -p results/raw screenshots
for tag in "$@";do
    [[ "$tag" =~ ^[fl][a-z0-9-]+$ ]]
    d="results/raw/$tag"
    mkdir -p "$d"
    ssh -n MagnoliaLocal "cd ~/Luma-chatgpt/.live/term/fbench1/runs/$tag && tar -cf - hardware.json samples.jsonl \$(test ! -f activity.jsonl || echo activity.jsonl)" |tar xf - -C "$d"
    ssh -n MagnoliaLocal "cd ~/Luma-chatgpt/.live/term/fbench1/runs/$tag && grep -H '^draw [0-9]' client-*.log 2>/dev/null || :" >"$d/draw.txt"
    for p in "$d"/*;do [[ $p != *.gz ]] || continue; if test -s "$p";then gzip -nf "$p";else unlink "$p";fi;done
done
