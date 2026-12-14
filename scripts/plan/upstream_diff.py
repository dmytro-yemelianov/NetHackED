#!/usr/bin/env python3
"""The work list of a new NetHack version: what changed between two C trees, as cards, not as a search.

usage: upstream_diff.py <old C tree> <new C tree> [--root REPO] [--no-data] [--max-diff N]

Diffs `src/` and `include/` of the two trees and prints a Markdown work list. It never edits the
repository (the generators write into a temporary folder). Sections:

  * the C functions of the logic index (the mechanics functions: RNG draws, messages, prompts) that
    changed, were added or were removed, found by name in each tree with the line ranges of that tree,
    so a function that only moved inside its file, or to another file, is no change;
    grouped by the cards (`### Task` of the plans, by their **Ports** lines) that ported each
    function; for each: the changed lines, the Rust files that cite it (`rust_src`), its tests
    (`rust_test`), the oracle traces that call it and what `tests/oracle/coverage.tsv` says of the
    changed lines, and the parity rows whose Evidence names those files or tests;
  * changed functions without mechanics, and changes outside any function (data in a .c file, headers);
  * the changed texts (a diff of the message tables each tree gives, `c_logic.py --messages`);
  * the changed data (`c_tables.py` run on each tree, the TOML tables compared);
  * the macros of `include/` whose values changed, with the mechanics functions that use them.

Function bodies are found by the regex parser of scripts/extract/c_logic.py in both trees (the same
rule on both sides); the Rust columns come from the committed logic index of the old tree. Equal
trees print "Nothing to do". Standard library only (it runs c_tables.py and diff as subprocesses).
"""
import argparse
import bisect
import collections
import csv
import difflib
import json
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts" / "extract"))
sys.path.insert(0, str(HERE))
import c_logic  # noqa: E402
import call_clusters  # noqa: E402
import milestones  # noqa: E402
import nhversion as nhv  # noqa: E402  (the one place that names the C version)

HUNK = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
DEFINE = re.compile(r"^[ \t]*#[ \t]*define[ \t]+(\w+)(\([^)]*\))?[ \t]*(.*)$")
TASK = re.compile(r"^### Task ([^:]+):\s*(.*)$", re.M)
SCOPES = ("src", "include")
USERS_SHOWN = 8


# ---------------------------------------------------------------- reading the trees

def tree_files(tree):
    """{relative path: absolute} of every file under src/ and include/ of `tree`."""
    out = {}
    for sub in SCOPES:
        base = Path(tree) / sub
        for p in sorted(base.rglob("*")) if base.is_dir() else []:
            if p.is_file():
                out[p.relative_to(tree).as_posix()] = p
    return out


def read(path):
    return Path(path).read_text(errors="replace") if path else ""


def file_hunks(old, new):
    """[(old_start, old_len, new_start, new_len)] of `diff -U0`; a missing side is an empty file."""
    p = subprocess.run(["diff", "-U0", str(old or os.devnull), str(new or os.devnull)],
                       capture_output=True, text=True, errors="replace")
    out = []
    for ln in p.stdout.splitlines():
        m = HUNK.match(ln)
        if m:
            out.append((int(m.group(1)), int(m.group(2) if m.group(2) is not None else 1),
                        int(m.group(3)), int(m.group(4) if m.group(4) is not None else 1)))
    return out


def functions_of(text):
    """[{name, line, end, mech}] of every top-level function body of a C file, by the regex parser."""
    stripped = c_logic.strip_c(text)
    starts = [0] + [m.end() for m in re.finditer("\n", stripped)]
    mech = {(r["name"], r["line"]) for r in c_logic.parse_regex(text)[0] if c_logic.carries(r)}
    out = []
    for name, npos, _op, cl in c_logic.find_bodies(stripped):
        line = bisect.bisect_right(starts, npos)
        out.append({"name": name, "line": line, "end": bisect.bisect_right(starts, cl),
                    "mech": (name, line) in mech})
    return out


def body(lines, fn):
    return [ln.rstrip() for ln in lines[fn["line"] - 1:fn["end"]]]


