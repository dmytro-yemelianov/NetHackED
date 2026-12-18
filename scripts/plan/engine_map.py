#!/usr/bin/env python3
"""Engine map of C functions: where the engine already has them, who calls them, what they need.

  engine_map.py --functions find_ac,setworn   C functions by name (or file.c:name)
  engine_map.py --card S3                     every backticked C function of task S3 of a plan
                                              (--plan, default the M3 equipment plan)
  engine_map.py --cluster M3-05               the functions of a cluster of docs/parity/call-clusters.md
  engine_map.py ... --root DIR                read the tree at DIR (default: this repo)

For each C function, in markdown:
  1. its C location (the index, else the C source);
  2. the engine counterparts: every Rust line of crates/ that cites it (`// C: file.c fn`,
     `file.c:LINE`, the join of scripts/extract/c_logic.py), with the enclosing Rust fn,
     and the callers of each counterpart (`git grep -w`, at most 15);
  3. its C callers, found in the C source (at most 15): file:lines of the calls, engine counterpart;
  4. its C callees: every name the C body (and the index) calls that is a C function or a
     function-like macro of include/*.h, with the Rust that cites it, else the Rust fn of the same
     name (`by name`), else "none" (at most 40; message, RNG and string functions left out);
  5. the C globals and macros it uses that scripts/plan/c_rust_map.toml maps, with the engine
     expression, and the ones it does not map, each with the engine items of the same name up to
     case and underscores (`by name`: a place to look, not a mapping);
  6. its messages (logic-messages.tsv) and where crates/nethacked-i18n has that exact text;
  7. C definitions: the `#define` (with continuation lines) of every macro of include/*.h the
     function uses, and the declaration of every `u.`/`gy.`/`svc.` field, with file:line
     (at most 6 lines each).

  engine_map.py --size --card S3,S4,K2        per card: the C functions resolved, their C lines,
                                              how many have an engine counterpart and how many none,
                                              and a total row (to balance batches by C lines)

sheet_skeleton.py prints this at the head of every skeleton (--no-engine-map hides it).
Deterministic, needs no clang: it reads the index and the C text. Standard library only.
"""
import argparse
import csv
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(REPO / "scripts"))
sys.path.insert(0, str(REPO / "scripts" / "extract"))
sys.path.insert(0, str(HERE))
import c_expr  # noqa: E402
import c_logic  # noqa: E402
import nhversion as nhv  # noqa: E402  (the one place that names the C version)

DEFAULT_PLAN = "docs/superpowers/plans/2026-12-11-m3-equipment.md"
CALLER_CAP = 15
ATOM_CAP = 40
I18N = "crates/nethacked-i18n"
I18N_SUFFIXES = {".rs", ".json", ".tsv", ".toml", ".inc", ".md"}
FN_RE = re.compile(r"^(\s*)(?:(?:pub(?:\([^)]*\))?|const|async|unsafe|extern\s+\"[^\"]*\")\s+)*fn\s+(\w+)")
CHAIN_RE = re.compile(r"(&\s*)?([A-Za-z_]\w*)((?:\s*(?:\.|->)\s*[A-Za-z_]\w*)*)(\s*[(\[])?")
NOT_ATOMS = {"NULL", "TRUE", "FALSE", "EOF", "BUFSZ", "UNUSED", "SIZE_MAX"}
DEF_CAP = 6          # lines per C definition
DEF_VARIANTS = 3     # definitions shown for a macro defined under several #ifdefs
FIELD_HEADS = ("u", "gy", "svc")
DEFINE_RE = re.compile(r"^\s*#\s*define\s+([A-Za-z_]\w*)")
MACRO_NAME_RE = re.compile(r"\b([A-Z][A-Za-z0-9_]*)\b")
CALLEE_CAP = 40      # callees printed; the rest are counted
BY_NAME_CAP = 3      # places printed for a name found by name
STRING_FNS = set("Sprintf Snprintf Strcpy Strcat sprintf snprintf vsnprintf Vsprintf strcmp strncmp strcpy strncpy strcat "
                 "strncat strlen strchr strrchr strstr strcasecmp strncasecmp memcpy memset memcmp memmove".split())
