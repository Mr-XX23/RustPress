#!/bin/sh
set -eu
DATA_DIR="${1:-./data}"
BACKUP="${2:-./backup}"
mkdir -p "$DATA_DIR"
cp -f "$BACKUP/rustpress.db" "$DATA_DIR/rustpress.db"
if [ -f "$BACKUP/rustpress.db-wal" ]; then cp -f "$BACKUP/rustpress.db-wal" "$DATA_DIR/rustpress.db-wal"; else rm -f "$DATA_DIR/rustpress.db-wal"; fi
if [ -f "$BACKUP/rustpress.db-shm" ]; then cp -f "$BACKUP/rustpress.db-shm" "$DATA_DIR/rustpress.db-shm"; else rm -f "$DATA_DIR/rustpress.db-shm"; fi
if [ -d "$BACKUP/uploads" ]; then rm -rf "$DATA_DIR/uploads"; cp -R "$BACKUP/uploads" "$DATA_DIR/uploads"; fi
echo "Restored backup into $DATA_DIR"