def in_functions(funcs, start, length):
    """True when every line of start..start+length-1 (or the insertion point after `start`) lies in a function."""
    if length == 0:
        return any(f["line"] <= start < f["end"] for f in funcs)
    return all(any(f["line"] <= n <= f["end"] for f in funcs) for n in range(start, start + length))


# ---------------------------------------------------------------- the function comparison

class Change:
    def __init__(self, kind, name, old=None, new=None, old_file=None, new_file=None):
        self.kind, self.name, self.old, self.new = kind, name, old, new
        self.old_file, self.new_file = old_file, new_file
        self.lines = []        # diff lines: "-text", "+text"
        self.old_changed = []  # changed line numbers of the old tree

    @property
    def mech(self):
        return any(f and f["mech"] for f in (self.old, self.new))

    @property
    def file(self):
        return self.old_file or self.new_file

    def span(self):
        def s(f, fl):
            return f"{fl}:{f['line']}-{f['end']}" if f else "-"
        return f"{s(self.old, self.old_file)} -> {s(self.new, self.new_file)}"


def compare(old_tree, new_tree, rels):
    """-> (changes, outside, hunk count): changes of functions by name, hunks outside every function."""
    ofiles, nfiles = tree_files(old_tree), tree_files(new_tree)
    funcs_old, funcs_new, lines_old, lines_new = {}, {}, {}, {}
    outside, nhunks = [], 0
    for rel in rels:
        o, n = ofiles.get(rel), nfiles.get(rel)
        ot, nt = read(o), read(n)
        lines_old[rel], lines_new[rel] = ot.split("\n"), nt.split("\n")
        isc = rel.endswith(".c")
        funcs_old[rel] = functions_of(ot) if isc and o else []
        funcs_new[rel] = functions_of(nt) if isc and n else []
        hunks = file_hunks(o, n)
        nhunks += len(hunks)
        loose = []
        for a, al, b, bl in hunks:
            if isc and (al == 0 or in_functions(funcs_old[rel], a, al)) and (bl == 0 or in_functions(funcs_new[rel], b, bl)):
                continue  # inside functions: the comparison of the bodies decides
            loose.append((a, al, b, bl))
        # a block moved as a whole (its lines leave and enter outside functions equally) is no change
        removed = collections.Counter(ln.strip() for a, al, _b, _bl in loose for ln in lines_old[rel][a - 1:a - 1 + al] if ln.strip())
        added = collections.Counter(ln.strip() for _a, _al, b, bl in loose for ln in lines_new[rel][b - 1:b - 1 + bl] if ln.strip())
        if loose and removed != added:
            outside.append((rel, loose))
    changes = []
    old_by = collections.defaultdict(list)
    new_by = collections.defaultdict(list)
    for rel in rels:
        for f in funcs_old[rel]:
            old_by[f["name"]].append((rel, f))
        for f in funcs_new[rel]:
            new_by[f["name"]].append((rel, f))
    for name in sorted(set(old_by) | set(new_by)):
        olds, news = list(old_by.get(name, [])), list(new_by.get(name, []))
        pairs = []
        for o in list(olds):                      # the same file first, then any file (a function that moved)
            m = next((n for n in news if n[0] == o[0]), None) or (news[0] if len(olds) == 1 == len(news) else None)
            if m:
                pairs.append((o, m))
                olds.remove(o)
                news.remove(m)
        for (orel, of), (nrel, nf) in pairs:
            ob, nb = body(lines_old[orel], of), body(lines_new[nrel], nf)
            if ob == nb:
                continue
            c = Change("changed", name, of, nf, orel, nrel)
            sm = difflib.SequenceMatcher(None, ob, nb, autojunk=False)
            for tag, i1, i2, j1, j2 in sm.get_opcodes():
                if tag == "equal":
                    continue
                c.lines += ["-" + t for t in ob[i1:i2]] + ["+" + t for t in nb[j1:j2]]
                c.old_changed += list(range(of["line"] + i1, of["line"] + max(i2, i1 + 1)))
            changes.append(c)
        for orel, of in olds:
            changes.append(Change("removed", name, of, None, orel, None))
        for nrel, nf in news:
            changes.append(Change("added", name, None, nf, None, nrel))
    return changes, outside, nhunks


