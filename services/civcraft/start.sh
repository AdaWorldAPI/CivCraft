#!/bin/sh
# Keeps the game in $CIVCRAFT_DATA (/data without it) if something is mounted there. A new
# volume belongs to root, so this starts as root, hands the volume over and goes on as the
# user `civcraft`.
set -eu
data=${CIVCRAFT_DATA:-/data}
if mountpoint -q "$data"; then
    chown civcraft "$data"
    export CIVCRAFT_SAVE="$data/game.save"
fi
exec setpriv --reuid civcraft --regid civcraft --init-groups civcraft-service
