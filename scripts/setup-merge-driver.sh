#!/usr/bin/env bash
# One-time setup: .gitattributes marks the generated files `merge=regen`; this defines that driver
# as `true` (keep our side, never conflict). After a merge run scripts/regen-generated.sh.
# The config is repo-wide, shared by every worktree.
set -eu
git config merge.regen.name "keep ours; regenerate with scripts/regen-generated.sh"
git config merge.regen.driver true
echo "merge.regen.driver = $(git config merge.regen.driver)"
