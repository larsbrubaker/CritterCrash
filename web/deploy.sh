#!/usr/bin/env bash
# Builds the browser game and the spider lab (web/build.sh) and deploys this folder, with the
# pad relay Worker (web/worker/relay.mjs), to https://obliterhex.com on Cloudflare
# (web/wrangler.toml). Needs `npx wrangler login` once on this machine.
set -euo pipefail
cd "$(dirname "$0")"
./build.sh
npx --yes wrangler@4 deploy
