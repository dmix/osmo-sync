#!/bin/bash
#
# install.sh — build the Rust binary, render the LaunchAgent, and load it.
#
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LABEL="com.dmix.osmo-sync"
AGENT_DIR="$HOME/Library/LaunchAgents"
PLIST="$AGENT_DIR/$LABEL.plist"
BINARY="$SCRIPT_DIR/target/release/osmo-sync"
CONFIG="$SCRIPT_DIR/osmo-sync.toml"
LOG="$SCRIPT_DIR/osmo-sync.launchd.log"

# First run: create the config from the example if missing.
if [[ ! -f "$CONFIG" ]]; then
  cp "$SCRIPT_DIR/osmo-sync.toml.example" "$CONFIG"
  echo "Created $CONFIG from example — edit it if you want."
fi

# Build the release binary.
echo "Building release binary…"
( cd "$SCRIPT_DIR" && cargo build --release )

mkdir -p "$AGENT_DIR"

sed -e "s#__BINARY_PATH__#$BINARY#g" \
    -e "s#__CONFIG_PATH__#$CONFIG#g" \
    -e "s#__WORKING_DIR__#$SCRIPT_DIR#g" \
    -e "s#__LOG_PATH__#$LOG#g" \
    "$SCRIPT_DIR/com.dmix.osmo-sync.plist.template" >"$PLIST"

# Reload cleanly.
launchctl unload "$PLIST" 2>/dev/null || true
launchctl load "$PLIST"

echo "Installed and loaded $LABEL"
echo "  plist:  $PLIST"
echo "  binary: $BINARY"
echo "  config: $CONFIG"
echo
echo "It will now sync automatically whenever the camera is plugged in."
echo "Test it right now with the card mounted:  $BINARY --config $CONFIG"
