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
  4. A C line reference, `file.c:N` or `file.c:N-M`, must exist, and when its
     clause names C identifiers (backticked, or in capitals), one of them
     must appear within five lines of the range, or the range must lie inside
     one of the named functions. Names the C file never mentions are ignored.
  Names and paths a plan creates are exempt: those in an "Interfaces produced"
  or "**Files:**" block, and those on a line (or after a line) that says
  "new", "Create" or "Tests".

Needs the C tree at NetHack-5.0.0, so it runs locally, not in CI.

Usage: python3 scripts/check-plan-refs.py docs/superpowers/plans/x.md [...]
Exit status 1 when anything is reported.
"""
import csv
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)
C = nhv.tree(ROOT)
TSV = nhv.data_dir(ROOT) / "logic-messages.tsv"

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


_literals = None


def literal_patterns():
    """Every C string literal with a printf specifier, as a regex."""
    global _literals
    if _literals is None:
        _literals = []
        for f in C.glob("src/*.c"):
            for lit in re.findall(r'"((?:[^"\\\n]|\\.)*%[^"\n]*)"', f.read_text(errors="replace")):
                parts = SPEC.split(lit)
                if sum(len(x.strip()) for x in parts) >= 8:
                    _literals.append(re.compile(
                        r"^\s*" + ".*".join(re.escape(x) for x in parts) + r"[.!?]?\s*$"))
    return _literals


def c_text_has(text):
    if any(p.match(text) for p in literal_patterns()):
        return True
    bare = text.rstrip(".!?")
    if bare != text and subprocess.run(
            ["grep", "-rqF", '"' + bare + '"', str(C / "src")]).returncode == 0:
        return True
    r = subprocess.run(["grep", "-rqF", text, str(C / "src"), str(C / "include")])
    return r.returncode == 0


LINEREF = re.compile(r"\b([a-z][a-z0-9_]*\.[ch]):(\d+)(?:-(\d+))?")
CAPS = re.compile(r"\b[A-Z][A-Z0-9_]{3,}\b")
_c_lines = {}


def c_lines(name):
    if name not in _c_lines:
        f = C / ("include" if name.endswith(".h") else "src") / name
        _c_lines[name] = f.read_text(errors="replace").splitlines() if f.exists() else None
    return _c_lines[name]


def func_span(lines, name):
    """The definition span of C function `name` in a file: (first, last) 1-based."""
    for k, l in enumerate(lines):
        if re.match(r"^" + re.escape(name) + r"\(", l):
            for e in range(k, len(lines)):
                if lines[e].startswith("}"):
                    return k + 1, e + 1
    return None


def lineref_ok(fname, lo, hi, tokens):
    lines = c_lines(fname)
    if lines is None or lo > len(lines) or hi > len(lines):
        return False
    text = "\n".join(lines)
    relevant = [t for t in tokens if re.search(r"\b" + re.escape(t) + r"\b", text)]
    if not relevant:
        return True
    window = "\n".join(lines[max(0, lo - 6):min(len(lines), hi + 5)])
    for t in relevant:
        span = func_span(lines, t)
        if span and span[0] - 2 <= lo and hi <= span[1] + 2:
            return True
        if re.search(r"\b" + re.escape(t) + r"\b", window):
            return True
    return False


QUOTE = re.compile(r"[\"“]([A-Z][^\"”]{10,}?[.!?])[\"”]")
TICK = re.compile(r"`([^`]+)`")
CALL = re.compile(r"^([A-Za-z_]\w*)\(.*\)$")
BARE = re.compile(r"^[A-Za-z_]\w*$")
PATH = re.compile(r"^(crates|scripts|docs|data|web|tests|deploy)/[\w./{},*-]+$")
C_HINT = re.compile(r"\b(sheet|card)\b", re.I)
NEW_HINT = re.compile(r"\bnew\b|\bCreate\b|\bcreate\b|\bTests?\b")


def declared(lines):
    """Names a plan declares in its "Interfaces produced" blocks."""
    names, inside = set(), False
    for line in lines:
        if "Interfaces produced" in line:
            inside = True
        elif not line.strip() or line.startswith("#") or line.lstrip().startswith("- [ ]"):
            inside = False
        if inside:
            for t in TICK.findall(line):
                names.update(re.findall(r"[A-Za-z_]\w*", t))
    return names


def check(path, pats, cnames):
    out = []
    cache = {}
    known = declared(path.read_text().splitlines())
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
            if name and not name.startswith("_") and name not in cnames and name not in known:
                if name not in cache:
                    cache[name] = rust_has(name) or c_word(name)
                if not cache[name] and not is_new:
                    out.append(f"{path}:{n}: unknown name `{name}` (not a C function or macro, not in crates/)")
            if PATH.match(t) and not any(ch in t for ch in "{}*<"):
                if not (ROOT / t).exists() and not is_new:
                    out.append(f"{path}:{n}: missing path `{t}`")
        # a C line reference must sit near a name the same clause gives
        for clause in re.split(r"[;]|\. ", line):
            for m in LINEREF.finditer(clause):
                lo = int(m.group(2))
                hi = int(m.group(3) or lo)
                if hi < lo:  # "1290-93" style
                    hi = lo
                words = set()
                for t in TICK.findall(clause):
                    words.update(w for w in re.findall(r"[A-Za-z_]\w{2,}", t)
                                 if w not in ("rn2", "rnd", "rn1", "the"))
                words.update(CAPS.findall(clause))
                words.discard(m.group(1).split(".")[0].upper())
                if not lineref_ok(m.group(1), lo, hi, words):
                    out.append(f"{path}:{n}: {m.group(0)} does not show any of {sorted(words)[:6]}")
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
