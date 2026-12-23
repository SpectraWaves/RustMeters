#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/minimeters-wayland-test.XXXXXX)
chmod 700 "$XDG_RUNTIME_DIR"
trap 'test -z "${sway_pid:-}" || kill "$sway_pid" 2>/dev/null || true' EXIT
printf 'output HEADLESS-1 mode 1280x720\nseat seat0 fallback true\n' > "$XDG_RUNTIME_DIR/config"
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_HEADLESS_OUTPUTS=1
sway --unsupported-gpu -c "$XDG_RUNTIME_DIR/config" >target/sway-test.log 2>&1 &
sway_pid=$!
for i in $(seq 1 50); do
 for sock in "$XDG_RUNTIME_DIR"/sway-ipc*.sock; do
  if test -S "$sock"; then export SWAYSOCK="$sock"; break; fi
 done
 if test -n "${SWAYSOCK:-}"; then break; fi
 sleep 0.1
done
export WAYLAND_DISPLAY=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' -printf '%f\n' | head -1)
export MINIMETERS_TEST_OUTPUT=HEADLESS-1
swaymsg workspace 1 >/dev/null
cargo test -p window-dock --locked exclusive_zone_reserves_and_restores -- --ignored --nocapture
