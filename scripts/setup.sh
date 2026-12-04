#!/usr/bin/env bash
# Makes libs/: one link per submodule (.gitmodules lists them), so the workspace's `libs/<name>`
# paths resolve. Safe to run again.
#
# GFG-Engine links to a GFG-Engine checkout beside this repository when there is one (in the
# GreatFriendsGames umbrella, ../GFG-Engine), so engine work shows here before it is pinned. Our
# other libraries link to a working checkout in a `rust-apps` folder beside this repository or
# beside any folder above it (on Lars's machine, ~/Development/rust-apps). Otherwise each links to
# its submodule, which `git submodule update --init` checks out first. Links name real absolute
# paths, so the engine's crates and this workspace reach one copy of each library.
#
# Usage: scripts/setup.sh            OBLITERHEX_LIBS=pinned scripts/setup.sh  (the submodules)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
mkdir -p libs

working_copy() {
    [ "${OBLITERHEX_LIBS:-}" != pinned ] || return 1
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

git config -f .gitmodules --get-regexp '^submodule\..*\.path$' | while read -r _ path; do
    name="$(basename "$path")"
    if target="$(working_copy "$name")"; then
        echo "  $name: working checkout $target"
    else
        [ -f "$path/Cargo.toml" ] || git submodule update --init "$path"
        target="$(cd "$path" && pwd -P)"
        echo "  $name: submodule $target"
    fi
    ln -sfn "$target" "libs/$name"
done
