#!/bin/bash
#
# uninstall.sh — unload and remove the LaunchAgent (leaves your synced files).
#
set -euo pipefail

LABEL="com.dmix.osmo-sync"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"

launchctl unload "$PLIST" 2>/dev/null || true
rm -f "$PLIST"
echo "Removed $LABEL. Synced videos and config are untouched."
