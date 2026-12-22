#!/usr/bin/env python3
"""Apply the `rows:` sections of worker reports to the parity tables in docs/parity/.

  apply_rows.py <report>... [--check] [--later-wins] [--parity DIR] [--findings FILE]

A report's `rows:` section is the line `rows:` (or `rows: none`) followed by one
line per row, nothing else, no wrapping (the form is in scripts/plan/brief.py,
section Report):

  - <table file> "<row's first cell>" -> done | <note> | <evidence>
  - <table file> "<row's first cell>" -> 🟡 | <note> | <evidence>
  - <table file> "<row's first cell>" -> lower: 🟡 | <note> | <evidence>

<table file> is `objects-dungeon.md` or `docs/parity/objects-dungeon.md`. The status
cell becomes `✅ PRESENT` for `done` and `🟡 PARTIAL` for `🟡`; the note goes into
the table's last column and the evidence into its `Evidence` column, each replacing
the old cell. A row that two reports of one call write is refused
(`<row>: written by <a>:<line> and <b>:<line>`; a gate writes such a row itself, from both),
unless --later-wins: then the later report wins. A row at `✅ PRESENT` is never lowered unless the line says `lower:`:
a `🟡` line for it is printed as `kept` and changes nothing. Reports are read in the
order given and the state is kept in memory.

A report's `findings:` line, and its `gr14:` line (`F108, F160, GR14-3`, bare ids of
findings or of a gate review, or `none`) sets the Status cell (last column) of
each such row of docs/findings.md (--findings FILE) to `fixed (<slice>, <sha>)`: the slice is the report's
file name without its extension, the sha the first one of its `commits:` section. A row already at
that text is left; an id with no row is refused.

Every line is checked before anything is written. A line it cannot parse, a table
file it does not know, a row it cannot find (or finds twice), or a table without
Status and Evidence columns is printed as `<report>:<line>: <reason>` and nothing
is written. Each change is printed `file:line "row": field: old -> new`.

--check prints the same and writes nothing. Exit codes: 0 applied (or nothing to do);
1 a line was refused, or, with --check, a change is pending; 2 usage.
Deterministic. Standard library only.
"""
import argparse
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
LINE_RE = re.compile(r'^- (?P<file>\S+) "(?P<row>.+)" -> (?P<status>lower: 🟡|done|🟡) \| (?P<note>[^|]*?) \| (?P<ev>[^|]*?)\s*$')
HEAD_RE = re.compile(r"^(?:#+\s*|\*\*)?rows:(?:\*\*)?\s*(?P<rest>.*)$")
STATUS = {"done": "✅ PRESENT", "🟡": "🟡 PARTIAL", "lower: 🟡": "🟡 PARTIAL"}
PIPE = re.compile(r"(?<!\\)\|")


def sections(path):
    """[(line_no, text)] of the row lines of every `rows:` section, and [(line_no, reason)] of bad lines."""
    rows, bad = [], []
    lines = path.read_text(encoding="utf-8").splitlines()
    fence = False
    i = 0
    while i < len(lines):
        line = lines[i]
        if line.startswith("```"):
            fence = not fence
        m = HEAD_RE.match(line.strip())
        i += 1
        if not m or (line.startswith(" ") and not fence):
            continue
        rest = m.group("rest").strip()
        if rest and rest != "none":
            bad.append((i, f"text after `rows:`: put each row on its own `- ` line (or write `rows: none`)"))
            continue
        if rest == "none":
            if i < len(lines) and lines[i].startswith("- "):
                bad.append((i + 1, "a row line after `rows: none`: write `rows:` before the rows"))
            continue  # `rows: none` is the whole section: the next line (`findings:`, ...) is not a row
        while i < len(lines) and lines[i].strip():
            nxt = lines[i]
            i += 1
            if nxt.startswith("- "):
                rows.append((i, nxt))
            elif nxt[:1] in (" ", "\t"):
                bad.append((i, "a row continues on a second line: one line per row"))
            else:
                bad.append((i, "cannot parse: a line of the `rows:` section is not a `- ` row line (end the section with a blank line)"))
    return rows, bad


FIND_RE = re.compile(r"^(?:#+\s*|\*\*)?(?:findings|gr14):(?:\*\*)?\s*(?P<rest>.*)$")
COMMIT_RE = re.compile(r"^(?:#+\s*|\*\*)?commits:(?:\*\*)?(?P<rest>.*)$")
SHA_RE = re.compile(r"\b[0-9a-f]{7,40}\b")