# ---------------------------------------------------------------- texts, macros, data

def message_table(tree, rels):
    """{(function, call, text): [file]} of the message calls of the mechanics functions of the changed .c files."""
    funcs = []
    for rel in rels:
        if not (rel.startswith("src/") and rel.endswith(".c")):
            continue
        p = Path(tree) / rel
        if not p.is_file():
            continue
        for f in functions_of(read(p)):
            if f["mech"]:
                funcs.append({"file": rel[4:], "name": f["name"], "line": f["line"], "end": f["end"]})
    rows = c_logic.message_rows({"functions": funcs}, tree) if funcs else []
    out = collections.defaultdict(list)
    for file, _line, fn, call, text in rows:
        out[(fn, call, text)].append(file)
    return out


def text_changes(old_tree, new_tree, rels):
    old, new = message_table(old_tree, rels), message_table(new_tree, rels)
    gone = {k: collections.Counter(v) for k, v in old.items()}
    came = {k: collections.Counter(v) for k, v in new.items()}
    removed, added = collections.defaultdict(list), collections.defaultdict(list)
    for k in sorted(set(gone) | set(came)):
        d = gone.get(k, collections.Counter()) - came.get(k, collections.Counter())
        a = came.get(k, collections.Counter()) - gone.get(k, collections.Counter())
        for f, n in d.items():
            removed[k[0]] += [(f, k[1], k[2])] * n
        for f, n in a.items():
            added[k[0]] += [(f, k[1], k[2])] * n
    return removed, added


def defines(tree):
    """{macro: frozenset((params, body))} of every #define of include/*.h, comments dropped."""
    out = collections.defaultdict(set)
    for rel, p in tree_files(tree).items():
        if not rel.startswith("include/") or not rel.endswith(".h"):
            continue
        text = re.sub(r"\\\n", " ", c_logic.COMMENT_RE.sub(lambda m: m.group(1) or " ", read(p)))
        for ln in text.split("\n"):
            m = DEFINE.match(ln)
            if m:
                out[m.group(1)].add((m.group(2) or "", re.sub(r"\s+", " ", m.group(3)).strip()))
    return {k: frozenset(v) for k, v in out.items()}


def macro_users(trees, names):
    """{macro: sorted mechanics functions of the .c files of the trees that use it}."""
    if not names:
        return {}
    rx = re.compile(r"\b(" + "|".join(sorted(map(re.escape, names), key=len, reverse=True)) + r")\b")
    users = collections.defaultdict(set)
    for tree in trees:
        for rel, p in tree_files(tree).items():
            if not (rel.startswith("src/") and rel.endswith(".c")):
                continue
            text = read(p)
            if not rx.search(c_logic.strip_c(text)):
                continue
            stripped = c_logic.strip_c(text).split("\n")
            for f in functions_of(text):
                if f["mech"]:
                    for name in set(rx.findall("\n".join(stripped[f["line"] - 1:f["end"]]))):
                        users[name].add(f["name"])
    return {k: sorted(v) for k, v in users.items()}


def run_tables(tree, out):
    """Run c_tables.py on `tree` into `out`; -> error text or None."""
    env = dict(os.environ, NETHACK_SRC=str(tree))
    p = subprocess.run([sys.executable, str(ROOT / "scripts" / "extract" / "c_tables.py"), "--out", str(out)],
                       capture_output=True, text=True, env=env)
    return None if p.returncode == 0 else (p.stderr.strip().splitlines() or p.stdout.strip().splitlines() or ["failed"])[-1]


SRC_REF = re.compile(r"^([\w/.-]+\.[ch]):\d+(?:-\d+)?$")


def plain(v):
    """The value without the line numbers of its `file.c:123` references: a table moves when C lines move."""
    if isinstance(v, str):
        m = SRC_REF.match(v)
        return m.group(1) if m else v
    if isinstance(v, list):
        return [plain(x) for x in v]
    if isinstance(v, dict):
        return {k: plain(x) for k, x in v.items()}
    return v


