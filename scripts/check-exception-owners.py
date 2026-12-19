#!/usr/bin/env python3
"""Check that the reason of a test exception names a card that owns what it excuses (F176).

  check-exception-owners.py [--root DIR] [--plan PLAN] [--allowed FILE] [--check]

The exception tables of crates/nethacked-sim/tests/all/*.rs are tuples whose last field is a reason, and
match arms that return one (`=> Some("reason")`, `=> "reason"`). A reason that names a card of the
current plan (`L1's`, `E2 (`, `card Q1`) must name a card that exists in the plan, and every C function
the reason names (a name of data/nethack-5.0/logic-index.json) must appear in the text of that card
(or of one of the cards named). A reason that names the plan's milestone (`M5b`) and no card fails: the
exception has no owner.

PLAN is the newest file of docs/superpowers/plans/; its milestone is the `m5b` of its file name.
An entry of scripts/exception-owners-allowed.txt (`<file> | <reason>  # <finding or card>`; the comment
is required) silences one finding. --check exits 1 for any finding not allowed, for an allowed entry
without a comment, and for an allowed entry that matches nothing. Standard library only.
"""
import argparse
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
STRING = r'"((?:[^"\\]|\\.)*)"'
LAST_FIELD = re.compile(r",\s*" + STRING + r"\s*,?\s*\)")
ARM = re.compile(r"=>\s*(?:Some\(\s*)?" + STRING)
CARD_REF = re.compile(r"\bcard ([A-Z]\d+)\b|\b([A-Z]\d+)(?:'s\b| \()")
TASK = re.compile(r"^### Task ([A-Za-z0-9-]+):", re.M)


def reasons(path):
    """[(line, reason)] of the exception reasons in one Rust file."""
    text = path.read_text()
    out = []
    for rx in (LAST_FIELD, ARM):
        for m in rx.finditer(text):
            reason = re.sub(r"\\\n\s*", "", m.group(1)).replace("\\\"", '"')
            out.append((text.count("\n", 0, m.start(1)) + 1, " ".join(reason.split())))
    return sorted(set(out))


def cards_of(plan_text):
    """{card id: the card's text}."""
    parts = TASK.split(plan_text)
    return {parts[i]: parts[i + 1] for i in range(1, len(parts) - 1, 2)}


def problems(reason, cards, functions, milestone):
    named = [a or b for a, b in CARD_REF.findall(reason)]
    named = list(dict.fromkeys(named))
    if not named:
        return [f"names the milestone {milestone} and no card"] if re.search(rf"\b{milestone}\b", reason) else []
    out = [f"names {c}, which is no card of the plan" for c in named if c not in cards]
    known = [c for c in named if c in cards]
    if known and len(known) == len(named):
        text = "\n".join(cards[c] for c in known)
        for f in dict.fromkeys(re.findall(r"[a-z_][a-z0-9_]{3,}", reason)):
            if f in functions and not re.search(rf"\b{re.escape(f)}\b", text):
                out.append(f"names {f}, which the text of {', '.join(known)} does not have")
    return out


def find(root, plan=None):
    root = Path(root)
    plan = Path(plan) if plan else sorted((root / "docs/superpowers/plans").glob("*.md"))[-1]
    milestone = (re.search(r"-(m\d+[a-z]?)-", plan.name) or [None, "m0"])[1].capitalize()
    cards = cards_of(plan.read_text())
    index = json.loads((root / "data/nethack-5.0/logic-index.json").read_text())
    functions = {f["name"] for f in index["functions"]}
    found = []
    for p in sorted((root / "crates/nethacked-sim/tests/all").glob("*.rs")):
        for line, reason in reasons(p):
            for why in problems(reason, cards, functions, milestone):
                found.append((str(p.relative_to(root)), line, reason, why))
    return found


def allowed(path):
    """{(file, reason): has_comment} of the allowlist."""
    out = {}
    if path.is_file():
        for raw in path.read_text().splitlines():
            if raw.strip() and not raw.startswith("#"):
                body, _, comment = raw.partition("  # ")
                f, _, reason = body.partition(" | ")
                out[(f.strip(), " ".join(reason.split()))] = bool(comment.strip())
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--plan")
    ap.add_argument("--allowed")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args(argv)
    ok = allowed(Path(a.allowed) if a.allowed else Path(a.root) / "scripts/exception-owners-allowed.txt")
    found = find(a.root, a.plan)
    bad, hit = 0, set()
    for f, line, reason, why in found:
        if (f, reason) in ok:
            hit.add((f, reason))
            continue
        bad += 1
        print(f"{f}:{line}: {why}: {reason}")
    for key, has_comment in ok.items():
        if not has_comment:
            bad += 1
            print(f"allowed entry without a comment: {key[0]} | {key[1]}")
        if key not in hit:
            bad += 1
            print(f"allowed entry that matches nothing: {key[0]} | {key[1]}")
    print(f"check-exception-owners: {bad} problem(s), {len(hit)} allowed")
    return 1 if (bad and a.check) else 0


if __name__ == "__main__":
    sys.exit(main())
