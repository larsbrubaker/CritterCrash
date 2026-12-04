#!/usr/bin/env bash
# The gate run for ObliterHex: the one command that must pass before anything lands on main, and
# what CI runs. Each step is timed; the first failure stops the run.
#   fmt     cargo fmt --check for our crates (never the engine or libraries in libs/)
#   clippy  cargo clippy --workspace --all-targets -- -D warnings
#   tests   cargo test --workspace
#   wasm    the game and its web shell built for wasm32-unknown-unknown, as the browser runs them
#           (obliterhex-native is the desktop shell and stays out)
# Usage: scripts/gates.sh   (run scripts/setup.sh once first, so libs/ resolves)
set -euo pipefail
cd "$(dirname "$0")/.."

step() {
    local name="$1"; shift
    local start=$SECONDS
    echo "== $name"
    "$@"
    echo "   $name passed in $((SECONDS - start))s"
}

members=$(cargo metadata --no-deps --format-version 1 \
    | python3 -c 'import json,sys; print(" ".join("-p "+p["name"] for p in json.load(sys.stdin)["packages"]))')
# shellcheck disable=SC2086
step fmt cargo fmt --check $members
step clippy cargo clippy --workspace --all-targets -- -D warnings
step tests cargo test --workspace
step wasm cargo build --target wasm32-unknown-unknown -p obliterhex -p obliterhex-web
echo "gates: all passed"
