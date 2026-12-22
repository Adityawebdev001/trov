#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "=== 1. Packaging metadata checks ==="
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate packaging/linux/in.codenosys.trov.desktop
  echo "  [OK] desktop-file-validate"
else
  echo "  [SKIP] desktop-file-validate not installed"
fi

if command -v appstreamcli >/dev/null 2>&1; then
  appstreamcli validate --no-net packaging/linux/in.codenosys.trov.metainfo.xml
  echo "  [OK] appstreamcli validate"
else
  echo "  [SKIP] appstreamcli not installed"
fi

echo "=== 2. Hallmark CSS lint ==="
SLOP_LINT="$HOME/.agents/skills/hallmark/scripts/sloplint.mjs"
if [[ -f "$SLOP_LINT" ]]; then
  node "$SLOP_LINT" src/styles/*.css
else
  echo "  [SKIP] sloplint.mjs not found at $SLOP_LINT"
fi

echo "=== 3. Frontend unit tests ==="
node --experimental-strip-types --test src/utils.test.ts

echo "=== 4. TypeScript + Vite production build ==="
npm run build

echo "=== 5. Rust unit & integration tests ==="
cargo test --manifest-path src-tauri/Cargo.toml --offline

echo "=== All Trov E2E checks passed ==="
