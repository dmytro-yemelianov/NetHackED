#!/usr/bin/env bash
# Regenerate every tool-written file that lanes rewrite and merges conflict on:
#   data/<version>/logic-index.json, docs/parity/logic-coverage.md  (c_logic.py --join)
#   docs/parity/behaviour-coverage.md                                  (behaviour-coverage.py)
#   docs/parity/call-clusters.md                                       (call_clusters.py)
#   docs/parity/call-tree.md                                           (call_tree.py)
#   the summary table of docs/parity/README.md                         (parity-summary.py)
# Run it after any merge (see scripts/setup-merge-driver.sh), then commit the result.
set -eu
cd "$(dirname "${BASH_SOURCE[0]}")/.."
python3 scripts/extract/c_logic.py --join
python3 scripts/behaviour-coverage.py
python3 scripts/plan/call_clusters.py
python3 scripts/plan/call_tree.py
python3 scripts/parity-summary.py
