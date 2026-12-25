#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release
out="$(pwd)/dist/linux"
mkdir -p "$out/themes" "$out/deploy"
cp -f target/release/rustpress "$out/rustpress"
cp -R themes/. "$out/themes/"
cp -R deploy/. "$out/deploy/"
cp deploy.md "$out/deploy.md"
echo "Linux artifact: $out/rustpress"
