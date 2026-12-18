#!/usr/bin/env python3
"""Logic map of the NetHack C tree: which functions carry mechanics (RNG draws,
messages, prompts) and which of them Rust code already cites.

  --build   parse C (clang, regex fallback) -> logic-index.json + logic-coverage.md
  --join    refresh only the Rust columns from the committed index (no C needed)
  --check   --join in memory; exit 1 if the committed files differ
  --sheet F   port sheet of function F: its events in source order (needs clang and C)
  --card T    what a command function, function or file reaches, at most 40 lines
  --stubs P   Rust handler stubs and a dispatch match for the functions named P*
  --messages  write data/<version>/logic-messages.tsv (every message call and its text)

Standard library only. C tree: $NETHACK_SRC, else the default of scripts/nhversion.py.
"""
import argparse
import bisect
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)
INDEX = nhv.data_dir(ROOT) / "logic-index.json"
MESSAGES = nhv.data_dir(ROOT) / "logic-messages.tsv"
COVERAGE = ROOT / "docs" / "parity" / "logic-coverage.md"
CACHE = ROOT / "target" / "c-logic-cache"
FORMAT = 2  # bump to invalidate the per-file cache

RNG = set("rn2 rnd rn1 rnl rne rnz d ROLL_FROM".split())
MSG = set(
    "pline pline1 You You1 Your Your1 You_feel You_cant You_hear You_see pline_The "
    "There verbalize verbalize1 urgent_pline custompline Norep pline_mon pline_xy "
    "You_buf".split()
)
PROMPTS = {"getobj": "item", "getdir": "direction", "getpos": "position", "getlin": "text"}
for _n in "yn y_n ynq ynaq yn_function nyaq ynNaq paranoid_query paranoid_ynq".split():
    PROMPTS[_n] = "yesno"
for _n in "select_menu display_pickinv query_objlist askchain".split():
    PROMPTS[_n] = "menu"
KEYWORDS = set("if while for switch else do return sizeof case defined".split())
CASE_RE = re.compile(r"\bcase\s+([A-Z][A-Z0-9]*_\w+)\s*:")
CALL_RE = re.compile(r"(?<![\w.>])([A-Za-z_]\w*)\s*\(")
HERO_RE = re.compile(r"[!=]=\s*&\s*gy\.youmonst\b|&\s*gy\.youmonst\s*[!=]=")


def have_clang():
    return bool(shutil.which("clang")) and not os.environ.get("C_LOGIC_NO_CLANG")


# ---------------------------------------------------------------- shared

def new_rec(name, line, end):
    return {"name": name, "line": line, "end": end, "rng": 0, "msg": 0,
            "prompts": [], "callees": set(), "cases": [], "hero": False}


def note_call(rec, name):
    """Count one call of `name` into the record."""
    if name in RNG:
        rec["rng"] += 1
    elif name in MSG:
        rec["msg"] += 1
    elif name in PROMPTS and PROMPTS[name] not in rec["prompts"]:
        rec["prompts"].append(PROMPTS[name])
    if name not in KEYWORDS:
        rec["callees"].add(name)


def carries(rec):
    return bool(rec["rng"] or rec["msg"] or rec["prompts"])


def finish(rec, stripped_lines):
    """Cases from source text, flags from counts; callees become a sorted list."""
    text = "\n".join(stripped_lines[rec["line"] - 1:rec["end"]])
    seen = []
    for m in CASE_RE.finditer(text):
        if m.group(1) not in seen:
            seen.append(m.group(1))
    rec["cases"] = seen[:40]
    flags = []
    if rec["end"] - rec["line"] + 1 > 200 or rec["rng"] >= 20:
        flags.append("god")
    if rec["hero"]:
        flags.append("hero_branch")
    rec["flags"] = flags
    rec["callees"] = sorted(rec["callees"])
    del rec["hero"]
    return rec


# ---------------------------------------------------------------- regex path

BLANK_RE = re.compile(
    r"//[^\n]*|/\*.*?\*/|\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*'"
    r"|^[ \t]*#(?:\\\n|[^\n])*", re.S | re.M)


def strip_c(text):
    """Blank comments, string/char literals and preprocessor lines; keep newlines."""
    return BLANK_RE.sub(lambda m: re.sub(r"[^\n]", " ", m.group()), text)


