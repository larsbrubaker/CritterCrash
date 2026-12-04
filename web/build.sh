#!/usr/bin/env bash
# Builds the browser game: crates/obliterhex-web compiled to wasm with wasm-pack, into web/pkg
# beside index.html. Serve the web/ folder with any static file server to play it, for example
# `python3 -m http.server -d web 8080`, and open http://localhost:8080 (on a phone on the same
# network, http://<this computer's address>:8080).
#
# Usage: web/build.sh [--dev]
#   --dev   a debug build: quicker to make, larger and slower to run
# Needs wasm-pack (`cargo install wasm-pack`).
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v wasm-pack >/dev/null 2>&1; then
  echo "wasm-pack is not installed: cargo install wasm-pack" >&2
  exit 1
fi

if [ "${1:-}" = "--dev" ]; then
  wasm-pack build crates/obliterhex-web --dev --target web --out-dir ../../web/pkg --no-typescript
else
  # --no-opt: wasm-opt made the compressed download larger in our sibling apps' measurements,
  # and the wasm-release profile (root Cargo.toml) already optimizes for size.
  wasm-pack build crates/obliterhex-web --profile wasm-release --no-opt --target web \
    --out-dir ../../web/pkg --no-typescript
fi
rm -f web/pkg/.gitignore web/pkg/package.json
echo "Built web/pkg. Serve the web/ folder to play: python3 -m http.server -d web 8080"
