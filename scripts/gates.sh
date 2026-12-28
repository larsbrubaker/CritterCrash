#!/usr/bin/env bash
# The gate run for Critter Crash: the one command that must pass before anything lands on main, and
# what CI runs. Each step is timed; the first failure stops the run.
#   fmt     cargo fmt --check for our crates (never the engine or libraries in libs/)
#   clippy  cargo clippy --workspace --all-targets -- -D warnings
#   tests   cargo test --workspace
#   wasm    the game, its phone link and its web shell built for wasm32-unknown-unknown, as
#           the browser runs them (critter-crash-native is the desktop window and stays out)
#   web     the web folder's own code, under Node: that the pages are joined up and their scripts
#           parse
# Usage: scripts/gates.sh   (`git submodule update --init` first)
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
step wasm cargo build --target wasm32-unknown-unknown -p critter-crash -p critter-pad -p critter-crash-web
if ! command -v node >/dev/null 2>&1; then
    echo "node is not installed: the web step needs it (any version from 18)" >&2
    exit 1
fi
step web node --test web/test/pages.test.mjs
echo "gates: all passed"
