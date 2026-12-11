#!/usr/bin/env python3
"""Check a plan or spec against C and the code before it is reviewed.

Three checks on each Markdown file given:
  1. A quoted sentence that looks like a game message must match a message in
     data/nethack-5.0/logic-messages.tsv (printf specifiers match anything) or
     appear in the C source.
  2. A backticked name in call form, `name(...)`, or a backticked bare name on
     a line that says to card or sheet it, must be a C function, macro or
     identifier, or a Rust name in crates/.
  3. A backticked repository path must exist.
  Names and paths a plan creates are exempt: those in an "Interfaces produced"
  or "**Files:**" block, and those on a line (or after a line) that says
  "new", "Create" or "Tests".

Usage: python3 scripts/check-plan-refs.py docs/superpowers/plans/x.md [...]
Exit status 1 when anything is reported.
"""
import csv
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
C = ROOT / "NetHack-5.0.0"
TSV = ROOT / "data" / "nethack-5.0" / "logic-messages.tsv"

PREFIX = {
    "You": "You ", "Your": "Your ", "There": "There ", "You_feel": "You feel ",
    "You_cant": "You can't ", "You_hear": "You hear ", "You_see": "You see ",
    "pline_The": "The ", "Norep": "", "pline": "", "verbalize": "",
    "impossible": "", "raw_printf": "", "urgent_pline": "", "custompline": "",
}
SPEC = re.compile(r"%[-+ #0-9.]*[a-zA-Z]")


def message_patterns():
    pats = []
    with TSV.open(newline="") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            text = (row.get("text") or "").strip()
            if len(text) < 4:
                continue
            full = PREFIX.get(row.get("call", ""), "") + text
            parts = SPEC.split(full)
            if sum(len(x.strip()) for x in parts) < 8:
                continue  # mostly specifiers: matches anything
            body = ".*".join(re.escape(p) for p in parts)
            pats.append(re.compile(r"^\s*" + body + r"\s*$", re.S))
    return pats


def c_names():
    names = set()
    for p in list(C.glob("src/*.c")) + list(C.glob("include/*.h")):
        for line in p.read_text(errors="replace").splitlines():
            m = re.match(r"^([A-Za-z_]\w*)\(", line) or re.match(
                r"^#\s*define\s+([A-Za-z_]\w*)", line)
            if m:
                names.add(m.group(1))
    return names


def rust_has(name):
    r = subprocess.run(["git", "grep", "-q", "-w", name, "--", "crates", "scripts"],
                       cwd=ROOT)
    return r.returncode == 0


def c_word(name):
    r = subprocess.run(["grep", "-rqw", name, str(C / "src"), str(C / "include")])
    return r.returncode == 0


def c_text_has(text):
    r = subprocess.run(["grep", "-rqF", text, str(C / "src"), str(C / "include")])
    return r.returncode == 0


QUOTE = re.compile(r"[\"“]([A-Z][^\"”]{10,}?[.!?])[\"”]")
TICK = re.compile(r"`([^`]+)`")
CALL = re.compile(r"^([A-Za-z_]\w*)\(.*\)$")
BARE = re.compile(r"^[A-Za-z_]\w*$")
PATH = re.compile(r"^(crates|scripts|docs|data|web|tests|deploy)/[\w./{},*-]+$")
C_HINT = re.compile(r"\b(sheet|card)\b", re.I)
NEW_HINT = re.compile(r"\bnew\b|\bCreate\b|\bcreate\b|\bTests?\b")


def check(path, pats, cnames):
    out = []
    cache = {}
    block_new = False
    prev = ""
    for n, line in enumerate(path.read_text().splitlines(), 1):
        # names and files a plan declares it will create
        if re.search(r"Interfaces produced|\*\*Files:\*\*|^- Create", line):
            block_new = True
        elif not line.strip() or line.lstrip().startswith("- [ ]"):
            block_new = False
        is_new = block_new or NEW_HINT.search(line) or NEW_HINT.search(prev)
        prev = line
        for q in QUOTE.findall(line):
            if "<" in q or any(p.match(q) for p in pats) or c_text_has(q):
                continue
            out.append(f"{path}:{n}: message not in C: \"{q}\"")
        for t in TICK.findall(line):
            t = t.strip()
            m = CALL.match(t)
            name = m.group(1) if m else (t if BARE.match(t) and C_HINT.search(line) else None)
            if name and not name.startswith("_") and name not in cnames:
                if name not in cache:
                    cache[name] = rust_has(name) or c_word(name)
                if not cache[name] and not is_new:
                    out.append(f"{path}:{n}: unknown name `{name}` (not a C function or macro, not in crates/)")
            if PATH.match(t) and not any(ch in t for ch in "{}*<"):
                if not (ROOT / t).exists() and not is_new:
                    out.append(f"{path}:{n}: missing path `{t}`")
    return out


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    if not C.exists():
        print(f"C tree not found at {C}")
        return 2
    pats, cnames = message_patterns(), c_names()
    found = []
    for a in argv[1:]:
        found += check(Path(a), pats, cnames)
    for f in found:
        print(f)
    print(f"{len(found)} reference(s) to check" if found else "plan references ok")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
