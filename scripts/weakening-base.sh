#!/usr/bin/env bash
# The base of CI's check of weakened tests (GR7-10). Prints one revision.
#   push to an existing branch   the push's before-sha (EVENT_NAME=push, BEFORE=github.event.before)
#   pull request, new branch, a before-sha that is all zeros or not in the clone, or a local run
#                                the merge base with origin/main
set -eu
if [ "${EVENT_NAME:-}" = push ] && [ -n "${BEFORE:-}" ] && [ -n "${BEFORE//0/}" ] \
   && git cat-file -e "${BEFORE}^{commit}" 2>/dev/null; then
  echo "$BEFORE"
else
  git merge-base origin/main HEAD
fi
