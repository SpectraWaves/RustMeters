#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked -p desktop
bin="${CARGO_TARGET_DIR:-target}/release/desktop"
mkdir -p dist
name="audio-meter-linux-$(uname -m)"
install -m755 "$bin" "dist/$name"
tar --owner=0 --group=0 --mode=0755 -C dist -czf "dist/$name.tar.gz" "$name"
echo "Built dist/$name.tar.gz"
bash scripts/build-vst3.sh
