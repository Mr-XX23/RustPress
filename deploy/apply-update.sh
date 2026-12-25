#!/bin/sh
set -eu
INSTALL_DIR="${INSTALL_DIR:-/opt/rustpress}"
DATA_DIR="${DATA_DIR:-/var/lib/rustpress}"
STAGED="$DATA_DIR/updates/rustpress"
if [ ! -f "$STAGED" ]; then
  echo "No staged update at $STAGED" >&2
  exit 1
fi
systemctl stop rustpress
install -m 0755 "$STAGED" "$INSTALL_DIR/rustpress"
systemctl start rustpress
echo "Replaced $INSTALL_DIR/rustpress and started rustpress"