def rows_by_key(table):
    out = {}
    for i, r in enumerate(table):
        out[str(r.get("id", r.get("name", i)))] = r
    return out


def data_changes(old_dir, new_dir, cap=40):
    """-> [(file, [line])] of the TOML tables of two generator runs that differ."""
    out = []
    names = sorted({p.name for d in (old_dir, new_dir) for p in Path(d).glob("*.toml")})
    for name in names:
        po, pn = Path(old_dir) / name, Path(new_dir) / name
        if not po.is_file() or not pn.is_file():
            out.append((name, ["only in the " + ("new" if pn.is_file() else "old") + " tree's output"]))
            continue
        if po.read_bytes() == pn.read_bytes():
            continue
        do, dn = plain(tomllib.loads(po.read_text())), plain(tomllib.loads(pn.read_text()))
        if do == dn:
            continue  # only the line numbers of the C references moved
        lines = []
        for key in sorted(set(do) | set(dn)):
            vo, vn = do.get(key), dn.get(key)
            if vo == vn:
                continue
            if isinstance(vo, list) and isinstance(vn, list) and all(isinstance(r, dict) for r in vo + vn):
                if not all("id" in r or "name" in r for r in vo + vn):  # rows without a key: a row added or removed
                    ro, rn = [json.dumps(r, sort_keys=True) for r in vo], [json.dumps(r, sort_keys=True) for r in vn]
                    lines += [f"[{key}] removed: {r[:90]}" for r in ro if r not in rn]
                    lines += [f"[{key}] added: {r[:90]}" for r in rn if r not in ro]
                    continue
                ro, rn = rows_by_key(vo), rows_by_key(vn)
                for k in sorted(set(ro) | set(rn)):
                    if k not in rn:
                        lines.append(f"[{key}] {k}: removed")
                    elif k not in ro:
                        lines.append(f"[{key}] {k}: added")
                    elif ro[k] != rn[k]:
                        for f in sorted(set(ro[k]) | set(rn[k])):
                            if ro[k].get(f) != rn[k].get(f):
                                lines.append(f"[{key}] {k}: {f}: {ro[k].get(f)!r} -> {rn[k].get(f)!r}")
            else:
                lines.append(f"{key}: {str(vo)[:60]!r} -> {str(vn)[:60]!r}")
        if not lines:
            lines = ["the file differs in layout only"]
        out.append((name, lines[:cap] + ([f"... {len(lines) - cap} more"] if len(lines) > cap else [])))
    return out


# ---------------------------------------------------------------- the repository's side

def cards_of(root, index):
    """{function: [(plan label, task id, title)]} from the **Ports** lines (and card/sheet names) of the plans."""
    c = call_clusters.default_ctree()
    out = collections.defaultdict(list)
    for p in milestones.plans(root):
        text = p.read_text()
        titles = {m.group(1): m.group(2).strip() for m in TASK.finditer(text)}
        label = re.sub(r"^\d{4}-\d\d-\d\d-", "", p.stem)
        for task, _lane, names, _ports in call_clusters.plan_tasks(text, index, c):
            for n in names:
                out[n].append((label, task, titles.get(task, "")))
    return out


def oracle_tables(root):
    """-> ({function: [coverage rows]}, {function: [trace names that call it]})."""
    cov = collections.defaultdict(list)
    f = root / "tests" / "oracle" / "coverage.tsv"
    if f.is_file():
        with f.open() as fh:
            for r in csv.DictReader(fh, delimiter="\t"):
                cov[r["function"]].append(r)
    calls = collections.defaultdict(set)
    for t in sorted((root / "tests" / "oracle" / "traces").glob("*.trace")) if (root / "tests" / "oracle" / "traces").is_dir() else []:
        for m in re.finditer(r"^call (\w+) ", t.read_text(errors="replace"), re.M):
            calls[m.group(1)].add(t.stem)
    return cov, calls


def unreached(ranges):
    out = set()
    for part in (ranges or "").split(","):
        if part:
            a, _, b = part.partition("-")
            out.update(range(int(a), int(b or a) + 1))
    return out