def function_name(header):
    """Name of the function whose body follows `header`, or None."""
    h = header.strip()
    while h and not h.endswith(")") and re.search(r"\s[A-Z_][A-Z0-9_]*$", h):
        h = re.sub(r"\s+[A-Z_][A-Z0-9_]*$", "", h)
    if not h.endswith(")") or "=" in h or h.startswith("typedef"):
        return None
    p = h.find("(")
    m = re.search(r"(\w+)$", h[:p].rstrip()) if p > 0 else None
    if not m or m.group(1) in KEYWORDS:
        return None
    return m.group(1)


def find_bodies(stripped):
    """Yield (name, name_pos, open_pos, close_pos) for top-level function bodies."""
    depth, hstart, cur = 0, 0, None
    for m in re.finditer(r"[{};]", stripped):
        ch, pos = m.group(), m.start()
        if pos == 0 or stripped[pos - 1] == "\n":  # NetHack layout: resync at column 0
            depth = 0 if ch == "{" else 1 if ch == "}" else depth
        if ch == "{":
            if depth == 0:
                header = stripped[hstart:pos]
                name = function_name(header)
                if name:
                    npos = hstart + len(header) - len(header.lstrip())
                    npos += header.lstrip().find("(")
                    cur = (name, stripped.rfind(name, hstart, npos + 1), pos)
            depth += 1
        elif ch == "}":
            depth = max(depth - 1, 0)
            if depth == 0:
                if cur:
                    yield cur + (pos,)
                    cur = None
                hstart = pos + 1
        elif depth == 0:
            hstart = pos + 1
            cur = None


def parse_regex(text):
    stripped = strip_c(text)
    lines = stripped.split("\n")
    starts = [0] + [m.end() for m in re.finditer("\n", stripped)]
    line_of = lambda pos: bisect.bisect_right(starts, pos)  # noqa: E731
    recs = []
    for name, npos, op, cl in find_bodies(stripped):
        rec = new_rec(name, line_of(npos), line_of(cl))
        body = stripped[op:cl + 1]
        for m in CALL_RE.finditer(body):
            note_call(rec, m.group(1))
        rec["hero"] = bool(HERO_RE.search(body))
        recs.append(rec)
    return [finish(r, lines) for r in recs], stripped


# ---------------------------------------------------------------- clang path

class Loc:
    """clang omits file/line when equal to the previous node's: carry them."""
    file, inc, line = None, False, 0

    def bare(self, d):
        if d.get("file") is not None:
            self.file, self.inc = d["file"], "includedFrom" in d
        if d.get("line") is not None:
            self.line = d["line"]

    def feed(self, d):
        if not d:
            return
        if "spellingLoc" in d:  # macro: the expansion site is the last one
            self.bare(d["spellingLoc"])
            self.bare(d["expansionLoc"])
        else:
            self.bare(d)


def callee_name(n):
    c = (n.get("inner") or [None])[0]
    while c and c.get("kind") in ("ImplicitCastExpr", "ParenExpr"):
        c = (c.get("inner") or [None])[0]
    if c and c.get("kind") == "DeclRefExpr":
        return c.get("referencedDecl", {}).get("name")
    return None


def is_hero_addr(n):
    while n and n.get("kind") in ("ImplicitCastExpr", "ParenExpr"):
        n = (n.get("inner") or [None])[0]
    if not n or n.get("kind") != "UnaryOperator" or n.get("opcode") != "&":
        return False
    c = (n.get("inner") or [None])[0]
    return bool(c) and (c.get("name") == "youmonst"
                        or c.get("referencedDecl", {}).get("name") == "youmonst")


def collect(rec, n):
    kind = n.get("kind")
    if kind == "CallExpr":
        name = callee_name(n)
        if name:
            note_call(rec, name)
    elif kind == "BinaryOperator" and n.get("opcode") in ("==", "!="):
        rec["hero"] = rec["hero"] or any(is_hero_addr(c) for c in n.get("inner", []))


def scan(st, node, rec=None):
    stack = [node]
    while stack:
        n = stack.pop()
        st.feed(n.get("loc"))
        r = n.get("range")
        if r:
            st.feed(r.get("begin"))
            st.feed(r.get("end"))
        if rec is not None:
            collect(rec, n)
        if n.get("inner"):
            stack.extend(reversed(n["inner"]))


