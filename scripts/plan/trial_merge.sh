#!/usr/bin/env bash
# Merges the heads of finished lanes in a throwaway worktree and runs every test, so a seed shift, a stub that
# another lane made real or a `dmonsfree` is seen before the gate, not at it.
# Usage: scripts/plan/trial_merge.sh <base> <lane>...
#   <base>  a commit or branch; <lane> a branch (`lane/sim`) or the lane's name (`sim`).
# Makes a temporary worktree at <base>, merges the lanes in the order given (stops and names the first one that
# conflicts, with its files), runs `cargo test --workspace --no-fail-fast` and prints the failing tests by test
# binary, then removes the worktree, also when it stops. Nothing in the repository changes: no branch, no commit
# outside the throwaway worktree. The worktree is in $TRIAL_MERGE_DIR or the system temp folder.
# Exit codes: 0 all tests pass; 1 tests fail (or do not build); 2 a merge conflicts; 3 usage or no such commit.
# TRIAL_MERGE_TEST_CMD replaces the test command (the tests of this script use it).
set -uo pipefail
base="${1:-}"
if [ -z "$base" ] || [ $# -lt 2 ]; then
  echo "usage: trial_merge.sh <base> <lane>..." >&2
  exit 3
fi
shift
top=$(git rev-parse --show-toplevel) || exit 3
cd "$top"
git rev-parse -q --verify "$base^{commit}" > /dev/null || { echo "trial_merge: no commit $base" >&2; exit 3; }
heads=()
for lane in "$@"; do
  if git rev-parse -q --verify "refs/heads/lane/$lane^{commit}" > /dev/null; then
    heads+=("lane/$lane")
  elif git rev-parse -q --verify "$lane^{commit}" > /dev/null; then
    heads+=("$lane")
  else
    echo "trial_merge: no lane $lane" >&2
    exit 3
  fi
done
tmp=$(mktemp -d "${TRIAL_MERGE_DIR:-${TMPDIR:-/tmp}}/trial-merge.XXXXXX") || exit 3
wt="$tmp/wt"
log="$tmp/test.log"
cleanup() {
  cd "$top"
  git worktree remove --force "$wt" > /dev/null 2>&1
  git worktree prune
  rm -rf "$tmp"
}
trap cleanup EXIT
git worktree add -q --detach "$wt" "$base" || exit 3
cd "$wt"
for h in "${heads[@]}"; do
  if git -c user.name=trial -c user.email=trial@localhost merge --no-ff -q -m "trial merge of $h" "$h" > "$tmp/merge.log" 2>&1; then
    echo "trial_merge: merged $h ($(git rev-parse --short "$h"))"
  else
    echo "trial_merge: conflict merging $h; the files:" >&2
    git diff --name-only --diff-filter=U | sed 's/^/  /' >&2
    exit 2
  fi
done
if [ -n "${TRIAL_MERGE_TEST_CMD:-}" ]; then
  bash -c "$TRIAL_MERGE_TEST_CMD" > "$log" 2>&1
else
  cargo test --workspace --no-fail-fast > "$log" 2>&1
fi
status=$?
awk '
  /^ *Running / { src = $0; sub(/^ *Running /, "", src); sub(/ \(.*$/, "", src); bin = $0; sub(/^[^(]*\(/, "", bin); sub(/\)$/, "", bin); sub(/^.*\//, "", bin); bin = bin " (" src ")" }
  /^ *Doc-tests / { bin = $0; sub(/^ */, "", bin) }
  /^test .* \.\.\. FAILED$/ { t = $0; sub(/^test /, "", t); sub(/ \.\.\. FAILED$/, "", t); n[bin]++; list[bin] = list[bin] "\n    " t; if (!(bin in seen)) { seen[bin] = 1; order[++k] = bin } total++ }
  END {
    for (i = 1; i <= k; i++) printf "%s: %d failed%s\n", order[i], n[order[i]], list[order[i]]
    printf "trial_merge: %d failing tests in %d binaries\n", total, k
    exit total > 0
  }' "$log"
failed=$?
if [ "$status" -ne 0 ] && [ "$failed" -eq 0 ]; then
  echo "trial_merge: the test command failed without a failing test (build error?); its last lines:" >&2
  tail -20 "$log" >&2
  exit 1
fi
[ "$failed" -ne 0 ] && exit 1
echo "trial_merge: all tests pass"
exit 0
