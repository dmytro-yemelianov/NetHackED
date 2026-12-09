#!/usr/bin/env python3
"""Logic map of the NetHack C tree: which functions carry mechanics (RNG draws,
messages, prompts) and which of them Rust code already cites.

  --build   parse C (clang, regex fallback) -> logic-index.json + logic-coverage.md
  --join    refresh only the Rust columns from the committed index (no C needed)
  --check   --join in memory; exit 1 if the committed files differ

Standard library only. C tree: $NETHACK_SRC, else ROOT/NetHack-5.0.0.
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
INDEX = ROOT / "data" / "nethack-5.0" / "logic-index.json"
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


def clang_cmd(path, src):
    cmd = ["clang", "-fsyntax-only", "-Wno-everything", "-Xclang", "-ast-dump=json",
           "-I", str(HERE / "stubs")]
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
        in_tests = "tests" in rel.split("/")[:-1]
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


# ---------------------------------------------------------------- main

def write_all(index, a):
    Path(a.index).parent.mkdir(parents=True, exist_ok=True)
    Path(a.index).write_text(dump_index(index))
    Path(a.coverage).write_text(render_coverage(index))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    g = ap.add_mutually_exclusive_group(required=True)
    for k in ("build", "join", "check"):
        g.add_argument("--" + k, action="store_true")
    ap.add_argument("--files", help="comma-separated .c names; limits --build")
    ap.add_argument("--src", default=os.environ.get("NETHACK_SRC") or str(ROOT / "NetHack-5.0.0"))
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
