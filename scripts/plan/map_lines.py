#!/usr/bin/env python3
"""Add the `map:` lines of worker reports to scripts/plan/c_rust_map.toml.

  map_lines.py <report>... [--check] [--map FILE]

A report's `map:` section is `map: none`, or `map:` followed by one line per name
(the form is in scripts/plan/brief.py, section Report):

  - <C name> -> <Rust expression> (<file> <symbol>)

An entry that is not in the map yet is added at the end of its table: `[call]` when the
expression has a `{0}`-style argument slot, `[global]` otherwise, written as
`name = { rust = "<expr>", seen = "<file> <symbol>" }` after a comment naming the report.
A name the map has already (in any table) is left alone. A line it cannot read is printed as
`<report>:<line>: <reason>` and nothing is written. With --check nothing is written and the
exit code is 1 when an entry is missing. Standard library only.
"""
import argparse
import re
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
MAP = HERE / "c_rust_map.toml"
HEAD = re.compile(r"^(?:#+\s*|\*\*)?map:(?:\*\*)?\s*(?P<rest>.*)$")
LINE = re.compile(r"^- `?(?P<name>[^`]+?)`? -> `?(?P<rust>.+?)`? \((?P<seen>\S+ \S+)\)\s*$")


def entries(path):
    """([(line_no, name, rust, seen)], [(line_no, reason)]) of one report."""
    lines = path.read_text(encoding="utf-8").splitlines()
    out, bad, i = [], [], 0
    while i < len(lines):
        line = lines[i]
        m = HEAD.match(line.strip()) if not line.startswith(" ") else None
        i += 1
        if not m:
            continue
        rest = m.group("rest").strip()
        if rest == "none":
            continue
        if rest:
            bad.append((i, "text after `map:`: put each name on its own `- ` line (or write `map: none`)"))
            continue
        while i < len(lines) and lines[i].strip():
            n, text = i + 1, lines[i]
            i += 1
            d = LINE.match(text)
            if d:
                out.append((n, d["name"], d["rust"], d["seen"]))
            else:
                bad.append((n, "cannot parse; the form is `- <C name> -> <Rust expression> (<file> <symbol>)`"))
    return out, bad


def key(name):
    return name if re.fullmatch(r"[A-Za-z_]\w*", name) else '"' + name.replace('"', '\\"') + '"'


def render(name, rust, seen):
    return f'{key(name)} = {{ rust = "{rust.replace(chr(92), chr(92) * 2).replace(chr(34), chr(92) + chr(34))}", seen = "{seen}" }}'


def section_of(rust):
    return "call" if re.search(r"\{\d+\}", rust) else "global"


def insert(text, section, lines):
    """Put `lines` after the last non-blank line of `[section]`."""
    rows = text.split("\n")
    start = rows.index(f"[{section}]")
    end = next((j for j in range(start + 1, len(rows)) if rows[j].startswith("[")), len(rows))
    while end - 1 > start and not rows[end - 1].strip():
        end -= 1
    rows[end:end] = lines
    return "\n".join(rows)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("reports", nargs="+")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--map", default=str(MAP))
    a = ap.parse_args(argv)
    mpath = Path(a.map)
    text = mpath.read_text(encoding="utf-8")
    known = set()
    for sec in ("global", "call"):
        known |= set(tomllib.loads(text).get(sec, {}))
    errors, added = [], {"global": [], "call": []}
    for rp in a.reports:
        rpath = Path(rp).expanduser()
        if not rpath.is_file():
            print(f"map_lines.py: no report {rp}", file=sys.stderr)
            return 2
        ents, bad = entries(rpath)
        errors += [f"{rpath.name}:{n}: {why}" for n, why in bad]
        for n, name, rust, seen in ents:
            if name in known:
                continue
            known.add(name)
            sec = section_of(rust)
            head = f"# From the `map:` lines of report {rpath.stem}"
            if head not in added[sec]:
                added[sec].append(head)
            added[sec].append(render(name, rust, seen))
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    missing = sum(1 for v in added.values() for x in v if not x.startswith("#"))
    for sec, v in added.items():
        for x in v:
            if not x.startswith("#"):
                print(f"missing [{sec}] {x}")
    print(f"map_lines: {missing} entr{'y' if missing == 1 else 'ies'} not in the map")
    if a.check:
        return 1 if missing else 0
    for sec, v in added.items():
        if v:
            text = insert(text, sec, v)
    if missing:
        tomllib.loads(text)
        mpath.write_text(text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
