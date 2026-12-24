#!/usr/bin/env bash
# A headless Chrome walk of the built handbook: a search, an entry, a price, both languages,
# no console error. The steps are in scripts/handbook-smoke/smoke.mjs.
#
#   scripts/handbook-smoke.sh [DIR]
#
# DIR defaults to deploy/cloudflare/dist (scripts/build-cf.sh builds it; nothing is deployed).
# CHROME=<binary> picks the browser. No npm packages; Node 22+. Never a visible window
# (--headless=new, own --user-data-dir). Exit 0 = every step ok and no page error; 1 = a step
# or the page failed; 3 = no Chrome (or no built site, or no node).
set -u
cd "$(dirname "${BASH_SOURCE[0]}")/.."
dir=${1:-deploy/cloudflare/dist}

[ -f "$dir/handbook/index.html" ] || { echo "handbook-smoke: $dir/handbook/index.html not found; build the site first (bash scripts/build-cf.sh)" >&2; exit 3; }
command -v node >/dev/null || { echo "handbook-smoke: node not found" >&2; exit 3; }
chrome=""
for c in "${CHROME:-}" "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
  /Applications/Chromium.app/Contents/MacOS/Chromium /usr/bin/google-chrome /usr/bin/google-chrome-stable \
  /usr/bin/chromium /usr/bin/chromium-browser; do
  if [ -n "$c" ] && [ -x "$c" ]; then chrome=$c; break; fi
done
[ -n "$chrome" ] || { echo "handbook-smoke: no Chrome found; install Google Chrome or set CHROME=<path to the binary>" >&2; exit 3; }

# The server is part of the node script (it sends the site's own Content-Security-Policy,
# which http.server cannot), so it ends with it and there is nothing to kill.
echo "handbook-smoke: $dir, $chrome"
CHROME="$chrome" exec node scripts/handbook-smoke/smoke.mjs "$dir"
