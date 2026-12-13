#!/bin/sh
# Oracle kit: write rnglog.patch from two trees.
# usage: scripts/oracle/mkpatch.sh <pristine copy a> <edited copy b> > rnglog.patch
# Make them with `cp -R NetHack-5.0.0/ a; cp -R a b; (cd b; patch -p1 < rnglog.patch)`
# (remove the NetHack-5.0.0 link inside each), edit b, then run this.
set -eu
cd "$(dirname "$1")"
diff -ruN -x NetHack-5.0.0 -x '*.o' -x '*.a' "$(basename "$1")" "$(basename "$2")" |
    python3 -c '
import re, sys
for ln in sys.stdin:
    if ln.startswith("diff "):
        continue
    ln = re.sub(r"^(---|\+\+\+) [^/\t]*/([^\t\n]*).*$", r"\1 \2", ln.rstrip("\n"))
    m = re.match(r"^(---|\+\+\+) (.*)$", ln)
    if m:
        ln = m.group(1) + (" a/" if m.group(1) == "---" else " b/") + m.group(2)
    print(ln)
' || true
