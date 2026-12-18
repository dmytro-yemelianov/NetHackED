#!/usr/bin/env bash
# Runs a free OpenCode model on one small repair in a lane worktree, fenced in.
# Owner, 2026-12-13: free OpenCode models may do small repairs that a check
# accepts. Our hooks do not run inside OpenCode, so this script is the fence:
#   - its own HOME (no personal config, no CLAUDE.md of the user), the real
#     cargo home for the crate cache;
#   - a permission list: edits inside the worktree; shell only cargo
#     build/check/test/fmt/clippy and read-only git; no web, no other folder;
#   - a time limit; the model never commits: the orchestrator checks the diff,
#     runs scripts/check-lane.sh and commits.
# Usage: scripts/plan/opencode_repair.sh <worktree> <brief file> [model] [minutes]
#   model: default opencode/hy4-flash-free; opencode/muse-ember-1.1-free when
#   exactness matters more than speed (it has a daily cap).
# Writes <scratch>/opencode/<lane>-<time>/{out.json,err.txt} and prints the
# changed files and the exit code.
set -euo pipefail
wt="$(cd "${1:?worktree}" && pwd)"; brief="${2:?brief file}"
model="${3:-opencode/hy4-flash-free}"; minutes="${4:-30}"
bin="${OPENCODE_BIN:-$HOME/.opencode/bin/opencode}"
[ -x "$bin" ] || { echo "opencode_repair: no opencode at $bin" >&2; exit 2; }
[ -f "$brief" ] || { echo "opencode_repair: no brief $brief" >&2; exit 2; }
[ -z "$(git -C "$wt" status --porcelain)" ] || { echo "opencode_repair: $wt is not clean" >&2; exit 2; }
lane="$(basename "$wt")"
runs="${OPENCODE_RUNS:-${TMPDIR:-/tmp}/opencode}"; run="$runs/$lane-$(date +%Y%m%d-%H%M%S)"
home="$run/home"; mkdir -p "$home"
cfg="$wt/opencode.json"
cat > "$cfg" <<'J'
{"$schema":"https://opencode.ai/config.json","share":"disabled","autoupdate":false,
 "permission":{"edit":"allow","webfetch":"deny","websearch":"deny","external_directory":"deny",
  "bash":{"*":"deny","cargo build*":"allow","cargo check*":"allow","cargo test*":"allow",
          "cargo fmt*":"allow","cargo clippy*":"allow","git status*":"allow","git diff*":"allow",
          "git log*":"allow","ls*":"allow","cat *":"allow","grep *":"allow"}}}
J
trap 'rm -f "$cfg"' EXIT
prompt="$(cat "$brief")

Do the repair above, in this repository only. The only shell commands you may run are cargo build, check, test, fmt and clippy, git status, diff and log, ls, cat and grep, one per call, without pipes or cd. Do not commit. When you are done, say in at most five lines what you changed and which tests you ran."
set +e
(cd "$wt" && env -i HOME="$home" PATH="$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin" TERM=dumb TMPDIR="$home" \
  CARGO_HOME="$HOME/.cargo" RUSTUP_HOME="$HOME/.rustup" CARGO_BUILD_JOBS=4 OPENCODE_DISABLE_CLAUDE_CODE=1 \
  perl -e 'alarm shift; exec @ARGV' $((minutes * 60)) "$bin" run --standalone --format json -m "$model" "$prompt" \
  > "$run/out.json" 2> "$run/err.txt" < /dev/null)
rc=$?
set -e
rm -f "$cfg"
echo "opencode_repair: model $model, exit $rc, log $run"
git -C "$wt" status --short
exit $rc
