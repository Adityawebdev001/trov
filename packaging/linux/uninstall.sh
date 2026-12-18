#!/usr/bin/env bash
set -euo pipefail

rm -f "$HOME/.local/bin/trov"
rm -f "$HOME/.local/share/applications/in.codenosys.trov.desktop"
rm -f "$HOME/.local/share/metainfo/in.codenosys.trov.metainfo.xml"
rm -f "$HOME/.local/share/icons/hicolor/32x32/apps/trov.png"
rm -f "$HOME/.local/share/icons/hicolor/128x128/apps/trov.png"
rm -f "$HOME/.local/share/icons/hicolor/256x256/apps/trov.png"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

echo "Removed Trov binary and desktop entry from ~/.local."
echo "User config (~/.config/trov) and cache (~/.cache/trov) were kept."
