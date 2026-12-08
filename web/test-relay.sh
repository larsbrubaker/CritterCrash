#!/usr/bin/env bash
# Tests the pad relay (web/worker/relay.mjs): its rules under Node, then the relay itself, by
# running the site locally with `wrangler dev` and joining rooms as a game and as phones
# (web/worker/relay.integration.mjs). Needs Node 22 or newer; wrangler comes through npx.
#
# Usage: web/test-relay.sh [port]     (8799 unless given)
set -euo pipefail
cd "$(dirname "$0")"
port="${1:-8799}"

node --test worker/rules.test.mjs

log="$(mktemp)"
npx --yes wrangler@4 dev --port "$port" --ip 127.0.0.1 >"$log" 2>&1 &
wrangler=$!
trap 'kill "$wrangler" 2>/dev/null || true; rm -f "$log"' EXIT

for _ in $(seq 1 120); do
  if curl --silent --output /dev/null "http://127.0.0.1:$port/lab/pad/"; then
    ready=1
    break
  fi
  if ! kill -0 "$wrangler" 2>/dev/null; then
    break
  fi
  sleep 0.5
done
if [ -z "${ready:-}" ]; then
  echo "wrangler dev did not start; its output:" >&2
  cat "$log" >&2
  exit 1
fi

RELAY="http://127.0.0.1:$port" node --test worker/relay.integration.mjs
echo "relay: all passed"