def walk_unit(tu):
    st, recs = Loc(), []
    for n in tu.get("inner", []):
        body = n.get("kind") == "FunctionDecl" and any(
            c.get("kind") == "CompoundStmt" for c in n.get("inner", []))
        if not body:
            scan(st, n)
            continue
        st.feed(n.get("loc"))
        main, name, line = not st.inc, n.get("name"), st.line
        st.feed(n.get("range", {}).get("begin"))
        st.feed(n.get("range", {}).get("end"))
        rec = new_rec(name, line, st.line) if main else None
        for c in n.get("inner", []):
            scan(st, c, rec)
        if rec:
            recs.append(rec)
    return recs


def clang_cmd(path, src, filt=None):
    cmd = ["clang", "-fsyntax-only", "-Wno-everything", "-Xclang", "-ast-dump=json"]
    if filt:  # only declarations whose name contains `filt`, one JSON object each
        cmd += ["-Xclang", "-ast-dump-filter=" + filt]
    cmd += ["-I", str(HERE / "stubs")]
    if src:
        cmd += ["-I", str(Path(src) / "include")]
    return cmd + [str(path)]


def parse_clang(path, src, text):
    p = subprocess.run(clang_cmd(path, src), capture_output=True, timeout=600)
    if p.returncode != 0 or not p.stdout:
        return None
    recs = walk_unit(json.loads(p.stdout))
    del p
    lines = strip_c(text).split("\n")
    return [finish(r, lines) for r in recs]


# ---------------------------------------------------------------- per file

def parse_file_full(path, src=None, use_clang=None):
    """-> {"parser", "total", "functions": [records, mechanics only]}"""
    text = Path(path).read_text(errors="replace")
    use_clang = have_clang() if use_clang is None else use_clang
    recs = parse_clang(path, src, text) if use_clang else None
    parser = "clang"
    if recs is None:
        recs, parser = parse_regex(text)[0], "regex"
    return {"parser": parser, "total": len(recs),
            "functions": [r for r in recs if carries(r)]}


def parse_file(path, src=None, use_clang=None):
    """-> {name: record} for the functions that carry mechanics."""
    res = parse_file_full(path, src, use_clang)
    return {r["name"]: dict(r, parser=res["parser"]) for r in res["functions"]}


def cached_parse(path, src, use_clang, cache_dir):
    data = Path(path).read_bytes()
    mode = "clang" if (have_clang() if use_clang is None else use_clang) else "regex"
    key = hashlib.sha256(data + f"{FORMAT}:{mode}".encode()).hexdigest()
    cf = Path(cache_dir) / (Path(path).name + ".json")
    try:
        c = json.loads(cf.read_text())
        if c["key"] == key:
            return c["res"]
    except (OSError, ValueError, KeyError):
        pass
    res = parse_file_full(path, src, use_clang)
    cf.parent.mkdir(parents=True, exist_ok=True)
    cf.write_text(json.dumps({"key": key, "res": res}))
    return res


# ---------------------------------------------------------------- build

def load_areas(path=HERE / "c_areas.toml"):
    return tomllib.loads(Path(path).read_text())["areas"]


def build(root, files=None, areas=None, use_clang=None, cache_dir=CACHE, old=None):
    """Parse root/src/*.c -> index dict. `files` limits the parse; the rest comes from `old`."""
    areas = load_areas() if areas is None else areas
    src = Path(root) / "src"
    names = sorted(p.name for p in src.glob("*.c"))
    todo = [n for n in names if files is None or n in files]
    missing = [n for n in todo if n not in areas]
    if missing:
        raise SystemExit("c_areas.toml has no area for: " + ", ".join(missing))
    meta, funcs = {}, []
    if files is not None and old:
        meta = {k: v for k, v in old["files"].items() if k not in todo}
        funcs = [f for f in old["functions"] if f["file"] not in todo]
    for n in todo:
        res = cached_parse(src / n, root, use_clang, cache_dir)
        meta[n] = {"area": areas[n], "parser": res["parser"], "total": res["total"]}
        for r in res["functions"]:
            funcs.append(dict(r, file=n, area=areas[n], parser=res["parser"]))
    funcs.sort(key=lambda f: (f["file"], f["line"]))
    names = {f["name"] for f in funcs}
    out = []
    for f in funcs:
        callees = f.pop("callees", None)
        if callees is not None:
            f["calls"] = [c for c in callees if c in names and c != f["name"]]
        out.append(ordered(f))
    return {"version": FORMAT, "files": dict(sorted(meta.items())), "functions": out}


