#!/bin/sh
# Keeps the game in /data if something is mounted there. A new volume belongs to root, so this
# starts as root, hands the volume over and goes on as the user `civcraft`.
set -eu
if mountpoint -q /data; then
    chown civcraft /data
    export TABLE_SAVE=/data/table.save
fi
if [ -n "${RAILWAY_PUBLIC_DOMAIN:-}" ]; then
    export TABLE_ADDRESS="${TABLE_ADDRESS:-https://$RAILWAY_PUBLIC_DOMAIN}"
fi
exec setpriv --reuid civcraft --regid civcraft --init-groups civcraft-table
