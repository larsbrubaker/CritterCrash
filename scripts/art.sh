#!/usr/bin/env bash
# Runs GFG-Engine's art bridge, gfg-art, in this checkout: the tool that makes ObliterHex's
# concept images and brings its Meshy models in and bakes them (art/README.md has the recipes).
# It is built from the engine's own workspace, and finds this checkout's art/bridge.json and
# art/generated/ from the working folder, so it is run from the repository's root. A key is read
# only from a file named by --env-file (meshy generate, image), never printed.
# Usage: scripts/art.sh <command> [flags]     (scripts/art.sh --help lists the commands)
set -euo pipefail
cd "$(dirname "$0")/.."
exec cargo run --quiet --manifest-path libs/GFG-Engine/Cargo.toml -p gfg-art -- "$@"