FIELDS = ("name file line end area parser rng msg prompts calls cases flags "
          "rust_src rust_test").split()


def ordered(f):
    f.setdefault("rust_src", [])
    f.setdefault("rust_test", [])
    return {k: f[k] for k in FIELDS}


def dump_index(index):
    sep = {"separators": (",", ":")}
    head = json.dumps({"version": index["version"]}, **sep)[:-1]
    head += ',"files":' + json.dumps(index["files"], sort_keys=True, **sep)
    rows = ",\n".join(json.dumps(f, **sep) for f in index["functions"])
    return head + ',"functions":[\n' + rows + "\n]}\n"


# ---------------------------------------------------------------- join

CITE_LINE = re.compile(r"([A-Za-z0-9_]+\.c):(\d+)")
CITE_NAME = re.compile(r"([A-Za-z0-9_]+\.c)[ \t]+([A-Za-z_]\w*)")


def rust_files(crates):
    for p in sorted(Path(crates).rglob("*.rs")):
        rel = p.relative_to(crates).as_posix()
        if rel.startswith("nethacked-sim/src/owner_persistence/") or "/generated/" in rel:
            continue
        yield p, rel


def join(index, crates):
    """Fill rust_src / rust_test from `file.c:line` and `file.c function` citations."""
    by_file, by_name = {}, {}
    for f in index["functions"]:
        f["rust_src"], f["rust_test"] = [], []
        by_file.setdefault(f["file"], []).append(f)
        by_name.setdefault((f["file"], f["name"]), []).append(f)
    for p, rel in rust_files(crates):
        text = p.read_text(errors="replace")
        cfg = text.find("#[cfg(test)]")
        cfg_line = text.count("\n", 0, cfg) + 1 if cfg >= 0 else None
        parts = rel.split("/")  # a test file beside its source (`oracle/tests.rs`, `names_tests.rs`) is a test too
        in_tests = "tests" in parts[:-1] or re.search(r"(^|_)tests\.rs$", parts[-1]) is not None
        hits = []
        for m in CITE_LINE.finditer(text):
            ln = int(m.group(2))
            hits += [(m.start(), f) for f in by_file.get(m.group(1), []) if f["line"] <= ln <= f["end"]]
        for m in CITE_NAME.finditer(text):
            hits += [(m.start(), f) for f in by_name.get((m.group(1), m.group(2)), [])]
        for pos, f in hits:
            line = text.count("\n", 0, pos) + 1
            key = "rust_test" if in_tests or (cfg_line and line > cfg_line) else "rust_src"
            if rel not in f[key]:
                f[key].append(rel)
    for f in index["functions"]:
        f["rust_src"].sort()
        f["rust_test"].sort()
    return index


# ---------------------------------------------------------------- coverage page

def stats(funcs, total):
    ref = sum(1 for f in funcs if f["rust_src"] or f["rust_test"])
    return [total, len(funcs), ref, sum(1 for f in funcs if f["rust_test"])]


def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "|".join(["---"] + ["---:"] * (len(head) - 1)) + "|"]
    return out + ["| " + " | ".join(str(c) for c in r) + " |" for r in rows]


def render_coverage(index):
    files, funcs = index["files"], index["functions"]
    cols = ["Functions", "Mechanics", "Referenced", "Tested"]
    areas = sorted({m["area"] for m in files.values()})
    area_rows = [[a] + stats([f for f in funcs if f["area"] == a],
                 sum(m["total"] for m in files.values() if m["area"] == a)) for a in areas]
    file_rows = [[n, m["area"]] + stats([f for f in funcs if f["file"] == n], m["total"])
                 for n, m in files.items()]
    fall = [n for n, m in files.items() if m["parser"] == "regex"]
    t = stats(funcs, sum(m["total"] for m in files.values()))
    out = ["# C logic coverage", "",
           "Generated by `scripts/extract/c_logic.py` from `data/nethack-5.0/logic-index.json`; do not edit.",
           "", "A function carries mechanics if it has at least one RNG draw, message or prompt.",
           "Referenced is not the same as ported exactly.", "", "## Totals", ""]
    out += table(["", *cols], [["all"] + t]) + ["", "## By area", ""]
    out += table(["Area", *cols], area_rows) + ["", "## By file", ""]
    out += table(["File", "Area", *cols], file_rows) + ["", "## Regex-fallback files", ""]
    out += ["- `" + n + "`" for n in fall] if fall else ["None."]
    return "\n".join(out) + "\n"


