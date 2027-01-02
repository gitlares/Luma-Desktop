#!/bin/bash
set -euo pipefail
mkdir -p screenshots
for shot in "$@";do
  [[ "$shot" =~ ^[fl][a-z0-9-]+/[a-z0-9-]+$ ]]
  ssh -n MagnoliaLocal "cd ~/Luma-chatgpt/.live/term/fbench1/runs && cat $shot.png" >"screenshots/${shot//\//-}.png"
done
