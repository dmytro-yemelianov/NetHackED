#!/usr/bin/env python3
"""The stubs of a plan against the code: which are missing, which still stand, whose they are.

usage: stubs.py --plan PLAN [--root DIR] [--card S1,W1] [--gone S1,W1] [--tests]

A plan that splits a port between lanes has a table `| Stub | Card | ... |`. Its first column names the
functions in backticks (`mfndpos(mon, flag) -> Vec<MonSquare>`), the second the card that replaces them. In
the code a stub's body starts with `self.entered_stub("<name>")` (a free function's: `world.` or `crate::stubs::`).

Prints one line per function: the card, `stub`, `done`, `unmarked` or `MISSING`, the name, the file, the
signature. `unmarked` is a function of the i18n crate: it has no world to report to, so look for yourself.
A stub in the code that the table does not name is listed as `UNLISTED`: no card would be asked for it.
--tests adds, under each function, the tests that assert it was entered (`take_entered_stubs()` compared
with or `.contains(&\"<name>\")`), as `file:line`: a card that makes the stub real must change them to assert
what the port does.
Exit code 1 if a function of the table is nowhere, if a stub is not listed, or if a card named with --gone
still has a stub.
"""
import argparse
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CRATES = ("nethacked-sim", "nethacked-i18n")


def expand_braces(name):
    """`mhitm_ad_{fire,cold}` is `mhitm_ad_fire` and `mhitm_ad_cold`."""
    m = re.fullmatch(r"(\w*)\{([\w,]+)\}(\w*)", name)
    if not m:
        return [name]
    return [m[1] + part + m[3] for part in m[2].split(",")]


def table(plan):
    """[(card, function)] of the plan's stub table, in its order."""
    lines = plan.splitlines()
    head = next((i for i, l in enumerate(lines) if re.match(r"\|\s*Stub\s*\|\s*Card\s*\|", l)), None)
    if head is None:
        return []
    found = []
    for line in lines[head + 2:]:
        if not line.startswith("|"):
            break
        cells = [c.strip() for c in line.strip("|").split("|")]
        for name in re.findall(r"`([\w{},]+)(?:\([^`]*)?`", cells[0]):
            found += [(cells[1], n) for n in expand_braces(name)]
    return found


def sources(root):
    """{path below crates/: text} of the source files that are no tests."""
    out = {}
    for crate in CRATES:
        base = root / "crates" / crate / "src"
        for p in sorted(base.rglob("*.rs")):
            rel = p.relative_to(root / "crates").as_posix()
            if "/tests/" not in rel and not re.search(r"(^|[/_])tests\.rs$", rel):
                out[rel] = p.read_text(errors="replace")
    return out


def test_files(root):
    """[path below root] of the Rust test files of the crates: `tests/*.rs` and `*_tests.rs` or `tests.rs` in src."""
    out = []
    for crate in CRATES:
        base = root / "crates" / crate
        for p in sorted(base.rglob("*.rs")):
            rel = p.relative_to(root).as_posix()
            if "/tests/" in rel or re.search(r"(^|[/_])tests\.rs$", rel):
                out.append(rel)
    return out


def asserting_tests(root, names):
    """{stub name: [file:line]} of the lines of tests that read `take_entered_stubs()` and name the stub in quotes
    (on that line or the two after it). A bare call that only clears the list names nothing."""
    found = {}
    for rel in test_files(root):
        lines = (root / rel).read_text(errors="replace").splitlines()
        for i, line in enumerate(lines):
            if "take_entered_stubs()" not in line or re.fullmatch(r"\s*[\w.]+\.take_entered_stubs\(\);\s*", line):
                continue
            window = [line]
            for nxt in lines[i + 1:i + 3]:
                if "take_entered_stubs()" in nxt:
                    break
                window.append(nxt)
            for name in dict.fromkeys(re.findall(r'"(\w+)"', " ".join(window))):
                if name in names:
                    found.setdefault(name, []).append(f"{rel}:{i + 1}")
    return found


def definitions(src, name):
    """[(is a stub, file, signature)] of the public functions called `name`."""
    found = []
    for rel, text in src.items():
        for m in re.finditer(rf"^[ \t]*pub(?:\([a-z ]+\))? fn {name}\b[^{{;]*\{{", text, re.M):
            stub = re.match(rf'\s*(?:\w+(?:\.|::))+entered_stub\(\s*"{name}"', text[m.end():]) is not None
            found.append((stub, rel, " ".join(m.group(0).rstrip("{").split())))
    return found


def check(plan, root, cards=(), gone=()):
    src, rows, bad = sources(root), [], 0
    for card, name in table(plan):
        if cards and card not in cards:
            continue
        defs = definitions(src, name)
        stubs = [d for d in defs if d[0]]
        marked = [d for d in defs if d[1].startswith(CRATES[0])]
        state = "stub" if stubs else "MISSING" if not defs else "unmarked" if len(defs) > len(marked) else "done"
        bad += state == "MISSING" or (state == "stub" and card in gone)
        at = (stubs or [d for d in defs if d not in marked] or defs or [(False, "", "")])[0]
        rows.append((card, state, name, at[1], at[2]))
    if rows:  # a plan without a table says so itself
        named = {name for _, name in table(plan)}
        for rel, text in src.items():
            for name in re.findall(r'\w(?:\.|::)entered_stub\(\s*"(\w+)"', text):
                if name not in named:
                    rows.append(("?", "UNLISTED", name, rel, ""))
                    bad += 1
    return rows, bad


def stub_tests(plan, root):
    """{card: [(function, file:line)]}: the tests that assert the table's functions were entered."""
    entries = table(plan)
    at = asserting_tests(root, {name for _, name in entries})
    out = {}
    for card, name in entries:
        for where in at.get(name, []):
            out.setdefault(card, []).append((name, where))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--plan", required=True)
    ap.add_argument("--root", default=str(REPO), help="the checkout to look at (default: this one)")
    ap.add_argument("--card", default="", help="only these cards")
    ap.add_argument("--tests", action="store_true", help="under each function, the tests that assert it was entered")
    ap.add_argument("--gone", default="", help="cards that must have no stub left")
    a = ap.parse_args()
    plan = Path(a.plan) if Path(a.plan).is_absolute() else REPO / a.plan
    names = [{c for c in s.split(",") if c} for s in (a.card, a.gone)]
    rows, bad = check(plan.read_text(), Path(a.root), *names)
    if not rows:
        sys.exit(f"stubs.py: {a.plan} has no table `| Stub | Card |`" + (f" with the cards {a.card}" if a.card else ""))
    at = asserting_tests(Path(a.root), {r[2] for r in rows}) if a.tests else {}
    for card, state, name, rel, sig in rows:
        print(f"{card:4} {state:8} {name:22} {rel:44} {sig}".rstrip())
        for where in at.get(name, []):
            print(f"       test {where}")
    left = {}
    for card, state, *_ in rows:
        if state == "stub":
            left[card] = left.get(card, 0) + 1
    print(f"{len(rows)} functions, {sum(left.values())} stubs left" + (": " if left else "")
          + ", ".join(f"{c} {n}" for c, n in left.items()))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