# ---------------------------------------------------------------- sheets

COMMENT_RE = re.compile(r"//[^\n]*|/\*.*?\*/|(\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*')", re.S)
ASSIGN_KINDS = ("BinaryOperator", "CompoundAssignOperator")
LOOP_KINDS = ("WhileStmt", "DoStmt", "ForStmt")


def squash(text):
    """Source text on one line: comments dropped, white space collapsed."""
    return re.sub(r"\s+", " ", COMMENT_RE.sub(lambda m: m.group(1) or " ", text)).strip()


def offset(loc, end=False):
    """Byte offset of a clang location; a macro gives its expansion site (an
    argument of a macro gives where it is spelled)."""
    if "expansionLoc" in loc:
        loc = loc["spellingLoc"] if loc["expansionLoc"].get("isMacroArgExpansion") else loc["expansionLoc"]
    o = loc.get("offset")
    return None if o is None else o + (loc.get("tokLen", 0) if end else 0)


def peel(n):
    while n.get("kind") in ("ImplicitCastExpr", "ParenExpr", "CStyleCastExpr") and n.get("inner"):
        n = n["inner"][0]
    return n


class Sheet:
    """Events of one function, in source order: (C line, nesting depth, text)."""

    def __init__(self, data, mech):
        self.data, self.mech, self.events = data, mech, []
        self.starts = [0] + [m.end() for m in re.finditer(b"\n", data)]

    def span(self, n):
        r = n.get("range") or {}
        if "begin" not in r:
            return 0, 0
        b, e = offset(r["begin"]), offset(r["end"], True)
        return (b, e) if b is not None and e is not None and e >= b else (b or 0, b or 0)

    def text(self, n):
        b, e = self.span(n)
        return squash(self.data[b:e].decode(errors="replace"))

    def add(self, pos, depth, text):
        self.events.append((bisect.bisect_right(self.starts, pos), depth, text))

    def event(self, n, depth, text):
        self.add(self.span(n)[0], depth, text)

    def walk(self, n, d):
        if not n:
            return
        handler = getattr(self, "do_" + n.get("kind", ""), None)
        if handler:
            handler(n, d)
            return
        for c in n.get("inner", []):
            self.walk(c, d)
        self.after(n, d)

    def after(self, n, d):
        """Events of a node whose operands have been walked."""
        k, op = n.get("kind"), n.get("opcode")
        if (k in ASSIGN_KINDS and op and op.endswith("=") and op not in ("==", "!=", "<=", ">=")
                or k == "UnaryOperator" and op in ("++", "--")):
            self.event(n, d, "SET " + self.text(n["inner"][0]))

    def do_CallExpr(self, n, d):
        for c in n.get("inner", []):
            self.walk(c, d)
        name = callee_name(n)
        if name in RNG:
            self.event(n, d, "ROLL " + self.text(n))
        elif name in MSG:
            self.event(n, d, "MSG " + self.message(n, name))
        elif name in PROMPTS:
            self.event(n, d, "ASK " + name)
        elif name in self.mech:
            self.event(n, d, "CALL " + name)

    def message(self, call, name):
        """`<function> <format>`; a macro such as pline1 is named as written."""
        b = self.span(call)[0]
        seg = self.data[b:b + 4000].decode(errors="replace")
        m = re.match(r"(\w+)\s*\(", seg)
        if m and m.group(1) != name and m.group(1) in MSG:
            args = split_args(seg, m.end())
            lit = [a for a in args if a.startswith('"')]
            return f"{m.group(1)} {squash((lit or args or [''])[0])}"
        args = [peel(c) for c in call["inner"][1:]]
        lit = [a for a in args if a.get("kind") == "StringLiteral"]
        return f"{name} {self.text(lit[0] if lit else args[0]) if args else ''}"

    def do_IfStmt(self, n, d):
        i = n.get("hasInit", False) + n.get("hasVar", False)
        inner = n["inner"]
        for c in inner[:i]:
            self.walk(c, d)
        cond, then = inner[i], inner[i + 1]
        self.walk(cond, d)
        self.event(n, d, "IF " + self.text(cond))
        self.walk(then, d + 1)
        if n.get("hasElse"):
            gap = self.data[self.span(then)[1]:self.span(inner[i + 2])[0]]
            at = self.span(then)[1] + max(gap.find(b"else"), 0)
            mark = len(self.events)
            self.walk(inner[i + 2], d + 1)
            if len(self.events) > mark:  # an else with nothing to report is left out
                self.events.insert(mark, (bisect.bisect_right(self.starts, at), d, "ELSE"))

    def do_SwitchStmt(self, n, d):
        i = n.get("hasInit", False) + n.get("hasVar", False)
        inner = n["inner"]
        for c in inner[:i]:
            self.walk(c, d)
        self.walk(inner[i], d)
        self.event(n, d, "SWITCH " + self.text(inner[i]))
        self.walk(inner[i + 1], d + 1)

    def do_CompoundStmt(self, n, d):
        shift = 0  # a switch body: what follows a label sits one level in
        for c in n.get("inner", []):
            if c.get("kind") in ("CaseStmt", "DefaultStmt"):
                shift = 1
                self.label(c, d)
            else:
                self.walk(c, d + shift)

    def label(self, n, d):
        """A CASE line, then the statement it labels one level in."""
        while n.get("kind") in ("CaseStmt", "DefaultStmt"):
            exprs = n["inner"][:-1]
            self.event(n, d, "CASE " + (" ... ".join(self.text(e) for e in exprs) or "default"))
            n = n["inner"][-1]
        self.walk(n, d + 1)

    do_CaseStmt = do_DefaultStmt = label

    def loop(self, n, d, cond, before=(), body=None, after=()):
        for c in before:
            self.walk(c, d)
        self.walk(cond, d)
        self.event(n, d, "LOOP " + (self.text(cond) if cond else "for (;;)"))
        self.walk(body, d + 1)
        for c in after:
            self.walk(c, d + 1)

    def do_WhileStmt(self, n, d):
        self.loop(n, d, n["inner"][-2], body=n["inner"][-1])

    def do_DoStmt(self, n, d):
        body, cond = n["inner"]
        self.event(n, d, "LOOP " + self.text(cond))
        self.walk(body, d + 1)
        self.walk(cond, d + 1)

    def do_ForStmt(self, n, d):
        init, _, cond, inc, body = n["inner"]
        self.loop(n, d, cond, before=[init], body=body, after=[inc])

    def do_ReturnStmt(self, n, d):
        for c in n.get("inner", []):
            self.walk(c, d)
        inner = n.get("inner")
        self.event(n, d, "RET " + self.text(inner[0]) if inner else "RET")

    def do_DeclStmt(self, n, d):
        for v in n.get("inner", []):
            before = len(self.events)
            for c in v.get("inner", []):
                self.walk(c, d)
            if len(self.events) > before and v.get("name"):
                self.event(v, d, "SET " + v["name"])


