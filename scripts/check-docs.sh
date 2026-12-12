#!/usr/bin/env bash
# Checks for a commit that changes only documents (plans, specs, the board).
# Run it before such a commit: a plan edit makes docs/parity/call-clusters.md
# stale, and the CI job "doc links" then fails. For code, run check-all.sh.
set -eu
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bash scripts/check-doc-links.sh
for f in docs/superpowers/plans/*-m4-*.md docs/superpowers/specs/*-m4-*.md; do
  python3 scripts/check-plan-refs.py "$f"
done
python3 scripts/parity-summary.py --check
python3 scripts/check-parity-evidence.py --check
python3 scripts/plan/call_clusters.py --check
echo "check-docs: ok"
