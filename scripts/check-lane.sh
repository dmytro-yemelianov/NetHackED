#!/usr/bin/env bash
# The check of a lane's batch: the CI steps for the crates the lane changed and the
# crates that depend on them (dev-dependencies too). check-all.sh is for the merged tree.
# See scripts/check-lane.py for the options (--list, --trunk BRANCH).
set -u
cd "$(dirname "${BASH_SOURCE[0]}")/.."
exec python3 scripts/check-lane.py "$@"