def function_nodes(path, src, filt):
    """{name: FunctionDecl} of the functions defined in `path` whose name contains `filt`."""
    if not shutil.which("clang"):
        raise SystemExit("clang is needed for sheets")
    p = subprocess.run(clang_cmd(path, src, filt), capture_output=True, text=True, timeout=600)
    dec, pos, out, white = json.JSONDecoder(), 0, {}, re.compile(r"\s*")
    while True:
        pos = white.match(p.stdout, pos).end()
        if pos >= len(p.stdout):
            return out
        node, pos = dec.raw_decode(p.stdout, pos)
        defined = any(c.get("kind") == "CompoundStmt" for c in node.get("inner", []))
        if node.get("kind") == "FunctionDecl" and defined and "includedFrom" not in node.get("loc", {}):
            out[node["name"]] = node


def sheet_events(node, data, mech=()):
    """[(C line, depth, text)] for a FunctionDecl node; `data` is the file's bytes."""
    s = Sheet(data, set(mech) - RNG - MSG - set(PROMPTS))
    for c in node["inner"]:
        if c.get("kind") == "CompoundStmt":
            s.walk(c, 0)
    return s.events


def mech_names(index):
    return {f["name"] for f in index["functions"]} if index else set()


def locate(function, index, src):
    """-> (path of the C file, name) for `name` or `file.c:name`."""
    fname, _, name = function.rpartition(":")
    root = Path(src) / "src"
    if not fname:
        hits = sorted({f["file"] for f in (index or {"functions": []})["functions"] if f["name"] == name})
        if not hits:  # a function without mechanics is not in the index
            pat = re.compile(rf"^{re.escape(name)}\s*\(", re.M)
            hits = [p.name for p in sorted(root.glob("*.c")) if pat.search(p.read_text(errors="replace"))]
        fname = hits[0] if hits else ""
    if not fname or not (root / fname).exists():
        raise SystemExit(f"no function {function} in the C tree")
    return root / fname, name


