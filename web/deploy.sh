#!/usr/bin/env bash
# Builds the spider lab (web/build.sh), deploys this folder (the front page and the lab at /lab/,
# where /play/ also leads for now: web/_redirects), with the pad
# relay Worker (web/worker/relay.mjs), to https://obliterhex.com on Cloudflare
# (web/wrangler.toml), and then checks the live site answers with this build.
#
# Every build is stamped: web/version.txt holds the commit it was built from, with "+changes"
# after it when files were changed and not committed. The site serves it at
# https://obliterhex.com/version.txt, which says which build is live.
#
# CI runs this on every push to main once the gates pass (.github/workflows/ci.yml), signed in
# by CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID. By hand it needs `npx wrangler login` once
# on this machine.
set -euo pipefail
cd "$(dirname "$0")"
site="https://obliterhex.com"

./build.sh

stamp="$(git rev-parse HEAD)"
if [ -n "$(git status --porcelain)" ]; then stamp="$stamp+changes"; fi
echo "$stamp" > version.txt

npx --yes wrangler@4 deploy

# A deploy takes a few seconds to reach every address, so ask until the stamp is the new one.
live=""
for try in $(seq 1 30); do
  live="$(curl -fsS "$site/version.txt?try=$try" || true)"
  if [ "$live" = "$stamp" ]; then break; fi
  sleep 2
done
if [ "$live" != "$stamp" ]; then
  echo "The live site does not answer with this build: $site/version.txt says '$live', not '$stamp'." >&2
  exit 1
fi
for path in / /lab/ /lab/pad/ /lab/pkg/spider_lab_web_bg.wasm; do
  curl -fsS -o /dev/null "$site$path" || { echo "The live site does not serve $path." >&2; exit 1; }
done
# An address that is not a file answers with the front page, so ask where /play/ leads.
leads="$(curl -sS -o /dev/null -w '%{http_code} %{redirect_url}' "$site/play/")"
if [ "$leads" != "302 $site/lab/" ]; then
  echo "The live site's /play/ does not lead to the lab: it answers '$leads'." >&2
  exit 1
fi
echo "Live at $site: build $stamp."
