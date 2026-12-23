#!/bin/sh
# Writes the output of the installed `lua` beside each script of tests/lua and
# the hashes of the level logs (see reference_levels.lua).
# usage: make_reference.sh [lua] [NetHack dat directory]
set -e
LUA=${1:-/opt/homebrew/bin/lua}
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root/tests/lua"
for f in *.lua; do
    "$LUA" "$f" > "${f%.lua}.out"
done
dat=${2:-${NETHACK_SRC:-$root/../../NetHack-5.0.0}/dat}
if [ -d "$dat" ]; then
    cd "$root/tests"
    "$LUA" host/reference_levels.lua "$dat" > host/levels.txt
fi
