#!/usr/bin/env bash
# Use only a private, synthetic audio server, never the user's sound devices.
set -euo pipefail
cd "$(dirname "$0")/.."
export PULSE_RUNTIME_PATH
PULSE_RUNTIME_PATH=$(mktemp -d)
export PULSE_SERVER="unix:$PULSE_RUNTIME_PATH/meter"
pulseaudio -n --use-pid-file=no --exit-idle-time=-1 \
    -L "module-native-protocol-unix socket=$PULSE_RUNTIME_PATH/meter auth-anonymous=1" \
    -L "module-null-sink sink_name=meter_test rate=48000" \
    -L "module-sine sink=meter_test frequency=440" &
server=$!
trap 'kill "$server" 2>/dev/null || true; wait "$server" || true; rmdir "$PULSE_RUNTIME_PATH" || true' EXIT
for i in {1..50}; do
    [[ -S "$PULSE_RUNTIME_PATH/meter" ]] && break
    sleep 0.1
done
[[ $(pactl get-default-sink) == meter_test ]]
cargo test --locked --release -p audio-capture --test simulated_capture synthetic_application_stream -- --ignored
report=$(timeout 25 "${CARGO_TARGET_DIR:-target}/release/desktop" --output --access output --floating --seconds 5)
echo "$report"
grep -Eq 'Audio [1-9][0-9]* attempted +[1-9][0-9]* accepted +0 dropped' <<< "$report"
grep -Eq 'DSP [1-9][0-9]* hops' <<< "$report"
