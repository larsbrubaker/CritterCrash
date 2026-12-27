#!/usr/bin/env bash
# Builds what the browser runs, with wasm-pack: crates/spider-lab-web into web/lab/pkg, beside
# lab/index.html (obliterhex.com/lab/).
# Serve the web/ folder with any static file server to play, for example
# `python3 -m http.server -d web 8080`, and open http://localhost:8080/lab/ (on a phone on the
# same network, http://<this computer's address>:8080/lab/). http://localhost:8080 is the site's
# front page (web/index.html), which needs no build. The lab's phone controller also needs the pad
# relay, which is a Worker: run the site with `npx wrangler@4 dev --ip 0.0.0.0` in web/ instead,
# and open http://<this computer's address>:8787/lab/.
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

dev=""
for arg in "$@"; do
  case "$arg" in
    --dev) dev=1 ;;
    *) echo "usage: web/build.sh [--dev]" >&2; exit 2 ;;
  esac
done

if [ -n "$dev" ]; then
  wasm-pack build crates/spider-lab-web --dev --target web --out-dir ../../web/lab/pkg --no-typescript
else
  # --no-opt: wasm-opt made the compressed download larger in our sibling apps' measurements,
  # and the wasm-release profile (root Cargo.toml) already optimizes for size.
  wasm-pack build crates/spider-lab-web --profile wasm-release --no-opt --target web \
    --out-dir ../../web/lab/pkg --no-typescript
fi
rm -f web/lab/pkg/.gitignore web/lab/pkg/package.json
echo "Built web/lab/pkg."
echo "Serve the web/ folder to play: python3 -m http.server -d web 8080, then open http://localhost:8080/lab/"
echo "For the lab's phone controller, run the site with its relay: (cd web && npx wrangler@4 dev --ip 0.0.0.0)"
