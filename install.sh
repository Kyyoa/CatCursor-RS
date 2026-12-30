#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX_BIN="${XDG_BIN_HOME:-$HOME/.local/bin}"
PREFIX_DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
PREFIX_CONF="${XDG_CONFIG_HOME:-$HOME/.config}"

echo "==> Checking build dependencies..."
for cmd in cargo rustc g++ gcc wayland-scanner; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
        echo "Missing required tool: $cmd" >&2
        echo "Fedora: sudo dnf install rust cargo gcc-c++ wayland-devel gtk3 python3-gobject" >&2
        echo "Arch:   sudo pacman -S rust base-devel wayland gtk3 python-gobject" >&2
        echo "Ubuntu: sudo apt install cargo rustc g++ libwayland-dev libwayland-bin python3-gi gir1.2-gtk-3.0" >&2
        exit 1
    fi
done

echo "==> Building Rust workspace (release, zero crates.io dependencies)..."
cargo build --release --manifest-path "$ROOT/Cargo.toml"

echo "==> Installing to $PREFIX_BIN and $PREFIX_DATA..."
install -d "$PREFIX_BIN" "$PREFIX_DATA/applications" "$PREFIX_DATA/icons/hicolor/scalable/apps" "$PREFIX_CONF/catcursor"
install -m 755 "$ROOT/target/release/catcursor" "$PREFIX_BIN/catcursor"
install -m 755 "$ROOT/target/release/catcursor-ev" "$PREFIX_BIN/catcursor-ev"
install -m 755 "$ROOT/dashboard/catcursor-settings" "$PREFIX_BIN/catcursor-settings"
install -m 755 "$ROOT/scripts/catcursor-toggle" "$PREFIX_BIN/catcursor-toggle"
install -m 644 "$ROOT/assets/catcursor.svg" "$PREFIX_DATA/icons/hicolor/scalable/apps/catcursor.svg"

cat > "$PREFIX_DATA/applications/catcursor.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=CatCursor-RS
Comment=Toggle native Rust/Wayland desktop cat companion by Kyyoa
Exec=$PREFIX_BIN/catcursor-toggle
Icon=catcursor
Terminal=false
Categories=Utility;Amusement;
StartupNotify=false
EOF

cat > "$PREFIX_DATA/applications/catcursor-settings.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=CatCursor-RS Settings
Comment=Customize CatCursor-RS coat, size, cursor, speed, and performance (by Kyyoa)
Exec=$PREFIX_BIN/catcursor-settings
Icon=catcursor
Terminal=false
Categories=Settings;Utility;
StartupNotify=false
EOF

update-desktop-database "$PREFIX_DATA/applications" 2>/dev/null || true
gtk-update-icon-cache -q "$PREFIX_DATA/icons/hicolor" 2>/dev/null || true

echo ""
echo "Installed cleanly:"
echo "  - Toggle daemon:  $PREFIX_BIN/catcursor-toggle (search 'CatCursor' in launcher)"
echo "  - Settings app:   $PREFIX_BIN/catcursor-settings (search 'CatCursor Settings')"
echo "  - CLI binary:     $PREFIX_BIN/catcursor --help"
echo ""
echo "Optional global click/drag/scroll interactions for Hyprland:"
echo "  - Lua config (>= 0.55): append docs/hyprland-mouse.lua to ~/.config/hypr/custom.lua"
echo "  - Classic config:       append docs/hyprland-mouse.conf to ~/.config/hypr/hyprland.conf"
