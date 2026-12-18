#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

BIN_SRC="${1:-$REPO_ROOT/src-tauri/target/release/trov}"
if [[ ! -x "$BIN_SRC" ]]; then
  echo "Error: compiled binary not found at $BIN_SRC"
  echo "Build it first with: cargo build --release --manifest-path src-tauri/Cargo.toml"
  exit 1
fi

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_32="$HOME/.local/share/icons/hicolor/32x32/apps"
ICON_128="$HOME/.local/share/icons/hicolor/128x128/apps"
ICON_256="$HOME/.local/share/icons/hicolor/256x256/apps"
META_DIR="$HOME/.local/share/metainfo"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_32" "$ICON_128" "$ICON_256" "$META_DIR"

install -m 755 "$BIN_SRC" "$BIN_DIR/trov"
install -m 644 "$SCRIPT_DIR/in.codenosys.trov.desktop" "$APP_DIR/in.codenosys.trov.desktop"
install -m 644 "$SCRIPT_DIR/in.codenosys.trov.metainfo.xml" "$META_DIR/in.codenosys.trov.metainfo.xml"
install -m 644 "$REPO_ROOT/src-tauri/icons/32x32.png" "$ICON_32/trov.png"
install -m 644 "$REPO_ROOT/src-tauri/icons/128x128.png" "$ICON_128/trov.png"
install -m 644 "$REPO_ROOT/src-tauri/icons/128x128@2x.png" "$ICON_256/trov.png"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Installed Trov to $BIN_DIR/trov and registered desktop launcher."
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "Note: add $BIN_DIR to your PATH to launch 'trov' from any terminal." ;;
esac
