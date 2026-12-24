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
OWNER = re.compile(r"\b(?:F\d+|GR\d+(?:-\d+)?|T\d+|M[67][abc]?|M8)\b")
FILTER_FN = re.compile(r"\bfn (\w+)\s*(?:<[^>]*>)?\(([^{;]*?)\)\s*->\s*(bool|Option<&'static str>)\s*\{", re.S)
FILTER_NAMES = {"known_gap", "purse", "excuse"}
SOME = re.compile(r"\bSome\(\s*" + STRING + r"\s*\)", re.S)
ARM_START = re.compile(r"=>(?!\s*false\b)|^\s*(?:\|\||if\b|else if\b|return\b)")


EXC_TABLE = re.compile(r"\b(?:const|static)\s+\w*(?:STOPS|GAPS)\w*\s*:[^=]*=\s*&?\[")


def exception_spans(text):
    """[(start, end)] of the exception tables (`const STOPS: .. = [..];`) of one file: a reason there excuses a
    difference, so it needs an owner. A reason in a filter fn is judged by `filters`."""
    plain = re.sub(r'"(?:[^"\\]|\\.)*"', lambda m: "_" * len(m.group(0)), text)
    spans = []
    for m in EXC_TABLE.finditer(plain):
        depth, i = 1, m.end()
        while i < len(plain) and depth:
            depth += (plain[i] == "[") - (plain[i] == "]")
            i += 1
        spans.append((m.end(), i))
    return spans


def reasons(path):
    """[(line, reason, in an exception table)] of the exception reasons in one Rust file."""
    text = path.read_text()
    spans = exception_spans(text)
    out = []
    for rx in (LAST_FIELD, ARM):
        for m in rx.finditer(text):
            reason = re.sub(r"\\\n\s*", "", m.group(1)).replace("\\\"", '"')
            out.append((text.count("\n", 0, m.start(1)) + 1, " ".join(reason.split()),
                        any(a <= m.start(1) < b for a, b in spans)))
    return sorted(set(out))


def fn_body(text, start):
    """The text between the braces of the function whose `{` is at START."""
    depth, i = 0, start
    plain = re.sub(r'"(?:[^"\\]|\\.)*"|\'(?:[^\'\\]|\\.)\'', lambda m: "_" * len(m.group(0)), text)
    while i < len(text):
        depth += (plain[i] == "{") - (plain[i] == "}")
        i += 1
        if depth == 0:
            break
    return text[start + 1:i - 1]


def doc_above(lines, idx):
    """The contiguous comment lines right above line IDX (0-based)."""
    out = []
    while idx > 0 and lines[idx - 1].lstrip().startswith("//"):
        idx -= 1
        out.append(lines[idx])
    return " ".join(reversed(out))


def top_level_split(expr, sep):
    parts, depth, cur, i = [], 0, "", 0
    while i < len(expr):
        if expr.startswith(sep, i) and depth == 0:
            parts.append(cur)
            cur, i = "", i + len(sep)
            continue
        depth += expr[i] in "([{"
        depth -= expr[i] in ")]}"
        cur += expr[i]
        i += 1
    return parts + [cur]


def arms_unowned(body, doc, owned):
    """Does an arm of a bool filter name no owner? Arms: match arms (but `=> false`), `||` clauses, `if` and `return` lines."""
    lines = body.split("\n")
    starts = [i for i, ln in enumerate(lines) if ARM_START.search(re.sub(r'"(?:[^"\\]|\\.)*"', '""', ln.split("//")[0]))]
    if not starts:
        clauses = [c for c in top_level_split(re.sub(r"//[^\n]*", "", body), "||") if c.strip()]
        return len(clauses) > 1 or not owned(body + " " + doc)
    bounds = starts + [len(lines)]
    for k, st in enumerate(starts):
        chunk = " ".join(lines[st:bounds[k + 1]]) + " " + doc_above(lines, st) + (doc if len(starts) == 1 else "")
        if not owned(chunk):
            return True
    return False


def filters(path, cards):
    """[(line, reason)] of the filter functions of one test file: a reason a filter returns without an owner,
    and a bool filter with an arm that has no owner comment."""
    text = path.read_text()
    out = []
    owned = lambda t: bool(OWNER.search(t)) or any(c in cards for c in re.findall(r"\b[A-Z]\d+\b", t))
    for m in FILTER_FN.finditer(text):
        name, params, ret = m.groups()
        if not (re.search(r"\bDiff\b|CallDiff|TurnDiff", params) or name in FILTER_NAMES):
            continue
        line = text.count("\n", 0, m.start()) + 1
        body = fn_body(text, m.end() - 1)
        if ret == "bool":
            doc = doc_above(text.split("\n"), line - 1)
            if arms_unowned(body, doc, owned):
                out.append((line, f"filter fn {name}: an arm has no owner comment"))
        else:
            for sm in list(SOME.finditer(body)) + list(ARM.finditer(body)):  # `Some("..")` and `Some(match f { _ => ".." })`
                reason = " ".join(re.sub(r"\\\n\s*", "", sm.group(1)).replace('\\"', '"').split())
                if not owned(reason):
                    out.append((text.count("\n", 0, m.end() + sm.start()) + 1, reason))
    return out


def cards_of(plan_text):
    """{card id: the card's text}."""
    parts = TASK.split(plan_text)
    return {parts[i]: parts[i + 1] for i in range(1, len(parts) - 1, 2)}


def problems(reason, cards, functions, milestone, table=False):
    named = [a or b for a, b in CARD_REF.findall(reason)]
    named = list(dict.fromkeys(named))
    if not named:  # no card: a fixed owner (a finding, a later milestone), or nothing owns the exception
        if re.search(rf"\b{milestone}\b", reason):
            return [f"names the milestone {milestone} and no card"]
        return [] if not table or OWNER.search(reason) else ["an exception table's reason names no owner"]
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
        for line, reason, table in reasons(p):
            for why in problems(reason, cards, functions, milestone, table):
                found.append((str(p.relative_to(root)), line, reason, why))
        for line, reason in filters(p, cards):
            found.append((str(p.relative_to(root)), line, reason, "a filter returns no owner (an F, GR or T row, a card, M6a to M8)"))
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
