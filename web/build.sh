#!/usr/bin/env bash
# Builds the browser version into web/dist, as the Great Friends Games site does
# (site/scripts/build-game.sh there). Needs wasm-pack (`cargo install wasm-pack`) and bun.
#
# To play it: python3 -m http.server -d web/dist 8080, then http://localhost:8080 (on a phone on the
# same network, http://<this computer's address>:8080). The phone as a controller needs the site's
# relay, so it works there and not here.
set -euo pipefail
cd "$(dirname "$0")/.."
wasm-pack build critter-crash-web --target web --out-dir ../web/public/pkg --no-typescript
cd web && bun install --frozen-lockfile && bun run build
echo "Built web/dist. Play it: python3 -m http.server -d web/dist 8080"