def finding_ids(path):
    """([(line_no, id)], [(line_no, reason)]) of a report's `findings:` line."""
    ids, bad = [], []
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        m = FIND_RE.match(line.strip()) if not line.startswith(" ") else None
        if not m:
            continue
        rest = m.group("rest").strip()
        if rest == "none":
            continue
        for tok in [t for t in re.split(r"[,\s]+", rest) if t]:
            if re.fullmatch(r"F\d+|GR\d+-\d+", tok):
                ids.append((n, tok))
            else:
                bad.append((n, f"`{tok}` is not a finding id: write `F33, GR14-3` or `none`"))
    return ids, bad


def first_commit(path):
    """The first sha of the report's `commits:` section (the line and the `- ` lines after it)."""
    lines = path.read_text(encoding="utf-8").splitlines()
    for i, line in enumerate(lines):
        m = COMMIT_RE.match(line.strip())
        if m:
            block = [m.group("rest")]
            for nxt in lines[i + 1:]:
                if not nxt.startswith(("- ", " ")):
                    break
                block.append(nxt)
            hit = SHA_RE.search(" ".join(block))
            return hit.group(0) if hit else None
    return None


def apply_findings(fpath, wants):
    """wants: [(where, id, text)] -> (new file text or None, changes, errors)."""
    lines = fpath.read_text(encoding="utf-8").split("\n")
    errors, changes = [], []
    for where, fid, text in wants:
        hit = [i for i, l in enumerate(lines) if re.match(rf"\|\s*{fid}\s*\|", l)]
        if len(hit) != 1:
            errors.append(f"{where}: finding {fid} is in {fpath.name} {len(hit)} times")
            continue
        i = hit[0]
        marks = [m.start() for m in PIPE.finditer(lines[i])]
        a, b = marks[-2] + 1, marks[-1]
        old = lines[i][a:b].strip()
        if old != text:
            changes.append(f"{fpath.name}:{i + 1} {fid}: status: {old} -> {text}   [{where}]")
            lines[i] = lines[i][:a] + " " + text + " " + lines[i][b:]
    return "\n".join(lines), changes, errors


def parse(line):
    m = LINE_RE.match(line)
    if not m:
        if re.match(r'^- \S+ ".+" -> ', line):
            return None, "status must be `done`, `🟡` or `lower: 🟡`, then ` | <note> | <evidence>` (no `|` inside a field)"
        return None, 'cannot parse; the form is `- <table file> "<row\'s first cell>" -> done | 🟡 | lower: 🟡 | <note> | <evidence>`'
    d = m.groupdict()
    if not d["note"].strip() or not d["ev"].strip():
        return None, "note and evidence must not be empty"
    name = d["file"][len("docs/parity/"):] if d["file"].startswith("docs/parity/") else d["file"]
    if not re.fullmatch(r"[\w-]+\.md", name):
        return None, f"`{d['file']}` is not a parity table file"
    d["file"] = name
    return d, None


