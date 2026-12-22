#!/usr/bin/env python3
"""A line C says through `You_hear` is said only to a hero who can hear (GR11-8, GR11-9).

  check-hear-lines.py [--root DIR] [--allowed FILE] [--check]

C's You_hear (pline.c:436) says nothing to a Deaf hero who is awake, says "You dream that you hear" to
an unaware one and "You barely hear" under water. An i18n function of crates/nethacked-i18n/src whose
English line opens `You hear`, `You barely hear` or `You dream that you hear` (or that calls `you_sense(Sense::Hear, ..)` or `you_hear(how, ..)`) is a hear line. A `Messages::` call of
one from crates/nethacked-sim/src is fine only in a function that calls `you_hear(` or tests both
`deaf(` and one of `unaware(` and `hearing()`. scripts/hear-lines-allowed.txt (`<file> | <function> | <i18n function>  # <owner>`)
holds the sites that stay; the comment is required, and an entry that matches nothing fails.
--check exits 1 on a finding. Standard library only.
"""
import argparse
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
HEAR = re.compile(r'"(?:You hear|You barely hear|You dream that you hear)\b')
# the i18n opening of C `You_hear` that takes a `Hearing`
OPENS = re.compile(r"\b(?:Messages|Self)::you_hear\(")
FN = re.compile(r"\bfn (\w+)\b[^{;]*\{", re.S)


def strip_strings(text):
    return re.sub(r'"(?:[^"\\]|\\.)*"|\'(?:[^\'\\]|\\.)\'', lambda m: "_" * len(m.group(0)), text)


def functions(text):
    """[(name, line, body)] of the functions of one Rust text (nested ones too)."""
    plain = strip_strings(text)
    out = []
    for m in FN.finditer(plain):
        depth, i = 0, m.end() - 1
        while i < len(plain):
            depth += (plain[i] == "{") - (plain[i] == "}")
            i += 1
            if depth == 0:
                break
        out.append((m.group(1), text.count("\n", 0, m.start()) + 1, text[m.end():i - 1]))
    return out


def is_hear(body):
    """Whether the body has an English literal or match arm that opens as You_hear does: a call may pick it, so
    a function that also says other lines is a hear line too (GR12-13). A function that takes the sense as an
    argument (`Sense::See`, `Feel`, `Smell` arms) is judged by its caller."""
    if "Sense::See" in body or "Sense::Feel" in body or "Sense::Smell" in body:
        return False
    return bool(HEAR.search(body) or OPENS.search(body) or "Sense::Hear" in body)


def hear_functions(root):
    """{name: file} of the i18n functions that open a line as You_hear does."""
    out = {}
    for p in sorted((root / "crates/nethacked-i18n/src").rglob("*.rs")):
        for name, _, body in functions(p.read_text()):
            if is_hear(body):
                out[name] = str(p.relative_to(root))
    return out


def hears(body):
    """`hearing()` words the under-water and the dream form, so with a test of `deaf` it is C's `if (!Deaf) You_hear`."""
    return "you_hear(" in body or ("deaf(" in body and ("unaware(" in body or "hearing()" in body))


def find(root):
    """[(file, line, function, i18n function)] of the calls that do not test hearing."""
    root = Path(root)
    hear = hear_functions(root)
    names = re.compile(r"\bMessages::(" + "|".join(map(re.escape, hear)) + r")\s*\(") if hear else None
    found = []
    for p in sorted((root / "crates/nethacked-sim/src").rglob("*.rs")):
        text = p.read_text()
        if not names or not names.search(text):
            continue
        fns = functions(text)
        for name, line, body in fns:
            if hears(body):
                continue
            inner = [b for n, _, b in fns if n != name and b in body]  # a nested function's own body is its own
            own = body
            for b in inner:
                own = own.replace(b, "")
            for m in names.finditer(own):
                if m.group(1) != name:
                    found.append((str(p.relative_to(root)), line, name, m.group(1)))
    return sorted(set(found))


def allowed(path):
    out = {}
    if path.is_file():
        for raw in path.read_text().splitlines():
            if raw.strip() and not raw.startswith("#"):
                body, _, comment = raw.partition("  # ")
                f, fn, i18n = ([x.strip() for x in body.split(" | ")] + ["", ""])[:3]
                out[(f, fn, i18n)] = bool(comment.strip())
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--allowed")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args(argv)
    ok = allowed(Path(a.allowed) if a.allowed else Path(a.root) / "scripts/hear-lines-allowed.txt")
    bad, hit = 0, set()
    for f, line, fn, i18n in find(a.root):
        if (f, fn, i18n) in ok:
            hit.add((f, fn, i18n))
            continue
        bad += 1
        print(f"{f}:{line}: `{fn}` says {i18n} (a You_hear line) without `you_hear` or a test of `deaf` and `unaware`")
    for key, has_comment in ok.items():
        if not has_comment:
            bad += 1
            print(f"allowed entry without a comment: {' | '.join(key)}")
        if key not in hit:
            bad += 1
            print(f"allowed entry that matches nothing: {' | '.join(key)}")
    print(f"check-hear-lines: {bad} problem(s), {len(hit)} allowed")
    return 1 if (bad and a.check) else 0


if __name__ == "__main__":
    sys.exit(main())
