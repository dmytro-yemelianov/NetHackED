#!/bin/sh
# Which lines of the C functions of M6a's cards do the oracle scenarios reach?
# usage: scripts/oracle/coverage.sh [scenario...]   (default: M6a's scenarios, the families of card O1)
#
# A local tool, not a CI step. It builds a second copy of the kit with clang's coverage flags
# in $NETHACKED_ORACLE/cov (default ~/.cache/nethacked-oracle/cov), runs the scenarios there
# (traces go to cov/out, not to tests/oracle), and writes tests/oracle/coverage.tsv:
# card, milestone, function, file, executable lines, lines reached, line ranges not reached (lines of the
# real C tree, scripts/nhversion.py). The functions are those of the **Ports** lines of the plan.
set -eu

KIT=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$KIT/../.." && pwd)
BASE=${NETHACKED_ORACLE:-$HOME/.cache/nethacked-oracle}
COV=$BASE/cov
TOOLS=$(dirname "$(xcrun -f llvm-cov)")

ORACLE_COVERAGE=1 NETHACKED_ORACLE=$COV sh "$KIT/build.sh" > "$COV.build.log" 2>&1 ||
    { echo "coverage.sh: the build failed, see $COV.build.log" >&2; exit 1; }

if [ $# -gt 0 ]; then
    scen="$*"
else
    scen=$(cd "$KIT/scenarios" && /bin/ls | sed -n 's/\.script$//p' |
        grep -E '^(trap-|water-|lava-|ice-|dig-|tele-|gas-|lock-|force-|untrap-|box-|fountain-|sink-|throne-|grave-|buried-|bars-|fall-|scatter-|sit-|push-|sokoban-|mktrap-|level-traps|ftn-|snk-|thr-|unt-|float-|rb-|lvl-)')
fi

rm -rf "$COV/prof" "$COV/out"
mkdir -p "$COV/prof" "$COV/out"
n=0
for s in $scen; do
    before=$(/bin/ls "$COV/prof" | wc -l)
    # the seed of a scenario is fixed, so the recording is the stored trace's
    ok=0
    if NETHACKED_ORACLE=$COV NETHACKED_OUT=$COV/out LLVM_PROFILE_FILE="$COV/prof/%p.profraw" \
        python3 "$KIT/record.py" "$s" > /dev/null 2>&1; then ok=1; fi
    [ $ok = 1 ] || echo "coverage.sh: $s failed" >&2
    after=$(/bin/ls "$COV/prof" | wc -l)
    # a killed driver writes no counters: say so
    [ "$after" -gt "$before" ] || echo "coverage.sh: $s left no counters (driver killed?)" >&2
    n=$((n + 1))
done

"$TOOLS/llvm-profdata" merge -sparse "$COV"/prof/*.profraw -o "$COV/all.profdata"
"$TOOLS/llvm-cov" export -format=lcov -instr-profile="$COV/all.profdata" "$COV/driver" > "$COV/all.lcov"
python3 "$KIT/coverage.py" "$COV/all.lcov" "${COVERAGE_TSV:-$ROOT/tests/oracle/coverage.tsv}"
echo "coverage.sh: $n scenarios"
