#!/usr/bin/env python3
"""Which lines of the C functions of M6b's cards do the oracle scenarios reach?

usage: coverage.py <lcov> <out.tsv>   (coverage.sh makes the lcov file)

The lcov file is of the patched copy of the C tree; its lines are mapped to the real tree
(the tree of scripts/nhversion.py) by a diff of each file against the patched one, and the functions come from
the **Ports** lines of the levels plan (M6b), as scripts/plan/engine_map.py reads them, with their
line ranges from data/<version>/logic-index.json.
"""
import difflib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts" / "plan"))
sys.path.insert(0, str(ROOT / "scripts" / "extract"))
import engine_map  # noqa: E402
import nhversion as nhv  # noqa: E402  (the one place that names the C version)

# the levels plan (M6b): each card's functions, by card id. Earlier milestones used the same ids, so
# each row names the milestone beside the card.
MILESTONE = "M6b"
PLANS = [ROOT / "docs/superpowers/plans/2026-12-23-m6b-levels.md"]
INDEX = nhv.data_dir(ROOT) / "logic-index.json"
REAL = nhv.tree(ROOT)


def cards():
    """[(task id, [record])]: the functions of each task's **Ports** line, resolved in the index or
    in the C source by engine_map's CTree, with their `file`, `line` and `end`."""
    em = engine_map.EngineMap(ROOT, None)
    out = []
    for plan in PLANS:
        out += plan_cards(em, plan)
    return out


def plan_cards(em, plan):
    text = plan.read_text()
    out = []
    for m in re.finditer(r"^#{2,4} Task (\w+)\b", text, re.M):
        names = engine_map.card_functions(plan, m.group(1), set(em.c.by_name), em.c.resolved)
        recs, seen = [], set()
        for n in names:
            for r in em.c.resolve(n):
                if (r["file"], r["name"]) not in seen:
                    seen.add((r["file"], r["name"]))
                    recs.append(r)
        if recs:
            out.append((m.group(1), recs))
    return out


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


def real_counts_of(lcov, cache={}):
    """{file name: {line of the real tree: count}} from an lcov file of the patched copy."""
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
        if sf not in cache:
            cache[sf] = line_map(src, rp)
        m = cache[sf]
        rc = real_counts.setdefault(rel, {})
        for n, c in counts.items():
            if n in m:
                rc[m[n]] = rc.get(m[n], 0) + c
    return real_counts


def main():
    lcov, out = sys.argv[1], sys.argv[2]
    cs = cards()
    real_counts = real_counts_of(lcov)
    rows = ["card\tmilestone\tfunction\tfile\tlines\treached\tnot_reached"]
    for card, recs in cs:
        for f in recs:
            name = f["name"]
            if True:
                rc = real_counts.get(f["file"], {})
                ex = [n for n in rc if f["line"] <= n <= f["end"]]
                miss = [n for n in ex if rc[n] == 0]
                rows.append(f"{card}\t{MILESTONE}\t{name}\t{f['file']}\t{len(ex)}\t{len(ex) - len(miss)}\t{ranges(miss)}")
    # the rows of the other milestones stay: upstream_diff.py asks them about a changed function
    old = Path(out).read_text().splitlines()[1:] if Path(out).is_file() else []
    kept = [r for r in old if r.split("\t")[1] != MILESTONE]
    Path(out).write_text("\n".join(rows[:1] + kept + rows[1:]) + "\n")
    tot = [r.split("\t") for r in rows[1:]]
    print(f"{out}: {len(tot)} functions, {sum(int(r[4]) for r in tot)} lines, "
          f"{sum(int(r[5]) for r in tot)} reached")


if __name__ == "__main__":
    main()
