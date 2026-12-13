#!/usr/bin/env python3
"""Which lines of the C functions of the monster cards do the oracle scenarios reach?

usage: coverage.py <lcov> <out.tsv>   (coverage.sh makes the lcov file)

The lcov file is of the patched copy of the C tree; its lines are mapped to the real tree
(NetHack-5.0.0) by a diff of each file against the patched one, and the functions come from
the **Ports** lines of the monster plan, as scripts/plan/engine_map.py reads them, with their
line ranges from data/nethack-5.0/logic-index.json.
"""
import difflib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "plan"))
sys.path.insert(0, str(ROOT / "scripts" / "extract"))
import engine_map  # noqa: E402

PLAN = ROOT / "docs/superpowers/plans/2026-12-13-m5a-monsters.md"
INDEX = ROOT / "data/nethack-5.0/logic-index.json"
REAL = ROOT / "NetHack-5.0.0"


def cards():
    """[(task id, [function names])] for the tasks of the plan that have a **Ports** line."""
    text = PLAN.read_text()
    index = json.loads(INDEX.read_text())
    known = {f["name"] for f in index["functions"]}
    out = []
    for m in re.finditer(r"^#{2,4} Task (\w+)\b", text, re.M):
        names = engine_map.card_functions(PLAN, m.group(1), known)
        if names and re.search(r"^\*\*Ports\*\*", text[m.end():].split("\n### ")[0], re.M):
            out.append((m.group(1), names))
    return out, index


def parse_lcov(path):
    """{source path: {line: count}}"""
    files, cur = {}, None
    for ln in Path(path).read_text().splitlines():
        if ln.startswith("SF:"):
            cur = files.setdefault(ln[3:], {})
        elif ln.startswith("DA:") and cur is not None:
            n, c = ln[3:].split(",")[:2]
            cur[int(n)] = cur.get(int(n), 0) + int(c)
    return files


def line_map(patched, real):
    """{patched line number: real line number} for the lines both files share."""
    a = patched.read_text(errors="replace").splitlines()
    b = real.read_text(errors="replace").splitlines()
    out = {}
    for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
        if tag == "equal":
            for k in range(i2 - i1):
                out[i1 + k + 1] = j1 + k + 1
    return out


def ranges(nums):
    out, nums = [], sorted(nums)
    i = 0
    while i < len(nums):
        j = i
        while j + 1 < len(nums) and nums[j + 1] == nums[j] + 1:
            j += 1
        out.append(str(nums[i]) if i == j else f"{nums[i]}-{nums[j]}")
        i = j + 1
    return ",".join(out)


def main():
    lcov, out = sys.argv[1], sys.argv[2]
    cs, index = cards()
    by_name = {}
    for f in index["functions"]:
        by_name.setdefault(f["name"], []).append(f)
    files = parse_lcov(lcov)
    real_counts = {}   # file name -> {real line: count}
    for sf, counts in files.items():
        p = Path(sf)
        if "/nh/src/" not in sf and "/nh/sys/" not in sf and not sf.endswith(".c"):
            continue
        rel = p.name
        src = next((d / rel for d in (p.parent,) if (d / rel).exists()), None)
        rp = REAL / "src" / rel
        if src is None or not rp.exists() or "/nh/src/" not in sf:
            continue
        m = line_map(src, rp)
        rc = real_counts.setdefault(rel, {})
        for n, c in counts.items():
            if n in m:
                rc[m[n]] = rc.get(m[n], 0) + c
    rows = ["card\tfunction\tfile\tlines\treached\tnot_reached"]
    for card, names in cs:
        for name in names:
            for f in by_name.get(name, []):
                rc = real_counts.get(f["file"], {})
                ex = [n for n in rc if f["line"] <= n <= f["end"]]
                miss = [n for n in ex if rc[n] == 0]
                rows.append(f"{card}\t{name}\t{f['file']}\t{len(ex)}\t{len(ex) - len(miss)}\t{ranges(miss)}")
    Path(out).write_text("\n".join(rows) + "\n")
    tot = [r.split("\t") for r in rows[1:]]
    print(f"{out}: {len(tot)} functions, {sum(int(r[3]) for r in tot)} lines, "
          f"{sum(int(r[4]) for r in tot)} reached")


if __name__ == "__main__":
    main()
