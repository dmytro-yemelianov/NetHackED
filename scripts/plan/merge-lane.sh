#!/usr/bin/env bash
# Merges a lane into the branch of this worktree and regenerates the derived
# files in the same commit: the logic map is built from the `// C:` notes of
# the engine, so each merge can make it stale.
# Usage: scripts/plan/merge-lane.sh <lane> "<what it brings>" [trailer-file]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
lane="lane/${1:?lane}" what="${2:?what the lane brings}" trailers="${3:-}"
if [ -n "$(git status --porcelain)" ]; then
  echo "merge-lane: the tree is not clean" >&2
  exit 1
fi
sha=$(git rev-parse --short "$lane")
msg="Merge $lane $sha into $(git branch --show-current): $what"
[ -n "$trailers" ] && msg="$msg"$'\n\n'"$(cat "$trailers")"
git merge --no-ff --no-commit "$lane" || {
  echo "merge-lane: conflicts; solve them, run scripts/regen-generated.sh, then git commit" >&2
  exit 2
}
if ! git rev-parse -q --verify MERGE_HEAD > /dev/null; then
  echo "merge-lane: nothing to merge"
  exit 0
fi
bash scripts/regen-generated.sh > /dev/null
git add -A
git commit -q -m "$msg"
python3 scripts/extract/c_logic.py --check
python3 scripts/behaviour-coverage.py --check
bash scripts/check-docs.sh > /dev/null || {
  bash scripts/check-docs.sh | tail -5 >&2
  echo "merge-lane: merged, but the documents name what the lane deleted" >&2
  exit 3
}
git log -1 --format='merge-lane: %h %s'
