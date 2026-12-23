#!/usr/bin/env python3
"""Add the `map:` lines of worker reports to scripts/plan/c_rust_map.toml.

  map_lines.py <report>... [--check] [--map FILE]

A report's `map:` section is `map: none`, or `map:` followed by one line per name
(the form is in scripts/plan/brief.py, section Report):

  - <C name> -> <Rust expression> (<file> <symbol>)

An entry that is not in the map yet is added at the end of its table: `[call]` when the
expression has a `{0}`-style argument slot or is a call (`self.f()`), `[global]` otherwise, written as
`name = { rust = "<expr>", seen = "<file> <symbol>" }` after a comment naming the report.
A name the map has already (in any table) is left alone. A line it cannot read is printed as
`<report>:<line>: <reason>` and nothing is written. With --check nothing is written and the
exit code is 1 when an entry is missing.

What would be written is checked first, with --check too (the checks of
scripts/tests/test_c_rust_map.py), and a failure exits 1 with nothing written:
  - `seen` is `<file> <symbol>`; the file exists and holds the symbol (a `Type::` prefix is
    dropped: `SimulationWorld::f` is `f`);
  - every identifier of the template is in crates/ (a local such as `sroom_idx` is not);
  - the receiver is `self.`, not a one-letter local (`w.`, `e.`);
  - a call with arguments writes each of C's arguments as `{0}`, `{1}`, ... (a local passed
    by name would never match a call's arguments); `events` and `locale` stay as they are.
--root DIR is the tree `seen` files and crates/ are looked up in (default: the repo).
Standard library only.
"""
import argparse
import re
import subprocess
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


def section_of(name, rust):
    """A dotted C name (`gx.xstart`) is a global, whatever its expression calls."""
    return "global" if "." in name else "call" if re.search(r"\{\d+\}|\w\(", rust) else "global"


STD = set("""self Self Some None Ok Err true false if else let match as in
  min max abs signum len is_some is_none and_then map unwrap_or unwrap clone iter
  def id first""".split())
IDENT = re.compile(r"[A-Za-z_]\w*")
PASSED = {"events", "locale", "self", "true", "false", "None", "crate"}
_found = {}


def in_code(root, word):
    if (root, word) not in _found:
        r = subprocess.run(["grep", "-rqw", "--include=*.rs", "-e", word, str(root / "crates")])
        _found[(root, word)] = r.returncode == 0
    return _found[(root, word)]


def template_words(t):
    t = re.sub(r"\{\d+\}", " ", t)
    t = re.sub(r"\|\w+\|", " ", t)
    t = re.sub(r"\b\d\w*", " ", t)
    return [w for w in IDENT.findall(t) if w not in STD]


def normal_seen(seen):
    f, _, sym = seen.partition(" ")
    return f"{f} {sym.rsplit('::', 1)[-1]}"


def problems(name, rust, seen, root):
    """Why this entry cannot go into the map (the checks of test_c_rust_map.py)."""
    out = []
    if not re.fullmatch(r"[A-Za-z_][\w.\[\]]*", name):
        out.append(f"`{name}` is not a C name (a call is its function's name)")
    if re.match(r"[a-z]\.", rust):
        out.append(f"`{rust}`: the receiver is `self.`, not a local")
    calls = re.findall(r"\w\(([^()]*)\)", rust)
    if any(a.strip() for a in calls) and not re.search(r"\{\d+\}", rust):
        left = [w for a in calls for w in IDENT.findall(a) if w not in PASSED]
        if left:
            out.append(f"`{rust}`: a call with arguments writes each of C's arguments as {{0}}, {{1}}, ... (`{left[0]}` is a local)")
    f, _, sym = normal_seen(seen).partition(" ")
    path = root / f
    if not path.is_file():
        out.append(f"seen: no file {f}")
    elif sym and not re.search(r"\b" + re.escape(sym) + r"\b", path.read_text(errors="replace")):
        out.append(f"seen: `{sym}` is not in {f}")
    out += [f"`{w}` is nowhere in crates/" for w in template_words(rust) if not in_code(root, w)]
    return out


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
    ap.add_argument("--root", default=str(HERE.parents[1]))
    a = ap.parse_args(argv)
    mpath = Path(a.map)
    root = Path(a.root)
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
            seen = normal_seen(seen)
            errors += [f"{rpath.name}:{n}: {name}: {why}" for why in problems(name, rust, seen, root)]
            sec = section_of(name, rust)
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
