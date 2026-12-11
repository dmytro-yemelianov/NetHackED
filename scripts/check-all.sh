#!/usr/bin/env bash
# Every CI check, locally, in CI's order. The commands are the `run:` lines of
# .github/workflows/lean_action_ci.yml, so this script never drifts from CI.
#
#   scripts/check-all.sh            all steps
#   scripts/check-all.sh --fast     skip `cargo test --workspace` and the wasm build
#   scripts/check-all.sh --from N   resume at step N (the numbers of the table)
#   scripts/check-all.sh --list     print the steps and stop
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
    -h|--help) sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
  shift
done

workflow=.github/workflows/lean_action_ci.yml
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

# Write step-NN.sh (the command), step-NN.name and step-NN.slow for each CI `run:` step.
python3 - "$workflow" "$dir" <<'PY'
import re, sys
text = open(sys.argv[1]).read().split("\n")
out, job, name, n, i = sys.argv[2], None, None, 0, 0
while i < len(text):
    line = text[i]
    i += 1
    m = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line)
    if m:
        job = m.group(1)
    m = re.match(r"^\s*- name:\s*(.*)$", line)
    if m:
        name = m.group(1).strip()
    elif re.match(r"^\s*- uses:", line):
        name = None
    m = re.match(r"^(\s*)(?:- )?run:\s*(.*)$", line)
    if not m:
        continue
    indent, rest = len(m.group(1)), m.group(2).strip()
    if rest in ("|", ">", "|-"):
        block = []
        while i < len(text) and (not text[i].strip() or len(text[i]) - len(text[i].lstrip()) > indent):
            block.append(text[i])
            i += 1
        cmd = "\n".join(l[indent + 2:] if l.strip() else "" for l in block).strip("\n")
    else:
        cmd = rest
    if job == "verify-lean" or cmd.startswith("git fetch"):
        name = None
        continue
    n += 1
    words = [w for w in cmd.split("\n")[0].split() if not re.match(r"^[A-Z_]+=", w)]
    label = (name or " ".join(words[:4])).replace("|", "/")
    open(f"{out}/step-{n:02d}.sh", "w").write("set -e\n" + cmd + "\n")
    open(f"{out}/step-{n:02d}.name", "w").write(label)
    open(f"{out}/step-{n:02d}.slow", "w").write("1" if re.search(r"cargo test --workspace|--target wasm32", cmd) else "0")
    name = None
PY

total=$(ls "$dir"/step-*.sh | wc -l | tr -d ' ')
if [ "$list" = 1 ]; then
  for f in "$dir"/step-*.sh; do b=${f%.sh}; echo "$(basename "$b" | sed 's/step-0*//'): $(cat "$b.name")  [slow=$(cat "$b.slow")]"; done
  exit 0
fi

table=() failed=0
for f in "$dir"/step-*.sh; do
  b=${f%.sh}; k=$(basename "$b" | sed 's/step-0*//'); label=$(cat "$b.name")
  if [ "$k" -lt "$from" ]; then continue; fi
  if [ "$fast" = 1 ] && [ "$(cat "$b.slow")" = 1 ]; then
    table+=("$k $label SKIP"); echo "== [$k/$total] $label: skipped (--fast)"; continue
  fi
  echo "== [$k/$total] $label"
  if bash "$f"; then table+=("$k $label PASS"); else table+=("$k $label FAIL"); failed=$((failed + 1)); echo "== FAILED: $label" >&2; fi
done

line=""
for t in "${table[@]}"; do line="${line:+$line | }$t"; done
echo
echo "$line"
if [ "$failed" -gt 0 ]; then echo "check-all: $failed step(s) failed"; exit 1; fi
echo "check-all: all steps passed"