def parity_rows(root):
    """[(file, first cell, evidence cell, second cell)] of the tables of docs/parity/ that have an Evidence column."""
    out = []
    for name in call_clusters.PARITY_DOCS:
        p = root / "docs" / "parity" / name
        if not p.is_file():
            continue
        col = None
        for ln in p.read_text().splitlines():
            if not ln.startswith("|"):
                col = None if ln.strip() == "" else col
                continue
            cells = call_clusters.split_cells(ln)
            if "Evidence" in cells:
                col = cells.index("Evidence")
            elif col is not None and col < len(cells) and not set(cells[0]) <= set("-: "):
                out.append((name, cells[0], cells[col], cells[1] if len(cells) > 1 else ""))
    return out


def rust_names(paths):
    """Patterns that name a Rust file or test in an Evidence cell: `sim/mgear/pickup.rs`, `mpickup_tests`."""
    pats = []
    for rel in paths:
        parts = rel.split("/")
        if len(parts) > 2 and parts[1] == "src":
            rest = "/".join(parts[2:])
            pats.append(re.compile(r"(?<![\w.-])(?:[\w-]+/)?" + re.escape(rest) + r"(?![\w])"))
        elif len(parts) > 2 and parts[1] == "tests":
            stem = parts[-1].removesuffix(".rs")
            pats.append(re.compile(r"(?<![\w/.-])" + re.escape(stem) + r"(?![\w])"))
    return pats


# ---------------------------------------------------------------- the report

def fmt_change(c, rec, cov, calls, prows, max_diff):
    out = []
    kind = {"changed": "changed", "added": "added", "removed": "removed"}[c.kind]
    out.append(f"- `{c.name}` {kind}: `{c.span()}`")
    if c.lines:
        shown = c.lines[:max_diff]
        out.append("  ```diff")
        out += ["  " + ln for ln in shown]
        if len(c.lines) > len(shown):
            out.append(f"  ... {len(c.lines) - len(shown)} more changed lines")
        out.append("  ```")
    if rec:
        src = [f"crates/{p}" for p in rec.get("rust_src", [])]
        tests = [f"crates/{p}" for p in rec.get("rust_test", [])]
        out.append("  - Rust: " + (", ".join(f"`{p}`" for p in src) or "none cite it"))
        out.append("  - tests: " + (", ".join(f"`{p}` (`{Path(p).stem}`)" for p in tests) or "none"))
        paths = rec.get("rust_src", []) + rec.get("rust_test", [])
        hits = [(f, r, w) for f, r, ev, w in prows if any(rx.search(ev) for rx in rust_names(paths))]
        out.append("  - parity rows: " + ("; ".join(f"{f} \"{r}\" ({w[:48]})" if w else f"{f} \"{r}\"" for f, r, w in hits) or "none"))
    else:
        out.append("  - Rust: no counterpart in the committed logic index" + (" (a new function)" if c.kind == "added" else ""))
    rows = cov.get(c.name, [])
    trace = sorted(calls.get(c.name, ()))
    if rows:
        miss = set()
        for r in rows:
            miss |= unreached(r["not_reached"])
        lines = sorted(set(c.old_changed))
        hit = [n for n in lines if n not in miss]
        r0 = rows[0]
        out.append(f"  - oracle: coverage.tsv `{r0['file']}`: {r0['reached']} of {r0['lines']} lines reached (cards "
                   + ", ".join(sorted({r['card'] for r in rows})) + ")"
                   + (f"; changed lines {_ranges(hit)} reached" if hit else "")
                   + (f"; changed lines {_ranges([n for n in lines if n in miss])} NOT reached by any scenario" if [n for n in lines if n in miss] else ""))
    else:
        out.append("  - oracle: no row in tests/oracle/coverage.tsv")
    if trace:
        out.append(f"  - traces that call it ({len(trace)}): " + ", ".join(f"`{t}`" for t in trace))
    elif rows:
        out.append("  - traces that call it: none record its calls (`@calls`); the scenarios of the coverage rows reach it")
    return out