def sheet_lines(function, src=None, index=None, path=None, mech=None):
    """Port sheet of one function, one line per event, indented two spaces per level."""
    return [text for _, text in numbered_sheet(function, src, index, path, mech)]


def numbered_sheet(function, src=None, index=None, path=None, mech=None):
    src = src or str(nhv.tree(ROOT))
    if path is None:
        path, function = locate(function, index, src)
    nodes = function_nodes(path, src, function)
    if function not in nodes:
        raise SystemExit(f"{function} has no body in {Path(path).name}")
    events = sheet_events(nodes[function], Path(path).read_bytes(), mech_names(index) if mech is None else mech)
    return [(line, "  " * depth + text) for line, depth, text in events]


def card_lines(target, index, limit=40):
    """The mechanics functions `target` reaches within two calls (fewer than 25
    callers each), or the mechanics functions of a file."""
    funcs = index["functions"]
    callers = {}
    for f in funcs:
        for c in f["calls"]:
            callers[c] = callers.get(c, 0) + 1
    by_name = {}
    for f in funcs:
        by_name.setdefault(f["name"], f)

    def row(f, depth):
        pr = ",".join(f["prompts"]) or "-"
        fl = ",".join(f["flags"]) or "-"
        return (f"{'  ' * depth}{f['file']}:{f['line']} {f['name']} rng={f['rng']} msg={f['msg']} "
                f"prompts={pr} flags={fl} rust={len(f['rust_src'])}/{len(f['rust_test'])}")

    rows, skipped = [], []
    if target.endswith(".c"):
        rows = [row(f, 0) for f in funcs if f["file"] == target]
        head = f"# card {target}: {len(rows)} mechanics functions"
    else:
        root = by_name.get(target)
        if not root:
            raise SystemExit(f"{target} is not a mechanics function in the index")
        seen = {target}

        def visit(f, depth):
            for c in f["calls"]:
                if c in seen:
                    continue
                if callers.get(c, 0) >= 25:
                    if c not in skipped:
                        skipped.append(c)
                    continue
                seen.add(c)
                rows.append(row(by_name[c], depth))
                if depth < 2:
                    visit(by_name[c], depth + 1)

        rows.append(row(root, 0))
        visit(root, 1)
        head = f"# card {target}: reaches {len(rows) - 1} mechanics functions within two calls"
    foot = ["skipped (25+ callers): " + ", ".join(skipped)] if skipped else []
    room = limit - 1 - len(foot)
    if len(rows) > room:
        rows = rows[:room - 1] + [f"... {len(rows) - room + 1} more"]
    return [head] + rows + foot


def family_stubs(prefix, index, src):
    """Rust handler stubs for the functions named prefix*, each with its sheet, plus a dispatch."""
    recs = [f for f in index["functions"] if f["name"].startswith(prefix)]
    if not recs:
        raise SystemExit(f"no mechanics function starts with {prefix}")
    mech, out, arms = mech_names(index), [], []
    for fname in sorted({f["file"] for f in recs}):
        path = Path(src) / "src" / fname
        nodes = function_nodes(path, src, prefix)
        data = path.read_bytes()
        for f in (r for r in recs if r["file"] == fname):
            out += [f"// C: {fname} {f['name']}", f"fn {f['name']}(ctx: &mut Ctx) {{"]
            out += [f"    // {'  ' * d}{t}" for _, d, t in sheet_events(nodes[f["name"]], data, mech)]
            out += [f'    todo!("{f["name"]}")', "}", ""]
            tag = "".join(w.capitalize() for w in f["name"][len(prefix):].split("_"))
            arms.append(f"        Tag::{tag} => {f['name']}(ctx),")
    out += ["fn dispatch(tag: Tag, ctx: &mut Ctx) {", "    match tag {", *arms, "    }", "}"]
    return out


STRING_RE = re.compile(r'"((?:\\.|[^"\\])*)"')


