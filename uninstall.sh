#!/usr/bin/env bash
set -euo pipefail

PREFIX_BIN="${XDG_BIN_HOME:-$HOME/.local/bin}"
PREFIX_DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
PREFIX_CONF="${XDG_CONFIG_HOME:-$HOME/.config}"

if [ -x "$PREFIX_BIN/catcursor" ]; then
    "$PREFIX_BIN/catcursor" --stop >/dev/null 2>&1 || true
fi

rm -f "$PREFIX_BIN/catcursor" \
      "$PREFIX_BIN/catcursor-ev" \
      "$PREFIX_BIN/catcursor-settings" \
      "$PREFIX_BIN/catcursor-toggle" \
      "$PREFIX_DATA/applications/catcursor.desktop" \
      "$PREFIX_DATA/applications/catcursor-settings.desktop" \
      "$PREFIX_DATA/icons/hicolor/scalable/apps/catcursor.svg" \
      "$PREFIX_CONF/autostart/catcursor.desktop"

update-desktop-database "$PREFIX_DATA/applications" 2>/dev/null || true
echo "CatCursor Linux removed."
echo "Note: remove CatCursor binds from ~/.config/hypr/custom.lua or hyprland.conf if you added them."
