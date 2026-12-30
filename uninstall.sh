#!/bin/sh
set -eu
rm -rf "$HOME/.local/share/idle-master-rs"
rm -f "$HOME/.local/share/icons/hicolor/256x256/apps/idle-master-rs.png"
rm -f "$HOME/.local/share/applications/idle-master-rs.desktop" "$HOME/.local/bin/idle-master-rs"
if [ "${1:-}" = "--purge" ]; then rm -rf "$HOME/.config/idle-master-rs"; fi
rm -f "$HOME/.local/bin/idle-master-rs-uninstall"
echo "Odinstalowano."