ITEM_FN_RE = re.compile(r"\bfn\s+(\w+)")
ITEM_CONST_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const|static)(?:\s+mut)?\s+(\w+)\s*:")
ITEM_OPEN_RE = re.compile(r"^(\s*)(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum)\s+\w+[^;]*\{\s*$")
ITEM_MEMBER_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*(?::(?!:)|[,({=]|$)")
FIELD_USE_RE = re.compile(r"(?<![\w.>])(u|gy|svc)\s*\.\s*([A-Za-z_]\w*)")


# ---------------------------------------------------------------- the Rust side

class Engine:
    """The citations of crates/: one pass, the same regexes and file filter as c_logic.join."""

    def __init__(self, root):
        self.root = Path(root)
        self.files = {}   # rel (from the repo root) -> lines
        self.cfg = {}     # rel -> line of its first #[cfg(test)], or None
        self.hits = []    # (rel, line, kind, c file, line or name, is_test)
        crates = self.root / "crates"
        if not crates.is_dir():
            return
        for p, rel in c_logic.rust_files(crates):
            text = p.read_text(errors="replace")
            path = "crates/" + rel
            self.files[path] = text.split("\n")
            cfg = text.find("#[cfg(test)]")
            cfg_line = text.count("\n", 0, cfg) + 1 if cfg >= 0 else None
            self.cfg[path] = cfg_line
            in_tests = "tests" in rel.split("/")[:-1]
            for kind, rx in (("line", c_logic.CITE_LINE), ("name", c_logic.CITE_NAME)):
                for m in rx.finditer(text):
                    ln = text.count("\n", 0, m.start()) + 1
                    arg = int(m.group(2)) if kind == "line" else m.group(2)
                    test = bool(in_tests or (cfg_line and ln > cfg_line))
                    self.hits.append((path, ln, kind, m.group(1), arg, test))
        self.by_cfile, self.by_cname = {}, {}
        for h in self.hits:
            self.by_cfile.setdefault(h[3], []).append(h)
            if h[2] == "name":
                self.by_cname.setdefault(h[4], []).append(h)
        self._callers = {}

    def cites(self, recs):
        """Citing Rust lines (path, line, is_test) of C functions `recs` (dicts with file/name/line/end)."""
        out = set()
        for r in recs:
            for h in self.by_cfile.get(r["file"], []):
                if h[2] == "line" and r["line"] <= h[4] <= r["end"] or h[2] == "name" and h[4] == r["name"]:
                    out.add((h[0], h[1], h[5]))
        return sorted(out)

    def cites_by_name(self, name):
        return sorted({(h[0], h[1], h[5]) for h in self.by_cname.get(name, [])})

    def enclosing(self, path, line):
        """Name of the Rust fn a citation at path:line belongs to, or None."""
        lines = self.files.get(path, [])
        i = line - 1
        if not 0 <= i < len(lines):
            return None
        text = lines[i]
        m = FN_RE.match(text)
        if m:
            return m.group(2)
        stripped = text.lstrip()
        if stripped.startswith("//"):  # a comment above the fn it documents
            j = i + 1
            while j < len(lines) and (not lines[j].strip() or lines[j].lstrip().startswith(("//", "#["))):
                j += 1
            m = FN_RE.match(lines[j]) if j < len(lines) else None
            if m:
                return m.group(2)
        ind = len(text) - len(stripped)
        for j in range(i - 1, -1, -1):
            m = FN_RE.match(lines[j])
            if m and len(m.group(1)) < ind:
                return m.group(2)
        return None

    def is_test(self, path, line):
        cfg = self.cfg.get(path)
        stem = path.rsplit("/", 1)[-1][:-3]
        return ("tests" in path.split("/")[:-1] or stem.endswith(("_test", "_tests")) or stem in ("test", "tests")
                or bool(cfg and line > cfg))

    def items(self):
        """name -> [(path, line, kind, is_test)] of the fns, consts, enum variants and struct fields of crates/ (once)."""
        if not hasattr(self, "_items"):
            self._items = {}
            for path, lines in sorted(self.files.items()):
                block = None  # indent of the open struct/enum
                for i, text in enumerate(lines, 1):
                    found = []
                    m, k = ITEM_FN_RE.search(text), "fn"
                    if not m:
                        m, k = ITEM_CONST_RE.match(text), "const"
                    if m:
                        found.append((m.group(1), k))
                    if block is not None:
                        if text.startswith(" " * block + "}") and not text.startswith(" " * (block + 1)):
                            block = None
                        elif len(text) - len(text.lstrip()) == block + 4:
                            m = ITEM_MEMBER_RE.match(text)
                            if m and not m.group(1).startswith("_"):
                                found.append((m.group(1), "member"))
                    else:
                        m = ITEM_OPEN_RE.match(text)
                        block = len(m.group(1)) if m else None
                    for name, kind in found:
                        self._items.setdefault(name, []).append((path, i, kind, self.is_test(path, i)))
        return self._items

    def places(self, name, kinds=None, exact=True):
        """Up to BY_NAME_CAP items called `name` (exact, or up to case and underscores): engine code first."""
        norm = lambda n: n.replace("_", "").lower()  # noqa: E731
        hits = []
        for n, its in self.items().items():
            if n == name if exact else norm(n) == norm(name):
                hits += [(t, p, ln, k, n) for p, ln, k, t in its if kinds is None or k in kinds]
        return sorted(hits)

    def callers(self, name):
        """-> [(path, line)] of the uses of Rust fn `name` outside its definition and comments."""
        if name not in self._callers:
            out = []
            try:
                p = subprocess.run(["git", "-C", str(self.root), "grep", "-n", "-w", "-e", name, "--", "crates/*.rs"],
                                   capture_output=True, text=True, timeout=60)
                rows = [r for r in p.stdout.splitlines() if r]
            except (OSError, subprocess.SubprocessError):
                rows = []
            for r in rows:
                path, _, rest = r.partition(":")
                num, _, text = rest.partition(":")
                if re.search(r"\bfn\s+" + re.escape(name) + r"\b", text) or text.lstrip().startswith("//"):
                    continue
                if path in self.files or not self.files:
                    out.append((path, int(num)))
            self._callers[name] = sorted(set(out))
        return self._callers[name]


# ---------------------------------------------------------------- the C side

class CTree:
    """The C functions: the index first, the C source (regex parse) for those it lacks."""

    def __init__(self, root, src, index_path):
        self.root, self.src = Path(root), Path(src)
        self.index = c_logic.json.loads(Path(index_path).read_text()) if Path(index_path).exists() else None
        self.funcs = [dict(f, indexed=True) for f in (self.index or {"functions": []})["functions"]]
        self.by_name = {}
        for f in self.funcs:
            self.by_name.setdefault(f["name"], []).append(f)
        self._parsed = {}
        self._headers = None

    def parsed(self, fname):
        if fname not in self._parsed:
            p = self.src / "src" / fname
            try:
                recs = c_logic.parse_regex(p.read_text(errors="replace"))[0]
            except OSError:
                recs = []
            self._parsed[fname] = {r["name"]: r for r in recs}
        return self._parsed[fname]

    def headers(self):
        """include/*.h, scanned once per run: (macros, structs, heads).

        macros: name -> [(rel, line, [lines])]; structs: struct tag -> (rel, first line, [lines]);
        heads: `u`/`gy`/`svc` -> struct tag, from the `extern struct TAG NAME;` lines.
        """
        if self._headers is None:
            macros, structs, heads = {}, {}, {}
            for p in sorted((self.src / "include").glob("*.h")):
                lines = p.read_text(errors="replace").split("\n")
                rel = "include/" + p.name
                i = 0
                while i < len(lines):
                    m = DEFINE_RE.match(lines[i])
                    if m:
                        j = i
                        while lines[j].rstrip().endswith("\\") and j + 1 < len(lines):
                            j += 1
                        macros.setdefault(m.group(1), []).append((rel, i + 1, lines[i:j + 1]))
                        i = j
                    m = re.match(r"^\s*(?:typedef\s+)?struct\s+(\w+)\s*\{", lines[i])
                    if m and m.group(1) not in structs:
                        depth, j = 0, i
                        while j < len(lines):
                            depth += lines[j].count("{") - lines[j].count("}")
                            if depth <= 0:
                                break
                            j += 1
                        structs[m.group(1)] = (rel, i + 1, lines[i:j + 1])
                    m = re.match(r"^\s*extern\s+struct\s+(\w+)\s+(\w+)\s*;", lines[i])
                    if m and m.group(2) in FIELD_HEADS:
                        heads[m.group(2)] = m.group(1)
                    i += 1
            heads.setdefault("u", "you")
            self._headers = (macros, structs, heads)
        return self._headers

    def _text(self, path):
        if not hasattr(self, "_texts"):
            self._texts = {}
        if path not in self._texts:
            self._texts[path] = path.read_text(errors="replace")
        return self._texts[path]

    def _heads(self):
        """name -> the C files with a line that starts `name(`, in file order; scanned once per run."""
        if not hasattr(self, "_heads_map"):
            self._heads_map = {}
            for p in sorted((self.src / "src").glob("*.c")):
                for name in dict.fromkeys(re.findall(r"^(\w+)\s*\(", self._text(p), re.M)):
                    self._heads_map.setdefault(name, []).append(p.name)
        return self._heads_map

    def resolve(self, spec):
        """`name` or `file.c:name` -> [record]: the index's, else one parsed from the C source."""
        fname, _, name = spec.rpartition(":")
        hits = [f for f in self.by_name.get(name, []) if not fname or f["file"] == fname]
        if hits:
            return sorted(hits, key=lambda f: (f["file"], f["line"]))
        files = [fname] if fname else self._heads().get(name, [])
        out = []
        for f in files:
            r = self.parsed(f).get(name)
            if r:
                out.append(dict(r, file=f, indexed=False, calls=r["callees"]))
        return out

    def resolved(self, name):
        """True when `name` is a C function in the index or in the C source (cached)."""
        if not hasattr(self, "_resolved"):
            self._resolved = {}
        if name not in self._resolved:
            self._resolved[name] = bool(self.resolve(name))
        return self._resolved[name]

    def body(self, rec):
        """The function's C text with comments, strings and #lines blanked; None without the C tree."""
        try:
            text = (self.src / "src" / rec["file"]).read_text(errors="replace")
        except OSError:
            return None
        return "\n".join(c_logic.strip_c(text).split("\n")[rec["line"] - 1:rec["end"]])


# ---------------------------------------------------------------- the report

def load_messages(path):
    rows = {}
    try:
        with open(path, newline="") as fh:
            for r in csv.DictReader(fh, delimiter="\t", quoting=csv.QUOTE_NONE):
                rows.setdefault((r["file"], r["function"]), []).append(r)
    except OSError:
        pass
    return rows


def text_files(root, rel):
    base = Path(root) / rel
    out = {}
    if base.is_dir():
        for p in sorted(base.rglob("*")):
            if p.is_file() and p.suffix in I18N_SUFFIXES:
                out[p.relative_to(root).as_posix()] = p.read_text(errors="replace").split("\n")
    return out


class EngineMap:
    def __init__(self, root=REPO, src=None, index=None, messages=None, cmap=None):
        self.root = Path(root)
        src = src or str(nhv.tree(self.root))
        self.c = CTree(self.root, src, index or nhv.data_dir(self.root, src) / "logic-index.json")
        self.engine = Engine(self.root)
        self.msgs = load_messages(messages or nhv.data_dir(self.root, src) / "logic-messages.tsv")
        mp = self.root / "scripts" / "plan" / "c_rust_map.toml"
        self.cmap = cmap or (c_expr.CMap(mp, self.root) if mp.exists() else c_expr.CMap())
        self._i18n = None
        known = {f["name"] for f in self.c.funcs}
        self.skip = known | c_logic.RNG | c_logic.MSG | set(c_logic.PROMPTS) | NOT_ATOMS
        self.heads = {k.lstrip("&").split(".")[0] for k in self.cmap.globals if "." in k}

    # -- helpers

    def rust(self, path, line, test=False):
        fn = self.engine.enclosing(path, line)
        return f"`{path}:{line}` fn `{fn}`" if fn else f"`{path}:{line}` (outside a fn)"

    def where(self, rec):
        return f"{rec['file']}:{rec['line']}-{rec['end']}"

    def i18n_find(self, text):
        if self._i18n is None:
            self._i18n = text_files(self.root, I18N)
        raw, esc = text, text.replace("\\", "\\\\").replace('"', '\\"')
        hits = [f"{p}:{i + 1}" for p, ls in self._i18n.items() for i, l in enumerate(ls) if raw in l or esc in l]
        return hits[:2]

    # -- sections

    def counterparts(self, rec):
        cites = self.engine.cites([rec])
        if not cites:
            return ["- none"]
        groups = {}
        for path, line, test in cites:
            groups.setdefault((path, self.engine.enclosing(path, line), test), []).append(line)
        out = []
        for (path, fn, test), lines in sorted(groups.items(), key=lambda kv: (kv[0][0], kv[1][0])):
            at = ",".join(map(str, lines))
            head = f"`{path}:{at}` fn `{fn}`" if fn else f"`{path}:{at}` (outside a fn)"
            out.append(f"- {head}{' [test]' if test else ''}")
            if fn and not test:
                calls = self.engine.callers(fn)
                prod = [c for c in calls if not self.engine.is_test(*c)]
                tests = len(calls) - len(prod)
                if not calls:
                    out.append("  - callers: none")
                    continue
                shown = (prod or calls)[:CALLER_CAP]
                more = f", first {CALLER_CAP}" if len(prod or calls) > CALLER_CAP else ""
                kind = "" if prod or not tests else " in tests only"
                extra = f"; {tests} more in tests" if prod and tests else ""
                out.append(f"  - callers ({len(prod or calls)}{kind}{more}{extra}):")
                out += [f"    - {self.rust(p, ln)}" for p, ln in shown]
        return out

    def rust_of(self, name, recs):
        """The engine counterpart of C `name` as text, at most BY_NAME_CAP places: a Rust fn of that name first
        (cited, or found `by name`), then other places of crates/nethacked-sim, then other crates, tests last;
        a place outside a fn after the ones inside."""
        cites = self.engine.cites(recs) if recs else self.engine.cites_by_name(name)
        places = {}  # (path, fn) -> (path, line, fn, test, by name)
        for p, ln, t in cites:
            places.setdefault((p, self.engine.enclosing(p, ln)), (p, ln, self.engine.enclosing(p, ln), t, False))
        for t, p, ln, _, n in self.engine.places(name, {"fn"}):
            places.setdefault((p, n), (p, ln, n, t, True))
        tier = lambda e: 0 if e[2] == name else 1 if e[0].startswith("crates/nethacked-sim/") else 2  # noqa: E731
        ordered = sorted(places.values(), key=lambda e: (e[3], e[2] is None, tier(e), e[0], e[1]))
        if not ordered:
            return "none"
        shown = [(self.rust(p, ln) if fn else f"`{p}:{ln}` (outside a fn)") + (" (by name)" if by else "")
                 + (" [test]" if t else "") for p, ln, fn, t, by in ordered[:BY_NAME_CAP]]
        return "; ".join(shown) + (f" (+{len(ordered) - BY_NAME_CAP} more)" if len(ordered) > BY_NAME_CAP else "")

    def fn_macro(self, name):
        """(rel, line) of the function-like macro `name` of include/*.h, or None."""
        for rel, line, lines in sorted(self.c.headers()[0].get(name, [])):
            if re.match(rf"\s*#\s*define\s+{re.escape(name)}\(", lines[0]):
                return rel, line
        return None

    def callee_names(self, rec):
        """Every C function or function-like macro the body calls, and the index's `calls`, minus the left-out ones."""
        body = self.c.body(rec) or ""
        names = set(rec.get("calls") or []) | set(c_logic.CALL_RE.findall(body))
        names -= {rec["name"]} | c_logic.MSG | c_logic.RNG | c_logic.KEYWORDS | STRING_FNS
        return sorted(names)

    def callees(self, rec):
        out = []
        for n in self.callee_names(rec):
            recs = self.c.resolve(n)
            mac = None if recs else self.fn_macro(n)
            if recs:
                where = ",".join(sorted({f"{r['file']}:{r['line']}" for r in recs}))
            elif mac:
                where = f"macro, {mac[0]}:{mac[1]}"
            elif self.engine.cites_by_name(n):
                where = "not in the index"
            else:
                continue
            mapped = self.cmap.calls.get(n) if mac else None
            out.append(f"- `{n}` ({where}): " + (f"`{mapped['rust']}` (c_rust_map.toml)" if mapped else self.rust_of(n, recs)))
        shown = out[:CALLEE_CAP]
        if len(out) > CALLEE_CAP:
            shown.append(f"- ... {len(out) - CALLEE_CAP} more callees")
        return shown or ["- none"]

    def c_callers(self, rec):
        """The C functions whose body calls `rec`, found in the C source: file:lines and the engine counterpart."""
        name = rec["name"]
        pat = re.compile(r"(?<![\w.>])" + re.escape(name) + r"\s*\(")
        found = {}
        for p in sorted((self.c.src / "src").glob("*.c")):
            if name not in self.c._text(p):
                continue
            funcs = sorted(self.c.parsed(p.name).values(), key=lambda r: r["line"])
            for i, text in enumerate(c_logic.strip_c(self.c._text(p)).split("\n"), 1):
                if pat.search(text):
                    own = next((r for r in funcs if r["line"] <= i <= r["end"]), None)
                    if own and own["name"] != name:
                        found.setdefault((p.name, own["name"]), []).append(i)
        out = []
        for (f, n), lines in sorted(found.items(), key=lambda kv: (kv[0][0], kv[1][0], kv[0][1])):
            recs = self.c.resolve(f"{f}:{n}")
            out.append(f"- `{n}` ({f}:{','.join(map(str, lines))}): {self.rust_of(n, recs)}")
        shown = out[:CALLER_CAP]
        if len(out) > CALLER_CAP:
            shown.append(f"- ... {len(out) - CALLER_CAP} more callers")
        return shown or ["- none"]

    def candidates(self, names):
        """Lines for the unmapped names the engine has an item for under the same name up to case and underscores."""
        out = []
        for u in names:
            key = u.removesuffix("()").split(".")[-1]
            if "." in u and len(key.replace("_", "")) < 6:
                continue
            hits = self.engine.places(key, exact=False)
            if hits:
                shown = [f"`{p}:{ln}` {k} `{n}`" + (" [test]" if t else "") for t, p, ln, k, n in hits[:BY_NAME_CAP]]
                out.append(f"  - `{u}`: " + "; ".join(shown) + " (by name)")
        if out:
            out.insert(0, "- candidates for an unmapped name, found by name: places to look, not mappings")
        return out

    def atoms(self, rec):
        body = self.c.body(rec)
        if body is None:
            return ["- C source not found: set NETHACK_SRC"]
        m, un = {}, set()
        cm = self.cmap
        member_types = {}
        for t, fs in cm.fields.items():
            for k in fs:
                member_types.setdefault(k, []).append(t)
        for c in CHAIN_RE.finditer(body):
            amp, head, rest, tail = c.groups()
            chain = re.sub(r"\s+", "", (amp or "") + head + rest)
            bare = chain.lstrip("&")
            follow = (tail or "").strip()
            if follow == "[" and bare + "[]" in cm.globals:
                m[bare + "[]"] = cm.globals[bare + "[]"]["rust"]
            elif chain in cm.globals:
                m[chain] = cm.globals[chain]["rust"]
            elif bare in cm.globals:
                m[bare] = cm.globals[bare]["rust"]
            elif follow == "(" and head in cm.calls and not rest:
                m[head + "()"] = cm.calls[head]["rust"]
            elif head in cm.consts and not rest:
                m[head] = cm.consts[head][0]
            elif rest:
                for member in re.findall(r"[A-Za-z_]\w*", rest)[-1:]:
                    for t in member_types.get(member, []):
                        m[f"{member} ({t})"] = cm.fields[t][member]["rust"]
                        break
                if head in self.heads and bare not in cm.globals:
                    un.add(bare)
            elif head in self.skip:
                continue
            elif re.fullmatch(r"[A-Z][A-Z0-9_]+", head) or (re.fullmatch(r"[A-Z][a-z]\w*", head) and follow != "("):
                un.add(head + ("()" if follow == "(" else ""))
        out = [f"- `{k}` -> `{v}`" for k, v in sorted(m.items())]
        un = sorted(un - set(m))
        if un:
            more = f", ... {len(un) - ATOM_CAP} more" if len(un) > ATOM_CAP else ""
            out.append("- unmapped: " + ", ".join(f"`{u}`" for u in un[:ATOM_CAP]) + more)
            out += self.candidates(un[:ATOM_CAP])
        return out or ["- none"]

    def texts(self, rec):
        rows = self.msgs.get((rec["file"], rec["name"]), [])
        out = []
        for r in sorted(rows, key=lambda r: (int(r["line"]), r["call"], r["text"])):
            lead = f"- {r['file']}:{r['line']} {r['call']}: "
            if r["text"].startswith("<"):
                out.append(lead + f"`{r['text']}` (not a literal)")
                continue
            hit = self.i18n_find(r["text"])
            out.append(lead + f"\"{r['text']}\" -> " + (", ".join(f"`{h}`" for h in hit) if hit else "new"))
        return out or ["- none"]

    @staticmethod
    def cap(lines):
        out = [l.rstrip() for l in lines[:DEF_CAP]]
        if len(lines) > DEF_CAP:
            out[-1] += " ..."
        return out

    def field_decl(self, structs, tag, field):
        """(rel, line, [lines]) of `field`'s declaration in `struct tag`, or None; the direct member first."""
        if tag not in structs:
            return None
        rel, first, lines = structs[tag]
        rx = re.compile(rf"(?<![\w.]){re.escape(field)}\s*(?:\[[^\]]*\]\s*)*[;,:]")
        best, depth = None, 0
        for k, text in enumerate(lines):
            if k == 0:
                depth += text.count("{") - text.count("}")
                continue
            code = re.sub(r"/\*.*?(\*/|$)", "", text)
            if rx.search(code) and not code.lstrip().startswith("#"):
                if depth == 1:
                    best = k
                    break
                best = k if best is None else best
            depth += code.count("{") - code.count("}")
        if best is None:
            return None
        end = best
        while end + 1 < len(lines) and ";" not in re.sub(r"/\*.*?(\*/|$)", "", lines[end]):
            end += 1
        return rel, first + best, lines[best:end + 1]

    def definitions(self, rec):
        """The C definitions of the macros and `u.`/`gy.`/`svc.` fields the function uses."""
        body = self.c.body(rec)
        if body is None:
            return ["- C source not found: set NETHACK_SRC"]
        macros, structs, heads = self.c.headers()
        out = []
        names = {n for n in MACRO_NAME_RE.findall(body) if n in macros and n != rec["name"] and n not in NOT_ATOMS}
        for n in sorted(names):
            for rel, line, lines in sorted(macros[n], key=lambda d: (d[0], d[1]))[:DEF_VARIANTS]:
                out += [f"- `{n}` ({rel}:{line})"] + [f"    {l}" for l in self.cap(lines)]
        fields = sorted({(h, f) for h, f in FIELD_USE_RE.findall(body) if h in heads})
        for head, f in fields:
            d = self.field_decl(structs, heads[head], f)
            if d:
                out += [f"- `{head}.{f}` ({d[0]}:{d[1]}, struct {heads[head]})"] + [f"    {l}" for l in self.cap(d[2])]
        return out or ["- none"]

    def function(self, rec, heading="##", title=True):
        kind = "index" if rec.get("indexed") else "C source (not in the index: no draws, messages or prompts)"
        out = [f"{heading} {rec['file']}:{rec['name']}", ""] if title else []
        out += [f"- C location: `{self.where(rec)}`, from the {kind}", "",
               f"{heading}# Engine counterparts and their callers", ""] + self.counterparts(rec)
        out += ["", f"{heading}# C callers (C source)", ""] + self.c_callers(rec)
        out += ["", f"{heading}# C callees", ""] + self.callees(rec)
        out += ["", f"{heading}# C globals and macros (c_rust_map.toml)", ""] + self.atoms(rec)
        out += ["", f"{heading}# Texts (logic-messages.tsv, {I18N})", ""] + self.texts(rec)
        out += ["", f"{heading}# C definitions (include/*.h)", ""] + self.definitions(rec)
        return out

    def size(self, cards):
        """Markdown table: per card its resolved C functions, C lines, how many have an engine counterpart."""
        rows, tot = [], [0, 0, 0, 0]
        for card, names in cards:
            recs, seen = [], set()
            for n in names:
                for r in self.c.resolve(n):
                    if (r["file"], r["name"]) not in seen:
                        seen.add((r["file"], r["name"]))
                        recs.append(r)
            lines = sum(r["end"] - r["line"] + 1 for r in recs)
            have = sum(1 for r in recs if any(not t for _, _, t in self.engine.cites([r])))
            row = [len(recs), lines, have, len(recs) - have]
            tot = [a + b for a, b in zip(tot, row)]
            rows.append(f"| {card} | {row[0]} | {row[1]} | {row[2]} | {row[3]} | "
                        + ", ".join(f"`{r['name']}`" for r in sorted(recs, key=lambda r: (r["name"], r["file"]))) + " |")
        head = ["| Card | C functions | C lines | with engine | without | functions |", "|---|---:|---:|---:|---:|---|"]
        return head + rows + [f"| **total** | {tot[0]} | {tot[1]} | {tot[2]} | {tot[3]} | |"]

    def lines_for(self, file, name):
        """The map of one function as lines, for sheet_skeleton; one line when it is unknown."""
        recs = [r for r in self.c.resolve(f"{file}:{name}")] or self.c.resolve(name)[:1]
        if not recs:
            return [f"- C function {file}:{name} is in neither the index nor the C source"]
        return self.function(recs[0], "#", title=False)

    def report(self, specs):
        recs, seen = [], set()
        for s in specs:
            for r in self.c.resolve(s):
                if (r["file"], r["name"]) not in seen:
                    seen.add((r["file"], r["name"]))
                    recs.append(r)
            if not self.c.resolve(s):
                recs.append({"missing": s})
        recs.sort(key=lambda r: (r.get("name", r.get("missing", "")), r.get("file", "")))
        out = []
        for r in recs:
            out += ([f"## {r['missing']}", "", "- not a C function in the index or the C source"]
                    if "missing" in r else self.function(r)) + [""]
        return out


def ports_lines(section):
    """The lines of a task's text that start `**Ports**`: the list of the functions it ports."""
    return [l for l in section.split("\n") if l.startswith("**Ports**")]


def ports_names(lines, ok):
    """The backticked identifiers on `lines` for which `ok(name)` holds, sorted (card_functions and call_clusters)."""
    names = set()
    for span in re.findall(r"`([^`\n]+)`", "\n".join(lines)):
        names.update(w for w in re.findall(r"[A-Za-z_]\w*", span) if ok(w))
    return sorted(names)


def card_functions(plan, task, known, resolves=None):
    """The C functions of task `task` of `plan`.

    A line that starts `**Ports**` is the list: exactly the backticked identifiers on it that `resolves`
    (the index or the C source; default: the index only). Without one: every backticked identifier of the
    section that is a function in the index (`known`).
    """
    text = Path(plan).read_text()
    m = re.search(rf"^#{{2,4}} Task [^(:\n]*\b{re.escape(task)}\b.*$", text, re.M)
    if not m:
        raise SystemExit(f"no task {task} in {plan}")
    rest = text[m.end():]
    end = re.search(r"^#{1,3} ", rest, re.M)
    section = rest[:end.start()] if end else rest
    names = set()
    ports = ports_lines(section)
    if ports:
        return ports_names(ports, resolves or (lambda w: w in known))
    for span in re.findall(r"`([^`\n]+)`", section):
        names.update(w for w in re.findall(r"[A-Za-z_]\w*", span) if w in known)
    return sorted(names)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--functions", help="comma-separated C functions (name or file.c:name)")
    ap.add_argument("--card", help="a task id of --plan (S3): its backticked C functions")
    ap.add_argument("--cluster", help="a cluster id of docs/parity/call-clusters.md (M3-05)")
    ap.add_argument("--size", action="store_true",
                    help="with --card ID[,ID...]: a table of C functions, C lines (end - line + 1), with and without engine counterpart")
    ap.add_argument("--plan", default=DEFAULT_PLAN, help="the plan file --card reads (relative to --root)")
    ap.add_argument("--root", default=str(REPO), help="the tree to read (default: this repo)")
    ap.add_argument("--src", default=None, help="the C tree (default NETHACK_SRC, else the default of scripts/nhversion.py)")
    a = ap.parse_args(argv)
    root = Path(a.root).resolve()
    em = EngineMap(root, a.src)
    specs = [f.strip() for f in (a.functions or "").split(",") if f.strip()]
    plan = Path(a.plan) if Path(a.plan).is_absolute() else root / a.plan
    if a.size:
        if not a.card:
            ap.error("--size needs --card")
        ids = [c.strip() for c in a.card.split(",") if c.strip()]
        print("\n".join(em.size([(c, card_functions(plan, c, set(em.c.by_name), em.c.resolved)) for c in ids])))
        return 0
    if a.card:
        specs += card_functions(plan, a.card, set(em.c.by_name), em.c.resolved)
    if a.cluster:
        import sheet_skeleton
        specs += sheet_skeleton.cluster_functions(a.cluster, root / "docs" / "parity" / "call-clusters.md")
    if not specs:
        ap.error("name --functions, --card or --cluster")
    print("\n".join(em.report(specs)).rstrip("\n"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
