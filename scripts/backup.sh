#!/bin/sh
set -eu
DATA_DIR="${1:-./data}"
DEST="${2:-./backup}"
mkdir -p "$DEST"
cp -f "$DATA_DIR/rustpress.db" "$DEST/rustpress.db"
[ -f "$DATA_DIR/rustpress.db-wal" ] && cp -f "$DATA_DIR/rustpress.db-wal" "$DEST/rustpress.db-wal"
[ -f "$DATA_DIR/rustpress.db-shm" ] && cp -f "$DATA_DIR/rustpress.db-shm" "$DEST/rustpress.db-shm"
[ -d "$DATA_DIR/uploads" ] && cp -R "$DATA_DIR/uploads" "$DEST/uploads"
echo "Backup written to $DEST"
