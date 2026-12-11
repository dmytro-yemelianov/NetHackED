#!/usr/bin/env python3
"""How much of a set of skeletons is engine Rust, with and without c_rust_map.toml.

  skeleton_stats.py                     120 functions of the logic index, random.seed(1)
  skeleton_stats.py --sample 200 --seed 7
  skeleton_stats.py --functions exper.c:pluslvl,attrib.c:gainstr
  skeleton_stats.py --all               every function of the index (about 90 s)
  skeleton_stats.py --diff F            each C expression the map translates in F's skeleton

Counts, per run: `todo!("…")` expressions on code lines (the legend's own
`todo!("C")` is left out; `legend+` adds it back, as the first measurement
counted), `c!(…)` expressions, code lines (not comments, a lone `}` or the
signature) and those with neither `todo!` nor `c!(` ("fully Rust").
Needs clang and the C tree, like sheet_skeleton.py. Standard library only.
"""
import argparse
import json
import random
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import sheet_skeleton as sk  # noqa: E402

TODO = re.compile(r'todo!\("(?:\\.|[^"\\])*"\)')


def code_lines(lines):
    out = []
    for ln in lines:
        code = re.sub(r" // C \S+:\d+.*$| // C has no default$| // .*$", "", ln).strip()
        if not code or code.startswith("//") or code == "}" or code.startswith("pub(crate) fn "):
            continue
        out.append(code)
    return out


def count(lines):
    code = code_lines(lines)
    todo = sum(len(TODO.findall(c)) for c in code)
    return {"todo": todo, "legend+": todo + 1, "c!": sum(c.count("c!(") for c in code),
            "lines": len(code), "rust": sum(1 for c in code if "todo!" not in c and "c!(" not in c)}


def skeletons(names, index, cmap):
    mech = sk.c_logic.mech_names(index)
    msgs = sk.load_messages(sk.c_logic.MESSAGES)
    for f in names:
        meta, events = sk.extended_sheet(f, None, index)
        yield f, sk.skeleton(meta, events, msgs, mech, cmap)


def measure(names, index):
    total = {}
    for label, cmap in (("before", None), ("after", sk.c_expr.default_map())):
        t = {}
        for _, lines in skeletons(names, index, cmap):
            for k, v in count(lines).items():
                t[k] = t.get(k, 0) + v
        total[label] = t
    return total


def diff(name, index):
    """(line, C, before, after) for each skeleton line the map changes."""
    (_, old), (_, new) = (next(skeletons([name], index, m)) for m in (None, sk.c_expr.default_map()))
    for a, b in zip(old, new):
        if a != b:
            c = re.search(r" // C (\S+:\d+.*)$", b)
            yield (c.group(1) if c else ""), a.strip(), b.strip()


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--sample", type=int, default=120)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--functions")
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--diff", metavar="F")
    ap.add_argument("--index", default=str(sk.c_logic.INDEX))
    a = ap.parse_args(argv)
    index = json.loads(Path(a.index).read_text())
    if a.diff:
        for where, old, new in diff(a.diff, index):
            print(f"{where}\n  - {re.sub(r' // C .*$', '', old)}\n  + {re.sub(r' // C .*$', '', new)}")
        return 0
    fns = index["functions"]
    if a.functions:
        names = [f.strip() for f in a.functions.split(",")]
    elif a.all:
        names = [f"{f['file']}:{f['name']}" for f in fns]
    else:
        random.seed(a.seed)
        names = [f"{f['file']}:{f['name']}" for f in random.sample(fns, a.sample)]
    m = measure(names, index)
    print(f"{len(names)} functions")
    for label in ("before", "after"):
        t = m[label]
        print(f"{label:6}: todo! {t['todo']} (legend+ {t['legend+']}), c! {t['c!']}, code lines {t['lines']}, "
              f"fully Rust {t['rust']} ({100 * t['rust'] / max(t['lines'], 1):.1f}%)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
