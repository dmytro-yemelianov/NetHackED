#!/usr/bin/env bash
# The page tests, as the Pages workflow runs them: build web/pkg (scripts/build-web.sh),
# then `node --test` of the two flow files, the hall's keys, the creator's roles and the handbook's. A step of
# scripts/check-all.sh.
#
# Exit 0: passed. Exit 77: skipped, with the reason on stdout, because `node` or `wasm-pack`
# is not installed (as scripts/check-lane.py skips its page step). Any other: failed.
set -eu
cd "$(dirname "${BASH_SOURCE[0]}")/.."
for tool in node wasm-pack; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "check-page: skipped, $tool is not installed"
    exit 77
  fi
done
bash scripts/build-web.sh
node --test web/play/flows.en.test.mjs web/play/flows.uk.test.mjs web/play/hall-keys.test.mjs web/js/role-grid.test.mjs web/handbook/*.test.mjs