class Table:
    """One parity file: its lines, and the rows found by first cell."""

    def __init__(self, path):
        self.path = path
        self.lines = path.read_text(encoding="utf-8").split("\n")
        self.rows = {}  # first cell -> [(line index, status col, evidence col, note col)]
        head = None
        for i, line in enumerate(self.lines):
            if not line.startswith("|"):
                head = None
                continue
            cells = [c.strip() for c in PIPE.split(line.strip().strip("|"))]
            low = [c.lower() for c in cells]
            if head is None and any("status" in c for c in low) and not set("".join(cells)) <= set("-: "):
                st = next(k for k, c in enumerate(low) if "status" in c)
                ev = next((k for k, c in enumerate(low) if "evidence" in c), None)
                head = (len(cells), st, ev, len(cells) - 1)
                continue
            if head is None or set("".join(cells)) <= set("-: "):
                continue
            if len(cells) == head[0]:
                self.rows.setdefault(cells[0], []).append((i, *head[1:]))

    def spans(self, i):
        line, out, start = self.lines[i], [], None
        marks = [m.start() for m in PIPE.finditer(line)]
        return [(a + 1, b) for a, b in zip(marks, marks[1:])]

    def cell(self, i, col):
        a, b = self.spans(i)[col]
        return self.lines[i][a:b].strip()

    def set_cell(self, i, col, text):
        a, b = self.spans(i)[col]
        self.lines[i] = self.lines[i][:a] + " " + text + " " + self.lines[i][b:]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("reports", nargs="+")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--later-wins", action="store_true", help="two reports write one row: the later one wins, no refusal")
    ap.add_argument("--findings", default=str(REPO / "docs" / "findings.md"))
    ap.add_argument("--parity", default=str(REPO / "docs" / "parity"))
    a = ap.parse_args()
    pdir = Path(a.parity)
    tables, errors, changes, kept, seen, written = {}, [], [], [], 0, {}
    wants = []

    for rp in a.reports:
        rpath = Path(rp).expanduser()
        if not rpath.is_file():
            print(f"apply_rows.py: no report {rp}", file=sys.stderr)
            sys.exit(2)
        ids, fbad = finding_ids(rpath)
        errors += [f"{rpath.name}:{n}: {why}" for n, why in fbad]
        sha = first_commit(rpath) if ids else None
        if ids and not sha:
            errors.append(f"{rpath.name}:{ids[0][0]}: `findings:` names rows but the report has no `commits:` sha")
        wants += [(f"{rpath.name}:{n}", fid, f"fixed ({rpath.stem}, {sha})") for n, fid in ids if sha]
        rows, bad = sections(rpath)
        errors += [f"{rpath.name}:{n}: {why}" for n, why in bad]
        for n, text in rows:
            where = f"{rpath.name}:{n}"
            d, why = parse(text)
            if why:
                errors.append(f"{where}: {why}")
                continue
            tpath = pdir / d["file"]
            if not tpath.is_file():
                errors.append(f"{where}: no table file {tpath}")
                continue
            t = tables.setdefault(d["file"], Table(tpath))
            hits = t.rows.get(d["row"], [])
            if not hits:
                errors.append(f'{where}: no row "{d["row"]}" in {d["file"]}')
                continue
            if len(hits) > 1:
                errors.append(f'{where}: row "{d["row"]}" is in {d["file"]} {len(hits)} times (lines '
                              + ", ".join(str(h[0] + 1) for h in hits) + ")")
                continue
            i, st, ev, note = hits[0]
            if ev is None or ev == note:
                errors.append(f"{where}: {d['file']} has no separate Evidence column before the last column")
                continue
            first = written.setdefault((d["file"], d["row"]), (str(rpath), where))
            if first[0] != str(rpath) and not a.later_wins:
                errors.append(f'{d["row"]}: written by {first[1]} and {where}')
                continue
            written[(d["file"], d["row"])] = (str(rpath), where)
            seen += 1
            old = t.cell(i, st)
            new = STATUS[d["status"]]
            if old.startswith("✅") and new.startswith("🟡") and not d["status"].startswith("lower:"):
                kept.append(f'{where}: kept {d["file"]}:{i + 1} "{d["row"]}" at {old} (the line says 🟡 without `lower:`)')
                continue
            for field, col, value in (("status", st, new), ("evidence", ev, d["ev"].strip()), ("note", note, d["note"].strip())):
                before = t.cell(i, col)
                if before != value:
                    changes.append(f'{d["file"]}:{i + 1} "{d["row"]}": {field}: {before} -> {value}   [{where}]')
                    t.set_cell(i, col, value)

    ftext = None
    if wants:
        ftext, fchanges, ferrors = apply_findings(Path(a.findings), wants)
        changes += fchanges
        errors += ferrors
    if errors:
        for e in errors:
            print(e, file=sys.stderr)
        print(f"apply_rows.py: {len(errors)} line(s) refused; nothing written", file=sys.stderr)
        sys.exit(1)
    for c in changes:
        print(c)
    for k in kept:
        print(k)
    print(f"apply_rows: {seen} row line(s), {len(changes)} field change(s), {len(kept)} kept")
    if a.check:
        sys.exit(1 if changes else 0)
    if ftext is not None and ftext != Path(a.findings).read_text(encoding="utf-8"):
        Path(a.findings).write_text(ftext, encoding="utf-8")
    for name, t in sorted(tables.items()):
        text = "\n".join(t.lines)
        if text != t.path.read_text(encoding="utf-8"):
            t.path.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
