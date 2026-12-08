#!/usr/bin/env bash
# Builds what the browser runs, with wasm-pack, into the web/ folder:
#   game  crates/obliterhex-web into web/pkg, for play/index.html         (obliterhex.com/play/)
#   lab   crates/spider-lab-web into web/lab/pkg, beside lab/index.html   (obliterhex.com/lab/)
# Serve the web/ folder with any static file server to play the game, for example
# `python3 -m http.server -d web 8080`, and open http://localhost:8080/play/ (on a phone on the
# same network, http://<this computer's address>:8080/play/). http://localhost:8080 is the
# site's front page (web/index.html), which needs no build. The lab's phone controller also needs the pad
# relay, which is a Worker: run the site with `npx wrangler@4 dev --ip 0.0.0.0` in web/ instead,
# and open http://<this computer's address>:8787/lab/.
#
# Usage: web/build.sh [--dev] [game|lab]
#   --dev   a debug build: quicker to make, larger and slower to run
#   game, lab   build only that one; both unless given
# Needs wasm-pack (`cargo install wasm-pack`).
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v wasm-pack >/dev/null 2>&1; then
  echo "wasm-pack is not installed: cargo install wasm-pack" >&2
  exit 1
fi

dev=""
only=""
for arg in "$@"; do
  case "$arg" in
    --dev) dev=1 ;;
    game|lab) only="$arg" ;;
    *) echo "usage: web/build.sh [--dev] [game|lab]" >&2; exit 2 ;;
  esac
done

# build <crate> <folder under web/>: the crate's wasm and its JavaScript loader into that folder.
build() {
  local crate="$1" out="$2"
  if [ -n "$dev" ]; then
    wasm-pack build "crates/$crate" --dev --target web --out-dir "../../web/$out" --no-typescript
  else
    # --no-opt: wasm-opt made the compressed download larger in our sibling apps' measurements,
    # and the wasm-release profile (root Cargo.toml) already optimizes for size.
    wasm-pack build "crates/$crate" --profile wasm-release --no-opt --target web \
      --out-dir "../../web/$out" --no-typescript
  fi
  rm -f "web/$out/.gitignore" "web/$out/package.json"
  echo "Built web/$out."
}

if [ "$only" != "lab" ]; then build obliterhex-web pkg; fi
if [ "$only" != "game" ]; then build spider-lab-web lab/pkg; fi
echo "Serve the web/ folder to play: python3 -m http.server -d web 8080, then open http://localhost:8080/play/"
echo "For the lab's phone controller, run the site with its relay: (cd web && npx wrangler@4 dev --ip 0.0.0.0)"
