#!/usr/bin/env python3
"""Check that the evidence of a ✅ or 🟡 row of docs/parity/*.md points at something.

  check-parity-evidence.py [--root DIR] [--check]

Each table of the four area files (flow-ui, hero, monsters-combat, objects-dungeon) has a status
column; the next column is the evidence. In the evidence of a ✅ PRESENT or 🟡 PARTIAL row, a file
name (`agent/arms/naming.rs`, `play.js`, `crates/nethacked-sim/tests/x.rs`) must match a tracked
file, and a line (`file.rs:1184`, `file.rs:10-20`, `file.rs:5, :9`) must not be past the end of it.
A function or test named in backticks with three or more snake_case words (`a_long_pick_any_menu`)
must occur in the code, or be the name of a code file without its extension. A short path is read as the end of a path (`sim/naming.rs` is `crates/nethacked-sim/src/naming.rs`);
when several files match, one long enough is enough. Rows of ❌ MISSING name what is not there and
are not looked at. Reports file, line, row and what is wrong; --check exits 1 if there is any.
Standard library and git only.
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AREAS = ("flow-ui.md", "hero.md", "monsters-combat.md", "objects-dungeon.md")
EXTS = "rs|mjs|js|py|sh|md|json|tsv|toml|yml"  # not .c and .h: those are C's files
FILE_RE = re.compile(r"(?<![\w./-])((?:[\w.-]+/)*[\w.-]+\.(?:%s))\b((?::\d+(?:-\d+)?(?:,\s*:\d+(?:-\d+)?)*)?)" % EXTS)
NUM_RE = re.compile(r":(\d+)(?:-(\d+))?")
CRATE_SHORT = {"agent", "sim", "core", "data", "i18n", "tui", "arena", "dungeon", "wasm", "types", "kernel", "py"}


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def tracked(root):
    out = subprocess.run(["git", "ls-files"], cwd=root, capture_output=True, text=True, check=True).stdout
    return out.split("\n")[:-1]


def candidates(token, files, here="docs/parity"):
    """Tracked files that `token` (a path or the end of one) can mean."""
    if token.startswith("../"):
        return [f for f in files if f == posixnorm(here + "/" + token)]
    found = [f for f in files if f == token or f.endswith("/" + token)]
    parts = token.split("/")
    if parts[0] in CRATE_SHORT and len(parts) > 1:  # `sim/naming.rs` is `crates/nethacked-sim/src/naming.rs`
        prefix, rest = f"crates/nethacked-{parts[0]}/", "/".join(parts[1:])
        found += [f for f in files if f.startswith(prefix) and (f.endswith("/" + rest) or f == rest)]
    if not found and "tests/" in token and "tests/all/" not in token:
        # the tests of nethacked-sim are modules of one binary: `tests/x.rs` is `tests/all/x.rs`
        return candidates(token.replace("tests/", "tests/all/", 1), files, here)
    return found


def posixnorm(path):
    out = []
    for part in path.split("/"):
        if part == "..":
            out.pop()
        elif part != ".":
            out.append(part)
    return "/".join(out)


def line_counts(root, cands, cache):
    for f in cands:
        if f not in cache:
            try:
                cache[f] = len((root / f).read_text(errors="replace").splitlines())
            except OSError:
                cache[f] = 0
    return [cache[f] for f in cands]


def evidence_rows(path):
    """[(line number, row text, evidence)] of ✅ and 🟡 rows."""
    out, status_col = [], None
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if line.startswith("## "):
            status_col = None
        if not line.startswith("|"):
            continue
        row = cells(line)
        if any("status" in c.lower() for c in row) and not re.search(r"PRESENT|PARTIAL|MISSING|UNSURE", " ".join(row)):
            status_col = next(i for i, c in enumerate(row) if "status" in c.lower())
            continue
        if status_col is None or status_col + 1 >= len(row):
            continue
        if re.match(r"^\W*(PRESENT|PARTIAL)\b", row[status_col]):
            out.append((n, row[0] if status_col else row[0], row[status_col + 1]))
    return out


NAME_RE = re.compile(r"`([a-z][a-z0-9]*(?:_[a-z0-9]+){2,})`")


def code_words(root, files):
    """Every identifier in the tracked code, scripts and web files."""
    words = set()
    for f in files:
        if f.startswith(("crates/", "web/", "scripts/")) and f.endswith((".rs", ".js", ".mjs", ".py", ".sh")):
            words.update(re.findall(r"[A-Za-z_]\w+", (root / f).read_text(errors="replace")))
            words.add(Path(f).stem)  # a test file named without its extension
    return words


def check(root):
    files = tracked(root)
    words = code_words(root, files)
    cache, problems = {}, []
    for name in AREAS:
        path = root / "docs" / "parity" / name
        for n, title, evidence in evidence_rows(path):
            for name_ in NAME_RE.findall(evidence):
                if name_ not in words:
                    problems.append(f"docs/parity/{name}:{n}: `{name_}` is no function or test in the code ({title[:40]})")
            for m in FILE_RE.finditer(evidence):
                token, lines = m.group(1), m.group(2)
                cands = candidates(token, files)
                if not cands:
                    problems.append(f"docs/parity/{name}:{n}: {token} is no tracked file ({title[:40]})")
                    continue
                longest = max(line_counts(root, cands, cache))
                for a, b in NUM_RE.findall(lines):
                    top = int(b or a)
                    if top > longest:
                        problems.append(f"docs/parity/{name}:{n}: {token}:{top} is past the end of the file, {longest} lines ({title[:40]})")
    return problems


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args(argv)
    problems = check(Path(a.root))
    print("\n".join(problems))
    print(f"problems: {len(problems) or 'none'}")
    return 1 if a.check and problems else 0


if __name__ == "__main__":
    sys.exit(main())
