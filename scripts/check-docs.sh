#!/usr/bin/env bash
# Checks for a commit that changes only documents (plans, specs, the board).
# Run it before such a commit: a plan edit makes docs/parity/call-clusters.md
# stale, and the CI job "doc links" then fails. For code, run check-all.sh.
set -eu
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bash scripts/check-doc-links.sh
# The plans and specs of the current milestone (the newest number among the files, all its
# parts; a spec without a plan yet is fine): scripts/milestones.py.
files=$(python3 scripts/milestones.py --files)
for f in $files; do
  python3 scripts/check-plan-refs.py "$f"
done
python3 scripts/parity-summary.py --check
python3 scripts/check-parity-evidence.py --check
python3 scripts/plan/call_clusters.py --check
echo "check-docs: ok"
