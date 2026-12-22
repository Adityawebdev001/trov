#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

for cmd in Xvfb xdotool dbus-run-session; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Missing required command: $cmd" >&2
    exit 1
  fi
done

BIN_PATH="$ROOT_DIR/src-tauri/target/debug/trov"
if [[ ! -x "$BIN_PATH" ]]; then
  echo "=== Building debug binary ==="
  cargo build --manifest-path src-tauri/Cargo.toml --offline
fi

TMP_ROOT="$(mktemp -d)"
TMP_HOME="$TMP_ROOT/home"
TMP_CFG="$TMP_ROOT/config"
TMP_CACHE="$TMP_ROOT/cache"
TMP_RUN="$TMP_ROOT/run"
mkdir -p "$TMP_HOME/docs" "$TMP_CFG/trov" "$TMP_CACHE" "$TMP_RUN"
chmod 700 "$TMP_RUN"

cat > "$TMP_CFG/trov/config.json" <<EOF
{
  "roots": ["$TMP_HOME"],
  "excludes": [".cache", "node_modules", ".git"],
  "hide_to_tray": false,
  "shortcut": "Ctrl+Alt+Space",
  "include_hidden": true
}
EOF

echo "trov x11 e2e sample content" > "$TMP_HOME/docs/trov_e2e_sample.txt"
echo "# Notes" > "$TMP_HOME/docs/trov_e2e_notes.md"

XVFB_PID=""
APP_PID=""
DISPLAY_NUM=":98"
if [[ -e "/tmp/.X98-lock" ]]; then
  DISPLAY_NUM=":97"
fi

cleanup() {
  if [[ -n "$APP_PID" ]] && kill -0 "$APP_PID" 2>/dev/null; then
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
  fi
  if [[ -n "$XVFB_PID" ]] && kill -0 "$XVFB_PID" 2>/dev/null; then
    kill "$XVFB_PID" 2>/dev/null || true
    wait "$XVFB_PID" 2>/dev/null || true
  fi
  if command -v fusermount >/dev/null 2>&1; then
    fusermount -uz "$TMP_RUN/gvfs" 2>/dev/null || true
    fusermount -uz "$TMP_RUN/doc" 2>/dev/null || true
  fi
  rm -rf "$TMP_ROOT" 2>/dev/null || true
}
trap cleanup EXIT

echo "=== Starting isolated Xvfb on $DISPLAY_NUM ==="
Xvfb "$DISPLAY_NUM" -screen 0 1280x800x24 >/dev/null 2>&1 &
XVFB_PID=$!
sleep 1

echo "=== Launching Trov in isolated X11 + D-Bus session ==="
env -i \
  PATH="$PATH" \
  HOME="$TMP_HOME" \
  XDG_CONFIG_HOME="$TMP_CFG" \
  XDG_CACHE_HOME="$TMP_CACHE" \
  XDG_RUNTIME_DIR="$TMP_RUN" \
  DISPLAY="$DISPLAY_NUM" \
  LIBGL_ALWAYS_SOFTWARE=1 \
  WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  WEBKIT_DISABLE_COMPOSITING_MODE=1 \
  dbus-run-session -- "$BIN_PATH" >"$TMP_ROOT/trov.log" 2>&1 &
APP_PID=$!

FOUND_WINDOW=0
FOUND_CACHE=0
for _ in $(seq 1 30); do
  if ! kill -0 "$APP_PID" 2>/dev/null; then
    echo "  [FAIL] Trov exited prematurely. Log:"
    cat "$TMP_ROOT/trov.log"
    exit 1
  fi
  WIN_ID="$(DISPLAY="$DISPLAY_NUM" xdotool search --name "Trov" 2>/dev/null | head -n 1 || true)"
  if [[ -n "$WIN_ID" ]]; then
    FOUND_WINDOW=1
  fi
  if [[ -s "$TMP_CACHE/trov/index_v3.bin" ]]; then
    FOUND_CACHE=1
  fi
  if [[ "$FOUND_WINDOW" -eq 1 && "$FOUND_CACHE" -eq 1 ]]; then
    break
  fi
  sleep 0.5
done

if [[ "$FOUND_WINDOW" -ne 1 ]]; then
  echo "  [FAIL] Trov window did not appear on $DISPLAY_NUM. Log:"
  cat "$TMP_ROOT/trov.log"
  exit 1
fi
echo "  [OK] Trov window mapped on $DISPLAY_NUM"

if [[ "$FOUND_CACHE" -ne 1 ]]; then
  echo "  [FAIL] Trov cache file not created at $TMP_CACHE/trov/index_v3.bin. Log:"
  cat "$TMP_ROOT/trov.log"
  exit 1
fi
echo "  [OK] Trov index cache created ($TMP_CACHE/trov/index_v3.bin)"

echo "=== Isolated X11 E2E passed ==="
