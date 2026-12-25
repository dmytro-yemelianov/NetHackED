#!/usr/bin/env bash
# Every CI check, locally, in CI's order. The commands are the `run:` lines of
# .github/workflows/lean_action_ci.yml, so this script never drifts from CI.
#
#   scripts/check-all.sh            all steps
#   scripts/check-all.sh --fast     skip `cargo test --workspace` and the wasm build
#   scripts/check-all.sh --from N   resume at step N (the numbers of the table)
#   scripts/check-all.sh --list     print the steps and stop
#
# A full run (no --fast, no --from) in which every step passed on a clean tree writes the stamp
# <git common dir>/nethacked-checked/<sha>; scripts/hooks/pre-push wants it for a push to main or feat/*.
#
# After the CI steps comes one more, the page flow tests of the Pages workflow (scripts/check-page.sh);
# it says SKIP where `node` or `wasm-pack` is absent, and --fast leaves it out.
#
# Skipped as CI-only: the Lean job, `git fetch`, toolchain, cache and checkout steps.
# It keeps going after a failure and ends with a one-line PASS/FAIL table;
# the exit status is non-zero if any step failed.
set -u
cd "$(dirname "${BASH_SOURCE[0]}")/.."

fast=0 from=1 list=0
while [ $# -gt 0 ]; do
  case "$1" in
    --fast) fast=1 ;;
    --from) shift; from="${1:?--from needs a step number}" ;;
    --list) list=1 ;;
    -h|--help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
  shift
done

# GR7-9: the stamp says "HEAD, clean" only if both were the same before the first step and after the last
head0=$(git rev-parse HEAD 2>/dev/null) clean0=$(git status --porcelain 2>/dev/null | wc -l | tr -d ' ')

workflow=.github/workflows/lean_action_ci.yml
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

# Write step-NN.sh (the command), step-NN.name and step-NN.slow for each CI `run:` step
# (the parser is scripts/ci_steps.py, shared with check-lane.sh).
python3 scripts/ci_steps.py "$workflow" "$dir"

total=$(ls "$dir"/step-*.sh | wc -l | tr -d ' ')
if [ "$list" = 1 ]; then
  for f in "$dir"/step-*.sh; do b=${f%.sh}; echo "$(basename "$b" | sed 's/step-0*//'): $(cat "$b.name")  [slow=$(cat "$b.slow")]"; done
  echo "$((total + 1)): page flow tests  [slow=1]"
  exit 0
fi

# One step: its output goes to step-NN.log, its row of the table to step-NN.row.
run_step() {
  local b=$1 k label t0=$SECONDS verdict=PASS
  k=$(basename "$b" | sed 's/step-0*//'); label=$(cat "$b.name")
  echo "== [$k/$total] $label" > "$b.log"
  if ! bash "$b.sh" >> "$b.log" 2>&1; then verdict=FAIL; echo "== FAILED: $label" >> "$b.log"; fi
  echo "$k $label $verdict $((SECONDS - t0))s" > "$b.row"
  cat "$b.log"
}

# A worker takes the steps of a list that no other worker has taken.
worker() {
  local b
  while read -r b; do
    if mkdir "$b.taken" 2>/dev/null; then run_step "$b"; fi
  done < "$1"
}

# Two streams. What builds (cargo, wasm, the page) shares target/ and runs one step at a time, in CI's order;
# the other steps only read the tree and run beside it, three at a time.
: > "$dir/builds"; : > "$dir/reads"
for f in "$dir"/step-*.sh; do
  b=${f%.sh}; k=$(basename "$b" | sed 's/step-0*//'); label=$(cat "$b.name")
  if [ "$k" -lt "$from" ]; then continue; fi
  if [ "$fast" = 1 ] && [ "$(cat "$b.slow")" = 1 ]; then
    echo "$k $label SKIP" > "$b.row"; echo "== [$k/$total] $label: skipped (--fast)"; continue
  fi
  if grep -qE 'cargo|wasm|rustc|npm|build' "$f"; then echo "$b" >> "$dir/builds"; else echo "$b" >> "$dir/reads"; fi
done
worker "$dir/builds" &
for _ in 1 2 3; do worker "$dir/reads" & done
wait

table=() failed=0
for f in "$dir"/step-*.sh; do
  b=${f%.sh}; k=$(basename "$b" | sed 's/step-0*//')
  if [ "$k" -lt "$from" ]; then continue; fi
  # a step without a row never ended: that is a failure too
  row=$(cat "$b.row" 2>/dev/null || echo "$k $(cat "$b.name") FAIL")
  table+=("$row")
  case "$row" in *" FAIL"|*" FAIL "*) failed=$((failed + 1)) ;; esac
done

# the page flow tests: not a `run:` of lean_action_ci.yml, a job of pages.yml
k=$((total + 1)); label="page flow tests"
if [ "$k" -ge "$from" ]; then
  if [ "$fast" = 1 ]; then
    table+=("$k $label SKIP"); echo "== [$k/$k] $label: skipped (--fast)"
  else
    echo "== [$k/$k] $label"
    t0=$SECONDS
    bash scripts/check-page.sh; rc=$?
    if [ "$rc" = 0 ]; then table+=("$k $label PASS $((SECONDS - t0))s")
    elif [ "$rc" = 77 ]; then table+=("$k $label SKIP")
    else table+=("$k $label FAIL"); failed=$((failed + 1)); echo "== FAILED: $label" >&2; fi
  fi
fi

line=""
for t in "${table[@]}"; do line="${line:+$line | }$t"; done
echo
echo "$line"
if [ "$failed" -gt 0 ]; then echo "check-all: $failed step(s) failed"; exit 1; fi
echo "check-all: all steps passed"
if [ "$fast" = 0 ] && [ "$from" = 1 ]; then
  if [ "$clean0" = 0 ] && [ -z "$(git status --porcelain 2>/dev/null)" ] && [ "$(git rev-parse HEAD)" = "$head0" ]; then
    stamps=$(git rev-parse --path-format=absolute --git-common-dir)/nethacked-checked
    mkdir -p "$stamps" && printf '%s\n%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$line" > "$stamps/$(git rev-parse HEAD)" \
      && echo "check-all: stamp written for $(git rev-parse --short=12 HEAD)"
  else
    echo "check-all: the tree was not clean or HEAD moved during the run, no stamp written"
  fi
fi
