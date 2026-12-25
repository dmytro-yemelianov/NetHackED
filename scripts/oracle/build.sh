#!/bin/sh
# Oracle kit: build the patched C NetHack library and the trace driver.
# usage: scripts/oracle/build.sh        (idempotent; macOS only)
#
# Everything goes under $NETHACKED_ORACLE (default ~/.cache/nethacked-oracle):
#   nh/       copy of $NETHACK_SRC with rnglog.patch applied
#   driver    the trace driver linked against nh's libnh.a
#   play/     the playground record.py runs scenarios in
# ORACLE_COVERAGE=1 compiles and links with clang's coverage flags (coverage.sh does,
# in a kit folder of its own).
# $NETHACK_SRC defaults to the C tree scripts/nhversion.py names (the link in the repository root).
# On a new tree whose lines moved, the patch is checked hunk by hunk first (patch_report.py): each hunk
# that does not apply is named with its C function, and the build stops there.
set -eu

if [ "$(uname -s)" != Darwin ]; then
    echo "build.sh: macOS only; the libnh link fixes were never tried on $(uname -s)." >&2
    exit 1
fi

KIT=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$KIT/../.." && pwd)
SRC=$(python3 "$ROOT/scripts/nhversion.py" --root "$ROOT" tree)
ORACLE=${NETHACKED_ORACLE:-$HOME/.cache/nethacked-oracle}
NH=$ORACLE/nh
PLAY=$ORACLE/play
LUA=lua-5.4.8
COVFLAGS=
DRVFLAGS=
CCARG=
if [ -n "${ORACLE_COVERAGE:-}" ]; then
    COVFLAGS="-fprofile-instr-generate -fcoverage-mapping"
    # count the whole process, as before O6, with ORACLE_COVERAGE_WHOLE=1 (to compare tables)
    [ -n "${ORACLE_COVERAGE_WHOLE:-}" ] || DRVFLAGS=-DORACLE_COVERAGE
    CCARG="CC=cc $COVFLAGS"
fi

[ -f "$SRC/include/hack.h" ] || { echo "build.sh: no NetHack source at $SRC" >&2; exit 1; }
mkdir -p "$ORACLE"

# 1. copy the C tree and apply the patch; a changed patch starts over
# (so does a tree with other upstream fixes: scripts/nhversion.py names it in .nethacked-tree)
stamp=$(shasum -a 256 "$KIT/rnglog.patch" | cut -c1-16)$(cat "$SRC/.nethacked-tree" 2> /dev/null || true)
if [ ! -f "$NH/.oracle-patch" ] || [ "$(cat "$NH/.oracle-patch")" != "$stamp" ]; then
    lua_keep=
    if [ -d "$NH/lib/$LUA" ]; then
        lua_keep=$ORACLE/$LUA.keep
        rm -rf "$lua_keep"
        mv "$NH/lib/$LUA" "$lua_keep"
    fi
    rm -rf "$NH"
    echo "build.sh: copying $SRC"
    cp -R "$SRC/" "$NH"
    chmod -R u+w "$NH"   # the C tree itself is kept read-only
    python3 "$KIT/patch_report.py" "$NH" "$KIT/rnglog.patch" ||
        { rm -rf "$NH"; echo "build.sh: rnglog.patch does not apply to $SRC (hunks above)" >&2; exit 1; }
    (cd "$NH" && patch -s -p1 < "$KIT/rnglog.patch")
    (cd "$NH/sys/unix" && sh setup.sh hints/macOS.500 > "$ORACLE/setup.log" 2>&1)
    if [ -n "$lua_keep" ]; then
        mkdir -p "$NH/lib"
        mv "$lua_keep" "$NH/lib/$LUA"
    fi
    echo "$stamp" > "$NH/.oracle-patch"
fi

# 1b. the state code is a file of the kit: copy it when it changed; rnd.c
#     includes it, so touch that file to have it compiled again
for f in oraclestate.h orcmondata.h orcattack.h orclevel.h orcforms.h; do
    if ! cmp -s "$KIT/$f" "$NH/src/$f" 2> /dev/null; then
        cp "$KIT/$f" "$NH/src/$f"
        touch "$NH/src/rnd.c"
    fi
done

# 2. Lua sources (network, once)
[ -d "$NH/lib/$LUA" ] || (cd "$NH" && make fetch-lua > "$ORACLE/fetch-lua.log" 2>&1) ||
    { echo "build.sh: make fetch-lua failed, see $ORACLE/fetch-lua.log" >&2; exit 1; }

# 3. build libnh.a; the first -j8 run races on include/nhlua.h, so run twice
log=$ORACLE/build.log
(cd "$NH" && make -j8 WANT_LIBNH=1 HACKDIR="$PLAY" ${CCARG:+"$CCARG"} all > "$log" 2>&1) || true
(cd "$NH" && make WANT_LIBNH=1 HACKDIR="$PLAY" ${CCARG:+"$CCARG"} all >> "$log" 2>&1) ||
    { echo "build.sh: make failed, see $log" >&2; exit 1; }

# 4. link fixes: libnhmain.c lags unixmain.c in 5.0. unixmain.o would bring a
#    second main(); the archive also nests liblua, which is linked on its own.
#    after_opt_showpaths is renamed by the patch; driver.c stubs the rest.
lib=$ORACLE/libnh-oracle.a
cp "$NH/src/libnh.a" "$lib"
ar d "$lib" unixmain.o
ar d "$lib" "liblua-5.4.8.a" 2> /dev/null || true
ranlib "$lib"
cc -g -O1 $COVFLAGS $DRVFLAGS -o "$ORACLE/driver" "$KIT/driver.c" "$NH/src/date.o" "$lib" \
    "$NH/src/hacklib.a" "$NH/lib/lua/liblua-5.4.8.a" \
    -lm -lncurses -framework Foundation

# 5. playground
mkdir -p "$PLAY/save"
cp "$NH/dat/nhdat" "$NH/dat/license" "$NH/dat/symbols" "$PLAY/"
sed 's/^WIZARDS=.*/WIZARDS=*/' "$NH/sys/libnh/sysconf" > "$PLAY/sysconf"
for f in perm record logfile xlogfile livelog; do : >> "$PLAY/$f"; done
echo "build.sh: driver at $ORACLE/driver, playground at $PLAY"
