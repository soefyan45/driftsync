#!/usr/bin/env bash
# Install the release build for the current user (no sudo):
# binary in ~/.local/bin, launcher + icons so the dock/app grid show the driftsync icon.
# Run `cargo tauri build` first. The window's WM_CLASS / Wayland app id is "driftsync",
# so the launcher must be named driftsync.desktop.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
bin="$root/src-tauri/target/release/driftsync"
icons="$root/src-tauri/icons"
data="${XDG_DATA_HOME:-$HOME/.local/share}"

[ -x "$bin" ] || { echo "missing $bin: run 'cargo tauri build' first" >&2; exit 1; }

install -Dm755 "$bin" "$HOME/.local/bin/driftsync"
install -Dm644 "$icons/32x32.png" "$data/icons/hicolor/32x32/apps/driftsync.png"
install -Dm644 "$icons/128x128.png" "$data/icons/hicolor/128x128/apps/driftsync.png"
install -Dm644 "$icons/128x128@2x.png" "$data/icons/hicolor/256x256/apps/driftsync.png"
install -Dm644 "$icons/icon.png" "$data/icons/hicolor/512x512/apps/driftsync.png"

install -d "$data/applications"
cat >"$data/applications/driftsync.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=driftsync
Comment=Back up folders to Google Drive with rclone
Exec=$HOME/.local/bin/driftsync
Icon=driftsync
Terminal=false
Categories=Utility;
StartupWMClass=driftsync
EOF

command -v update-desktop-database >/dev/null && update-desktop-database -q "$data/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$data/icons/hicolor" 2>/dev/null || true
echo "installed: ~/.local/bin/driftsync, $data/applications/driftsync.desktop, icons"
