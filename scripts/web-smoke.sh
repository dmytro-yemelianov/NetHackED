#!/usr/bin/env bash
# A headless Chrome run of the built web game: serve DIR, play the steps of
# scripts/web-smoke/steps.mjs, stop the server.
#
#   scripts/web-smoke.sh [DIR] [SCREENSHOT.png]
#
# DIR defaults to deploy/cloudflare/dist (scripts/build-cf.sh builds it; nothing is deployed).
# SEED=<n> picks the game's seed (default below). CHROME=<binary> picks the browser. GL=1 turns on software WebGL. No npm packages; Node 22+.
# Never a visible window (--headless=new, own --user-data-dir). Exit 0 = every step ok and no
# page error; 1 = a step or the page failed; 3 = no Chrome (or no built site, or no node).
set -u
cd "$(dirname "${BASH_SOURCE[0]}")/.."
dir=${1:-deploy/cloudflare/dist}
shot=${2:-}
# The game's seed: fixed, so a run plays the same level each time (the page picks a random one without it).
seed=${SEED:-1}

[ -f "$dir/index.html" ] || { echo "web-smoke: $dir/index.html not found; build the site first (PATH=\"\$HOME/.cache/nethacked-tools/bin:\$PATH\" bash scripts/build-cf.sh)" >&2; exit 3; }
command -v node >/dev/null || { echo "web-smoke: node not found" >&2; exit 3; }
chrome=""
for c in "${CHROME:-}" "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
  /Applications/Chromium.app/Contents/MacOS/Chromium /usr/bin/google-chrome /usr/bin/google-chrome-stable \
  /usr/bin/chromium /usr/bin/chromium-browser; do
  if [ -n "$c" ] && [ -x "$c" ]; then chrome=$c; break; fi
done
[ -n "$chrome" ] || { echo "web-smoke: no Chrome found; install Google Chrome or set CHROME=<path to the binary>" >&2; exit 3; }

work=$(mktemp -d)
pidfile=$work/server.pid
stop() {
  if [ -f "$pidfile" ]; then kill "$(cat "$pidfile")" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap stop EXIT
trap 'exit 130' INT TERM

port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$dir" >"$work/server.log" 2>&1 &
echo $! > "$pidfile"
for _ in $(seq 1 50); do
  curl -fs "http://127.0.0.1:$port/index.html" -o /dev/null && break
  kill -0 "$(cat "$pidfile")" 2>/dev/null || { echo "web-smoke: the server stopped" >&2; cat "$work/server.log" >&2; exit 1; }
  sleep 0.1
done
echo "web-smoke: $dir on 127.0.0.1:$port, $chrome"
CHROME="$chrome" node scripts/web-smoke/smoke.mjs "http://127.0.0.1:$port/index.html?dev=1&splash=0&seed=$seed" ${shot:+"$shot"}