def _ranges(nums):
    nums = sorted(set(nums))
    parts, i = [], 0
    while i < len(nums):
        j = i
        while j + 1 < len(nums) and nums[j + 1] == nums[j] + 1:
            j += 1
        parts.append(str(nums[i]) if i == j else f"{nums[i]}-{nums[j]}")
        i = j + 1
    return ",".join(parts)


def render(old_tree, new_tree, root, with_data=True, max_diff=14):
    ofiles, nfiles = tree_files(old_tree), tree_files(new_tree)
    rels = sorted(set(ofiles) | set(nfiles))
    changed = [r for r in rels if read(ofiles.get(r)) != read(nfiles.get(r))]
    ver = lambda t: ".".join(map(str, nhv.version(t) or ("?",)))  # noqa: E731
    head = [f"# A new version of NetHack: {ver(old_tree)} -> {ver(new_tree)}", "",
            f"Old tree `{old_tree}`, new tree `{new_tree}`; `src/` and `include/` compared. Nothing in the repository was edited.", ""]
    if not changed:
        return "\n".join(head + ["Nothing to do: the two trees are equal in `src/` and `include/`.", ""])
    changes, outside, nhunks = compare(old_tree, new_tree, changed)
    removed, added = text_changes(old_tree, new_tree, changed)
    omac, nmac = defines(old_tree), defines(new_tree)
    macros = sorted(k for k in set(omac) | set(nmac) if omac.get(k) != nmac.get(k))
    users = macro_users((old_tree, new_tree), macros)
    data, data_err = [], None
    if with_data:
        with tempfile.TemporaryDirectory(prefix="upstream_diff_") as tmp:
            e_old, e_new = run_tables(old_tree, Path(tmp) / "old"), run_tables(new_tree, Path(tmp) / "new")
            if e_old or e_new:
                data_err = ("old tree: " + e_old if e_old else "") + ("; " if e_old and e_new else "") + ("new tree: " + e_new if e_new else "")
            else:
                data = data_changes(Path(tmp) / "old", Path(tmp) / "new")
    mech = [c for c in changes if c.mech]
    rest = [c for c in changes if not c.mech]
    texts = sorted(set(removed) | set(added))
    if not (mech or rest or outside or texts or macros or data or data_err):
        return "\n".join(head + [f"Nothing to do: the trees differ in {nhunks} hunks in {len(changed)} files, "
                                 "but no function, text, table or macro changed; code only moved.", ""])
    index_path = nhv.data_dir(root, old_tree) / "logic-index.json"
    index = call_clusters.load_index(index_path) if index_path.is_file() else {}
    cards = cards_of(root, index)
    cov, calls = oracle_tables(root)
    prows = parity_rows(root)

    # grouping: by the cards that ported the function
    groups = collections.OrderedDict()
    for p in milestones.plans(root):
        label = re.sub(r"^\d{4}-\d\d-\d\d-", "", p.stem)
        for m in TASK.finditer(p.read_text()):
            groups[(label, m.group(1))] = (m.group(2).strip(), [])
    nocard = []
    per_milestone = collections.Counter()
    for c in sorted(mech, key=lambda c: (c.file or "", (c.old or c.new)["line"])):
        hit = cards.get(c.name, [])
        for label, task, _t in hit:
            groups[(label, task)][1].append(c)
        if not hit:
            nocard.append(c)
        for label in sorted({h[0] for h in hit}) or ["(no card)"]:
            per_milestone[label.split("-")[0]] += 1
    n = collections.Counter(c.kind for c in mech)
    out = head + ["## Summary", "",
                  f"- mechanics functions (logic index): {n['changed']} changed, {n['added']} added, {n['removed']} removed",
                  f"- other functions changed: {len(rest)}; hunks outside functions: {sum(len(h) for _, h in outside)} in {len(outside)} files",
                  f"- message texts changed: {sum(len(removed[k]) + len(added[k]) for k in texts)} lines in {len(texts)} functions",
                  f"- data tables changed: {len(data)} files" + (f" (generator failed: {data_err})" if data_err else ""),
                  f"- macros of `include/` changed: {len(macros)}", ""]
    if per_milestone:
        out += ["Changed mechanics functions by milestone (a function counts once for each card that ported it):", ""]
        out += [f"- {k}: {v}" for k, v in sorted(per_milestone.items())]
        out.append("")
    out += ["## Work list by card", ""]
    shown = False
    for (label, task), (title, cs) in groups.items():
        if not cs:
            continue
        shown = True
        out += [f"### {label} · Task {task}" + (f": {title}" if title else ""), ""]
        for c in cs:
            out += fmt_change(c, index.get(c.name), cov, calls, prows, max_diff)
        out.append("")
    if nocard:
        shown = True
        out += ["### In no card's Ports line", ""]
        for c in nocard:
            out += fmt_change(c, index.get(c.name), cov, calls, prows, max_diff)
        out.append("")
    if not shown:
        out += ["No mechanics function changed.", ""]
    if rest:
        out += ["## Other functions changed (no RNG, message or prompt)", ""]
        out += [f"- `{c.name}` {c.kind}: `{c.span()}`" for c in rest]
        out.append("")
    if outside:
        out += ["## Changes outside functions", ""]
        for rel, hunks in outside:
            out.append(f"- `{rel}`: " + ", ".join(f"-{a}" + (f",{al}" if al != 1 else "") + f" +{b}" + (f",{bl}" if bl != 1 else "") for a, al, b, bl in hunks[:12])
                       + (f" ... {len(hunks) - 12} more" if len(hunks) > 12 else ""))
        out.append("")
    out += ["## Changed texts", ""]
    if texts:
        for fn in texts:
            out.append(f"- `{fn}`")
            out += [f"  - `-` `{call}` {text!r} ({f})" for f, call, text in removed.get(fn, [])]
            out += [f"  - `+` `{call}` {text!r} ({f})" for f, call, text in added.get(fn, [])]
    else:
        out.append("None: the message tables of the changed files are the same.")
    out.append("")
    out += ["## Changed data", ""]
    if data_err:
        out.append(f"The generator `c_tables.py` failed: {data_err}. Fix it for the new tree (counts and symbols are checked there) and compare again.")
    elif data:
        for name, lines in data:
            out += [f"- `{name}`"] + [f"  - {ln}" for ln in lines]
    else:
        out.append("None: `c_tables.py` gives the same tables on both trees." if with_data else "Skipped (`--no-data`).")
    out.append("")
    out += ["## Changed macros of `include/`", ""]
    if macros:
        for k in macros:
            o, w = omac.get(k), nmac.get(k)
            what = "added" if o is None else "removed" if w is None else "value changed"
            fmt = lambda s: " | ".join((p + " " + b).strip() for p, b in sorted(s))[:80] if s else "-"  # noqa: E731
            u = users.get(k, [])
            out.append(f"- `{k}` {what}: `{fmt(o)}` -> `{fmt(w)}`; used by "
                       + (", ".join(f"`{x}`" for x in u[:USERS_SHOWN]) + (f" and {len(u) - USERS_SHOWN} more" if len(u) > USERS_SHOWN else "") if u else "no mechanics function"))
    else:
        out.append("None.")
    out.append("")
    return "\n".join(out)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("old", help="the C tree the port follows now")
    ap.add_argument("new", help="the new C tree")
    ap.add_argument("--root", default=str(ROOT), help="the repository whose logic index, plans, tests and parity tables are read")
    ap.add_argument("--no-data", action="store_true", help="skip the generator runs")
    ap.add_argument("--max-diff", type=int, default=14, help="changed lines shown for each function")
    a = ap.parse_args(argv)
    for t in (a.old, a.new):
        if not (Path(t) / "src").is_dir() or not (Path(t) / "include").is_dir():
            sys.exit(f"upstream_diff: {t} has no src/ and include/")
    print(render(Path(a.old).resolve(), Path(a.new).resolve(), Path(a.root).resolve(), not a.no_data, a.max_diff))
    return 0


if __name__ == "__main__":
    sys.exit(main())