def split_args(text, pos):
    """Top-level arguments of the call whose `(` ends just before `pos`."""
    args, depth, cur, i = [], 1, [], pos
    while i < len(text) and i < pos + 4000:
        ch = text[i]
        if ch in "\"'":
            m = re.compile(r"\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])*'").match(text, i)
            end = m.end() if m else i + 1
            cur.append(text[i:end])
            i = end
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth == 0:
                args.append("".join(cur).strip())
                return args
        if ch == "," and depth == 1:
            args.append("".join(cur).strip())
            cur = []
        else:
            cur.append(ch)
        i += 1
    return args


def message_rows(index, src):
    """(file, line, function, call, text) for every message call inside a mechanics function."""
    pat = re.compile(r"(?<![\w.>])(" + "|".join(sorted(MSG)) + r")\s*\(")
    rows = []
    for fname in sorted({f["file"] for f in index["functions"]}):
        recs = [f for f in index["functions"] if f["file"] == fname]
        text = COMMENT_RE.sub(lambda m: m.group(1) or re.sub(r"[^\n]", " ", m.group()),
                              (Path(src) / "src" / fname).read_text(errors="replace"))
        starts = [0] + [m.end() for m in re.finditer("\n", text)]
        for m in pat.finditer(text):
            line = bisect.bisect_right(starts, m.start())
            owner = next((f for f in recs if f["line"] <= line <= f["end"]), None)
            if not owner or starts[line - 1] == m.start():  # outside a function, or its own header
                continue
            args = split_args(text, m.end())
            lit = next((a for a in args[:3] if a.startswith('"')), None)
            body = "".join(STRING_RE.findall(lit)) if lit else "<" + squash(args[0] if args else "") + ">"
            rows.append((fname, line, owner["name"], m.group(1), re.sub(r"\s+", " ", body)))
    return sorted(set(rows))


def render_messages(rows):
    return "".join("\t".join(map(str, r)) + "\n" for r in [("file", "line", "function", "call", "text")] + rows)


# ---------------------------------------------------------------- main

def write_all(index, a):
    Path(a.index).parent.mkdir(parents=True, exist_ok=True)
    Path(a.index).write_text(dump_index(index))
    Path(a.coverage).write_text(render_coverage(index))


def report(a, index):
    """The read-only modes: print (or, for --messages, write) from the committed index."""
    if a.sheet:
        out = [f"{n:5d} {t}" for n, t in numbered_sheet(a.sheet, a.src, index)]
    elif a.card:
        out = card_lines(a.card, join(index, a.crates))
    elif a.stubs:
        out = family_stubs(a.stubs, index, a.src)
    else:
        Path(a.messages_file).write_text(render_messages(message_rows(index, a.src)))
        return 0
    print("\n".join(out))
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    g = ap.add_mutually_exclusive_group(required=True)
    for k in ("build", "join", "check", "messages"):
        g.add_argument("--" + k, action="store_true")
    for k in ("sheet", "card", "stubs"):
        g.add_argument("--" + k, metavar=k.upper()[:4])
    ap.add_argument("--messages-file", default=str(MESSAGES))
    ap.add_argument("--files", help="comma-separated .c names; limits --build")
    ap.add_argument("--src", default=str(nhv.tree(ROOT)))
    ap.add_argument("--index", default=str(INDEX))
    ap.add_argument("--coverage", default=str(COVERAGE))
    ap.add_argument("--crates", default=str(ROOT / "crates"))
    a = ap.parse_args(argv)
    old = json.loads(Path(a.index).read_text()) if Path(a.index).exists() else None
    if a.build:
        files = set(a.files.split(",")) if a.files else None
        index = join(build(a.src, files, old=old), a.crates)
        write_all(index, a)
        n = len(index["functions"])
        print(f"{sum(m['total'] for m in index['files'].values())} functions, {n} mechanics")
        return 0
    if old is None:
        print("no committed index; run --build", file=sys.stderr)
        return 1
    if a.sheet or a.card or a.stubs or a.messages:
        return report(a, old)
    index = join(old, a.crates)
    if a.join:
        write_all(index, a)
        return 0
    stale = [p for p, text in ((a.index, dump_index(index)), (a.coverage, render_coverage(index)))
             if not Path(p).exists() or Path(p).read_text() != text]
    for p in stale:
        print("stale (run c_logic.py --join): " + p, file=sys.stderr)
    return 1 if stale else 0


if __name__ == "__main__":
    sys.exit(main())
