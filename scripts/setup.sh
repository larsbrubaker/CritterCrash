#!/usr/bin/env bash
# Points libs/ at working checkouts of the engine and our libraries, so work on them shows here
# before it is pinned. In git each link leads to its submodule (.gitmodules lists them), and that is
# what a fresh clone, CI and the Great Friends Games site build with: this script is only for working
# on several at once, and git is told not to see the links it changes. Safe to run again.
#
# GFG-Engine: a checkout beside this repository (in the GreatFriendsGames umbrella, ../GFG-Engine).
# The others: a `rust-apps` folder beside this repository or beside any folder above it (on Lars's
# machine, ~/Development/rust-apps). One that isn't found keeps its submodule.
#
# Usage: scripts/setup.sh            the working checkouts
#        scripts/setup.sh pinned     back to the submodules
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
links() { git ls-files libs; }

if [ "${1:-}" = pinned ]; then
    links | while read -r link; do git update-index --no-skip-worktree "$link"; done
    git checkout -- libs
    git submodule update --init
    exit 0
fi

working_copy() {
    local dir="$ROOT"
    while [ "$dir" != "/" ]; do
        dir="$(dirname "$dir")"
        if [ "$1" = GFG-Engine ] && [ -f "$dir/GFG-Engine/Cargo.toml" ]; then
            (cd "$dir/GFG-Engine" && pwd -P)
            return 0
        fi
        if [ -f "$dir/rust-apps/$1/Cargo.toml" ]; then
            (cd "$dir/rust-apps/$1" && pwd -P)
            return 0
        fi
    done
    return 1
}

links | while read -r link; do
    name="$(basename "$link")"
    if target="$(working_copy "$name")"; then
        git update-index --skip-worktree "$link"
        ln -sfn "$target" "$link"
        echo "  $name: working checkout $target"
    else
        [ -f "$name/Cargo.toml" ] || git submodule update --init "$name"
        echo "  $name: submodule"
    fi
done
