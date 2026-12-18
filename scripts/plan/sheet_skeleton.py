#!/usr/bin/env python3
"""Rust skeleton of one C function from its port sheet (scripts/extract/c_logic.py).

  sheet_skeleton.py F               skeleton of C function F or file.c:F (needs clang and the C tree)
  sheet_skeleton.py F --dump-sheet  the extended sheet the skeleton is built from
  sheet_skeleton.py F --sheet-file S  build from a saved sheet (`--dump-sheet` or `c_logic.py --sheet`)
  sheet_skeleton.py --functions a,b,c  many skeletons in one file (file.c:name where a name repeats)
  sheet_skeleton.py --cluster M3-05  the skeletons of a cluster of docs/parity/call-clusters.md
  sheet_skeleton.py F --no-map      without c_rust_map.toml: every C atom stays todo!
  sheet_skeleton.py F --no-engine-map  without the engine map (engine_map.py) at the head

Every skeleton starts with its function's engine map as a `//` block: the engine fns that
already cite it, their callers, the engine counterparts of its callees, the C globals the
map covers, the texts the i18n crate has. Edit at those places.

The skeleton keeps C's structure: every IF/ELSE/SWITCH/LOOP is Rust control flow
with the C text as a trailing comment; every draw is the engine's C-named call
(`self.rn2(8)`) in C order, inside the same short-circuit and `?:` as in C;
every message is `msg!(<C call>, "<exact text>")` with its logic-messages.tsv
file:line. It need not compile. A C expression whose every atom scripts/plan/c_rust_map.toml
maps (or is a local, a literal, an operator) is engine Rust (c_expr.py). Legend:

  todo!("<C>")  data mapping, the porter's job
  c!(<C>)       a C expression whose draws are already engine calls, in C order
  msg!(f, "t")  C message call f with its exact text t; ask!(f, ...) a prompt
  NAME!(...)    a C macro whose body draws (AC_VALUE); expand it from C

Standard library only.
"""
import argparse
import csv
import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "extract"))
sys.path.insert(0, str(HERE))
import c_expr  # noqa: E402
import c_logic  # noqa: E402
import engine_map  # noqa: E402
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)

RNG, MSG, PROMPTS = c_logic.RNG, c_logic.MSG, c_logic.PROMPTS
ROLL_RE = re.compile(r"(?<![\w.>])(" + "|".join(sorted(RNG, key=len, reverse=True)) + r")\s*\(")
CASTS = ("ImplicitCastExpr", "CStyleCastExpr", "ParenExpr")
ABSORB = ("ROLL", "CALL", "DO", "MSG", "ASK", "SET", "EXPR")
ANCHOR = ("IF", "SWITCH", "LOOP", "SET", "LET", "RET", "CALL", "DO", "MSG", "ASK", "EXPR", "WHILE")


# ---------------------------------------------------------------- extended sheet

class XSheet(c_logic.Sheet):
    """c_logic's sheet with full C text on SET/CALL/MSG/ASK, macro draws with their
    arguments (rn1(a, b)), locals (LET), statement-level calls of functions without
    mechanics (DO), BREAK/CONTINUE/GOTO/LABEL, and debugpline folded to DEBUG."""

    def __init__(self, data, mech):
        super().__init__(data, mech)
        self.stack = []

    def walk(self, n, d):
        if not n:
            return
        self.stack.append(n)
        try:
            mark = len(self.events)
            super().walk(n, d)
            k = n.get("kind")
            logic = k == "ConditionalOperator" or k == "BinaryOperator" and n.get("opcode") in ("&&", "||")
            if logic and len(self.events) > mark and self.at_statement():
                self.event(n, d, "EXPR " + self.text(n))
        finally:
            self.stack.pop()

    def at_statement(self):
        """Is the node on top of the stack a statement of its own (not part of an expression)?"""
        i, child = len(self.stack) - 2, self.stack[-1]
        while i >= 0 and self.stack[i].get("kind") in CASTS:
            child, i = self.stack[i], i - 1
        if i < 0:
            return True
        p = self.stack[i]
        k = p.get("kind")
        if k in ("CompoundStmt", "CaseStmt", "DefaultStmt", "LabelStmt"):
            return True
        if k == "IfStmt":
            return child is not p["inner"][p.get("hasInit", False) + p.get("hasVar", False)]
        if k in ("WhileStmt", "ForStmt"):
            return child is p["inner"][-1]
        if k == "DoStmt":
            return child is p["inner"][0]
        return False

    def text(self, n):
        """c_logic's text, but a span that ends on a function-like macro's name
        (`AEXE(i)`, `rn1(200, 800)`) runs on to the macro's closing paren."""
        b, e = self.span(n)
        while True:
            m = re.match(rb"\s*\(", self.data[e:e + 200])
            if not m or not re.search(rb"[A-Za-z_]\w*$", self.data[max(b, e - 64):e]):
                break
            args = c_logic.split_args(self.data[e:e + 4000].decode(errors="replace"), m.end())
            seg = self.data[e:e + 4000].decode(errors="replace")
            depth, j = 1, m.end()
            while j < len(seg) and depth:
                depth += {"(": 1, ")": -1}.get(seg[j], 0)
                j += 1
            if depth or args is None:
                break
            e += len(seg[:j].encode())
        return c_logic.squash(self.data[b:e].decode(errors="replace"))

    def spelled_call(self, b):
        seg = self.data[b:b + 4000].decode(errors="replace")
        m = re.match(r"(\w+)\s*\(", seg)
        if not m:
            return None
        args = c_logic.split_args(seg, m.end())
        return f"{m.group(1)}({', '.join(c_logic.squash(a) for a in args)})"

    def call_text(self, n, roll=False):
        """-> (`name(arg, ...)` as spelled where the call starts, that offset).
        A macro such as rn1 keeps its arguments. A call spelled in a macro that
        is itself a macro argument (Maybe_Half_Phys(rn1(5, 10))) points into
        the header: then the outer macro's text, or for a draw the draw in it."""
        pos = self.span(n)[0]
        text = self.spelled_call(pos)
        outer = (n.get("range") or {}).get("begin", {}).get("expansionLoc")
        if text is None and outer:
            pos = outer.get("offset", 0)
            text = self.spelled_call(pos)
            inner = text[text.index("(") + 1:] if text else ""
            m = ROLL_RE.search(inner) if roll else None
            if m:
                args = c_logic.split_args(inner, m.end())
                text = f"{m.group(1)}({', '.join(c_logic.squash(a) for a in args)})"
        return text, pos

    def do_CallExpr(self, n, d):
        for c in n.get("inner", []):
            self.walk(c, d)
        name = c_logic.callee_name(n)
        kind = ("ROLL" if name in RNG else "MSG" if name in MSG else "ASK" if name in PROMPTS
                else "CALL" if name in self.mech else "DO" if name and self.at_statement() else None)
        text, pos = self.call_text(n, roll=kind == "ROLL") if kind else (None, 0)
        if text:
            self.add(pos, d, f"{kind} {text}")

    def after(self, n, d):
        k, op = n.get("kind"), n.get("opcode")
        if (k in c_logic.ASSIGN_KINDS and op and op.endswith("=") and op not in ("==", "!=", "<=", ">=")
                or k == "UnaryOperator" and op in ("++", "--")):
            self.event(n, d, "SET " + self.text(n))

    def do_DeclStmt(self, n, d):
        for v in n.get("inner", []):
            for c in v.get("inner", []):
                self.walk(c, d)
            if v.get("kind") != "VarDecl" or not v.get("name"):
                continue
            static = "static " if v.get("storageClass") == "static" else ""
            init = f" = {self.text(v['inner'][0])}" if v.get("init") and v.get("inner") else ""
            self.event(v, d, f"LET {static}{v['type']['qualType']} {v['name']}{init}")

    def do_BreakStmt(self, n, d):
        self.event(n, d, "BREAK")

    def do_ContinueStmt(self, n, d):
        self.event(n, d, "CONTINUE")

    def do_GotoStmt(self, n, d):
        self.event(n, d, "GOTO " + self.text(n).split()[-1])

    def do_LabelStmt(self, n, d):
        self.event(n, d, "LABEL " + n.get("name", "?"))
        for c in n.get("inner", []):
            self.walk(c, d)

    def drop_sets(self, mark):
        self.events[mark:] = [e for e in self.events[mark:] if not e[2].startswith(("SET ", "LET "))]

    def do_WhileStmt(self, n, d):
        cond, body = n["inner"][-2], n["inner"][-1]
        self.walk(cond, d)
        self.event(n, d, "LOOP while " + self.text(cond))
        self.walk(body, d + 1)

    def do_ForStmt(self, n, d):
        init, _, cond, inc, body = n["inner"]
        mark = len(self.events)
        self.walk(init, d)
        self.drop_sets(mark)  # the header carries init and step
        self.walk(cond, d)
        self.event(n, d, f"LOOP for {self.text(init)}; {self.text(cond)}; {self.text(inc)}")
        self.walk(body, d + 1)
        mark = len(self.events)
        self.walk(inc, d + 1)
        self.drop_sets(mark)

    def do_DoStmt(self, n, d):
        body, cond = n["inner"]
        b = self.span(n)[0]
        m = re.match(rb"(debugpline\d?)\s*\(", self.data[b:b + 40])
        if m:  # do { if (showdebug(...)) pline(...); } while (0): wizard debug output only
            self.event(n, d, "DEBUG " + (self.call_text(n)[0] or m.group(1).decode()))
            return
        self.event(n, d, "LOOP do")
        self.walk(body, d + 1)
        self.walk(cond, d + 1)
        self.event(cond, d + 1, "WHILE " + self.text(cond))


def params_of(node):
    ps = [(c.get("name") or "_", c["type"]["qualType"]) for c in node.get("inner", [])
          if c.get("kind") == "ParmVarDecl"]
    ret = node.get("type", {}).get("qualType", "void ()").split("(")[0].strip()
    return ps, ret


def extended_sheet(function, src=None, index=None):
    """-> (meta, [(line, depth, text)]) for one C function, by clang."""
    src = src or str(nhv.tree(ROOT))
    path, name = c_logic.locate(function, index, src)
    nodes = c_logic.function_nodes(path, src, name)
    if name not in nodes:
        raise SystemExit(f"{name} has no body in {path.name}")
    node, data = nodes[name], path.read_bytes()
    s = XSheet(data, c_logic.mech_names(index) - RNG - MSG - set(PROMPTS))
    for c in node["inner"]:
        if c.get("kind") == "CompoundStmt":
            s.walk(c, 0)
    params, ret = params_of(node)
    line = data.count(b"\n", 0, c_logic.offset(node["loc"]) or 0) + 1
    lo, hi = (data.count(b"\n", 0, o) + 1 for o in s.span(node))
    meta = {"file": path.name, "line": line, "name": name, "ret": ret, "params": params}
    # a draw spelled in a macro argument inside another macro is located in the
    # header; the statement that spells it (e.g. Maybe_Half_Phys(rn1(5, 10))) carries it
    return meta, [e for e in s.events if lo <= e[0] <= hi]


HEAD_RE = re.compile(r"#\s*C\s+(\S+?):(\d+)\s+(.*?)\s*\b(\w+)\s*\((.*)\)\s*$")


def dump_sheet(meta, events):
    ps = ", ".join(f"{t} {n}" for n, t in meta["params"]) or "void"
    out = [f"# C {meta['file']}:{meta['line']} {meta['ret']} {meta['name']}({ps})"]
    return out + [f"{ln:5d} {'  ' * d}{t}" for ln, d, t in events]


def read_sheet(text, function=None):
    """Parse `--dump-sheet` (or `c_logic.py --sheet`) text -> (meta, events)."""
    meta = {"file": "?.c", "line": 0, "name": function or "f", "ret": "void", "params": []}
    events = []
    for raw in text.splitlines():
        if not raw.strip():
            continue
        m = HEAD_RE.match(raw.strip())
        if m:
            ps = [p.strip() for p in m.group(5).split(",") if p.strip() and p.strip() != "void"]
            meta = {"file": m.group(1), "line": int(m.group(2)), "ret": m.group(3) or "void",
                    "name": m.group(4), "params": [(p.split()[-1].lstrip("*"), p.rsplit(None, 1)[0])
                                                   for p in ps]}
            continue
        if raw.lstrip().startswith("#"):
            continue
        num, _, rest = raw.strip(" ").partition(" ")
        body = rest.lstrip(" ")
        events.append((int(num), (len(rest) - len(body)) // 2, body))
    return meta, events


# ---------------------------------------------------------------- C expressions

TOKEN_RE = re.compile(r"""\s*("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\d[\w.]*|[A-Za-z_]\w*|->|\+\+|--|<<=|>>=
                      |<=|>=|==|!=|&&|\|\||[-+*/%&|^]=|<<|>>|\.\.\.|\S)""", re.X)
CONTROL = ("?", ":", "||", "&&", ",")
ARITH = set("+ - * / % < > <= >= == != ( ) ! ~ & | ^ << >>".split())


def tokens(text):
    out, pos = [], 0
    while True:
        m = TOKEN_RE.match(text, pos)
        if not m or m.end() == pos:
            return out
        out.append((m.group(1), m.start(1), m.end(1)))
        pos = m.end()


class Expr:
    """`?:`, `||`, `&&` and `!(...)` of a C expression; everything else is an atom."""

    def __init__(self, text):
        self.text, self.toks, self.i = text, tokens(text), 0

    def peek(self):
        return self.toks[self.i][0] if self.i < len(self.toks) else None

    def parse(self):
        node = self.cond()
        return node if self.i >= len(self.toks) else ("atom", self.text.strip())

    def cond(self):
        c = self.lor()
        if self.peek() == "?":
            self.i += 1
            a = self.cond()
            if self.peek() != ":":
                return ("atom", self.text.strip())
            self.i += 1
            return ("tern", c, a, self.cond())
        return c

    def lor(self):
        parts = [self.land()]
        while self.peek() == "||":
            self.i += 1
            parts.append(self.land())
        return parts[0] if len(parts) == 1 else ("or", parts)

    def land(self):
        parts = [self.unit()]
        while self.peek() == "&&":
            self.i += 1
            parts.append(self.unit())
        return parts[0] if len(parts) == 1 else ("and", parts)

    def unit(self):
        start, depth = self.i, 0
        while self.i < len(self.toks):
            t = self.toks[self.i][0]
            if t in "([":
                depth += 1
            elif t in ")]":
                if depth == 0:
                    break
                depth -= 1
            elif depth == 0 and t in CONTROL:
                break
            self.i += 1
        run = self.toks[start:self.i]
        if not run:
            return ("atom", "")
        text = self.text[run[0][1]:run[-1][2]]
        cast = cast_len(run)
        if cast:  # a C cast such as (boolean) changes no draw: parse what it casts
            sub = Expr(self.text[run[cast][1]:run[-1][2]])
            return sub.parse()
        neg = run[0][0] == "!" and len(run) > 1 and run[1][0] == "("
        group = run[1:] if neg else run
        if group[0][0] == "(" and group[-1][0] == ")" and closes_at_end(group):
            inner = self.text[group[0][2]:group[-1][1]]
            if any(t in ("?", "||", "&&") for t in top_level(tokens(inner))):
                node = ("paren", Expr(inner).parse())
                return ("not", node) if neg else node
        return ("atom", text)


TYPES = set("boolean int long char short unsigned signed schar uchar xchar coordxy aligntyp void "
            "struct const size_t".split())


def cast_len(run):
    """Tokens in a leading C cast `(type)` that more tokens follow, else 0."""
    if len(run) < 4 or run[0][0] != "(" or run[1][0] not in TYPES:
        return 0
    for k in range(2, len(run) - 1):
        if run[k][0] == ")":
            return k + 1
        if not re.fullmatch(r"\w+|\*", run[k][0]):
            return 0
    return 0


def closes_at_end(run):
    """Does the bracket opened by the first token close only at the last one?"""
    depth = 0
    for k, (t, _, _) in enumerate(run):
        if t in ("(", "["):
            depth += 1
        elif t in (")", "]"):
            depth -= 1
        if depth == 0 and k < len(run) - 1:
            return False
    return True


def top_level(toks):
    depth = 0
    for t, _, _ in toks:
        if t in ("(", "["):
            depth += 1
        elif t in (")", "]"):
            depth -= 1
        elif depth == 0:
            yield t


def rust_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("{", "{{").replace("}", "}}") + '"'


class Ctx:
    """Names an expression is rendered against: locals and parameters with their
    C types, mechanics functions (calls kept), draw heads (made engine calls),
    and the C-to-Rust map (None: no translation)."""

    def __init__(self, locals_, mech, heads, ltypes=None, cmap=None):
        self.locals, self.mech, self.heads = set(locals_), set(mech), set(heads) | RNG
        self.ltypes = dict(ltypes or {})
        self.cmap = cmap

    def scope(self):
        return c_expr.Scope(self.ltypes, self.mech, self.cmap)

    def translate(self, text, boolean=False):
        """-> (rust, type) when the map covers every atom, else None."""
        return c_expr.translate(text, self.scope(), boolean) if self.cmap else None


def calls_in(text, names):
    return [m.group(1) for m in re.finditer(r"(?<![\w.>])([A-Za-z_]\w*)\s*\(", text) if m.group(1) in names]


def roll_rust(text, ctx):
    """Every draw in `text` as the engine's call; arguments rendered as values."""
    out, pos = [], 0
    pat = re.compile(r"(?<![\w.>])(" + "|".join(sorted(ctx.heads, key=len, reverse=True)) + r")\s*\(")
    while True:
        m = pat.search(text, pos)
        if not m:
            return "".join(out) + text[pos:]
        args = c_logic.split_args(text, m.end())
        depth, end = 1, m.end()
        while end < len(text) and depth:
            depth += {"(": 1, ")": -1}.get(text[end], 0)
            end += 1
        out.append(text[pos:m.start()] + roll_call(m.group(1), args, ctx))
        pos = end


def roll_call(name, args, ctx):
    a = [expr(x, ctx) for x in args]
    if name == "ROLL_FROM":
        arr = args[0] if args else "?"
        return f"{expr(arr, ctx)}[self.rn2(todo!({rust_str('SIZE(' + arr + ')')})) as usize]"
    if name in RNG:
        return f"self.{name}({', '.join(a)})"
    return f"{name}!({', '.join(a)})"  # a macro whose body draws


def plain(text, ctx):
    """Locals, literals and arithmetic on them need no mapping."""
    toks = tokens(text)
    return bool(toks) and all(t in ctx.locals or t in ARITH or re.fullmatch(r"\d[\w.]*|'.*'", t)
                              for t, _, _ in toks)


def atom(text, ctx, boolean):
    t = text.strip()
    if not t:
        return "todo!()"
    if re.fullmatch(r'("(?:\\.|[^"\\])*"\s*)+', t):
        return t
    if t in ("TRUE", "FALSE"):
        return t.lower()
    done = ctx.translate(t, boolean)
    if done:
        return done[0]
    m = re.fullmatch(r"((?:!\s*)*)([A-Za-z_]\w*)\s*\((.*)\)", t, re.S)
    if m and m.group(2) in ctx.heads and closes_at_end(tokens(t[t.index("("):])):
        call = roll_rust(t[m.start(2):], ctx)
        odd = m.group(1).count("!") % 2
        if boolean:
            return f"{call} {'==' if odd else '!='} 0"
        return f"c!({m.group(1)}{call})" if m.group(1) else call
    if calls_in(t, ctx.heads):
        return f"c!({roll_rust(t, ctx)})"
    m = re.fullmatch(r"([A-Za-z_]\w*)\s*\((.*)\)", t, re.S)
    if m and m.group(1) in ctx.mech and closes_at_end(tokens(t[t.index("("):])):
        args = c_logic.split_args(t, m.end(1) + t[m.end(1):].index("(") + 1)
        return f"{m.group(1)}({', '.join(expr(a, ctx) for a in args if a)})"
    if calls_in(t, ctx.mech | MSG | set(PROMPTS)):
        return f"c!({t})"
    if plain(t, ctx):
        return t
    return f"todo!({rust_str(t)})"


def render(node, ctx, boolean=False):
    kind = node[0]
    if kind == "atom":
        return atom(node[1], ctx, boolean)
    if kind == "paren":
        return "(" + render(node[1], ctx, boolean) + ")"
    if kind == "not":
        return "!" + render(node[1], ctx, True)
    if kind in ("and", "or"):
        return f" {'&&' if kind == 'and' else '||'} ".join(render(p, ctx, True) for p in node[1])
    _, c, a, b = node
    return f"if {render(c, ctx, True)} {{ {render(a, ctx, boolean)} }} else {{ {render(b, ctx, boolean)} }}"


def expr(text, ctx, boolean=False):
    return render(Expr(text).parse(), ctx, boolean)


# ---------------------------------------------------------------- tree

def split_event(text):
    kind, _, rest = text.partition(" ")
    return kind, rest


def core(kind, rest):
    """The text an enclosing statement spells for this event."""
    if kind == "MSG" and "(" not in rest.split(" ")[0]:
        return rest.split(" ")[0] + "("  # c_logic's short form: `MSG You "text"`
    if kind == "SET" and "=" not in rest and "++" not in rest and "--" not in rest:
        return rest
    if kind in ("CALL", "DO") and "(" not in rest:
        return rest + "("
    return rest


def squeeze(s):
    return re.sub(r"\s+", "", s)


def build(events):
    """Flat sheet events -> nested nodes; draws and calls that a statement or
    condition spells are folded into it (`pre`)."""
    pos = 0

    def block(depth):
        nonlocal pos
        out = []
        while pos < len(events):
            line, d, text = events[pos]
            if d < depth:
                break
            if d > depth:  # deeper events without a head: keep them in order
                out.append({"kind": "BLOCK", "line": line, "body": block(d)})
                continue
            kind, rest = split_event(text)
            pos += 1
            node = {"kind": kind, "line": line, "text": rest, "pre": []}
            if kind == "IF":
                node["then"] = block(depth + 1)
                if pos < len(events) and events[pos][1] == depth and events[pos][2] == "ELSE":
                    node["else_line"] = events[pos][0]
                    pos += 1
                    node["else"] = block(depth + 1)
            elif kind == "LOOP":
                node["body"] = block(depth + 1)
            elif kind == "SWITCH":
                node["cases"] = []
                while pos < len(events) and events[pos][1] > depth:
                    cl, cd, ct = events[pos]
                    if cd == depth + 1 and ct.startswith("CASE "):
                        pos += 1
                        node["cases"].append({"line": cl, "labels": [ct[5:]], "body": block(depth + 2)})
                    else:
                        node["cases"].append({"line": cl, "labels": [], "body": block(cd)})
            if kind in ANCHOR:
                absorb(out, node)
            out.append(node)
        return out

    return block(0)


def absorb(out, node):
    whole = squeeze(node["text"])
    while out and out[-1].get("kind") in ABSORB and out[-1]["line"] >= node["line"]:
        prev = out[-1]
        c = squeeze(core(prev["kind"], prev["text"]))
        if not c or c not in whole:
            break
        node["pre"].insert(0, out.pop())


# ---------------------------------------------------------------- render

def load_messages(path):
    rows = {}
    try:
        with open(path, newline="") as fh:
            for r in csv.DictReader(fh, delimiter="\t", quoting=csv.QUOTE_NONE):
                rows.setdefault((r["file"], int(r["line"])), []).append(r)
    except OSError:
        pass
    return rows


class Render:
    def __init__(self, meta, messages=None, mech=(), cmap=None):
        self.meta, self.msgs = meta, messages or {}
        self.out, self.mech, self.cmap = [], set(mech), cmap
        self.locals = {n for n, _ in meta["params"]}
        self.ltypes = {n: t for n, t in meta["params"]}
        self.loops = []  # ("loop", for-step or None) / ("switch", label or None), innermost last

    def ctx(self, pre=()):
        heads = {split_event("ROLL " + p["text"])[1].split("(")[0] for p in pre if p["kind"] == "ROLL"}
        return Ctx(self.locals, self.mech | {p["text"].split("(")[0] for p in pre if p["kind"] == "CALL"},
                   heads, self.ltypes, self.cmap)

    def name(self, c_name):
        return c_expr.rust_name(c_name) if self.cmap else c_name

    def at(self, line):
        return f"{self.meta['file']}:{line}"

    def emit(self, ind, code, line=None, note=""):
        tail = f" // C {self.at(line)}{' ' + note if note else ''}" if line is not None else (
            f" // {note}" if note else "")
        self.out.append("    " * ind + code + tail)

    def run(self, tree):
        m = self.meta
        params = "".join(f", {self.name(n)}: _ /* {t} */" for n, t in m["params"])
        ret = "" if m["ret"] == "void" else f" -> _ /* {m['ret']} */"
        self.out += [
            f"// Skeleton of C {m['file']} {m['name']} ({self.at(m['line'])}), from its port sheet;",
            "// scripts/plan/sheet_skeleton.py. todo!(\"C\") = data mapping; c!(C) = C expression whose",
            "// draws are already engine calls in C order; msg!(f, \"text\") = exact C message;",
            "// NAME!(..) = a C macro whose body draws (expand it from C). Other Rust is mapped",
            "// from C by scripts/plan/c_rust_map.toml (C struct monst */obj * are ActorId/ItemId).",
            f"pub(crate) fn {m['name']}(&mut self{params}){ret} {{",
        ]
        self.block(tree, 1)
        self.out.append("}")
        return self.out

    # -- blocks

    def block(self, nodes, ind, switch_case=False):
        nodes = self.wrap_gotos(nodes)
        for k, n in enumerate(nodes):
            last = k == len(nodes) - 1
            if switch_case and last and n["kind"] == "BREAK":
                continue  # a match arm ends by itself
            getattr(self, "n_" + n["kind"], self.n_other)(n, ind)

    def wrap_gotos(self, nodes):
        """A forward `goto L` to a label later in the same block becomes `break 'L`
        out of a labeled block that ends just before the label."""
        for k, n in enumerate(nodes):
            if n.get("kind") != "LABEL":
                continue
            label = n["text"]
            first = next((j for j in range(k) if has_goto(nodes[j], label)), None)
            if first is None:
                continue
            inner = nodes[first:k]
            for x in walk_nodes(inner):
                if x.get("kind") == "GOTO" and x.get("text") == label:
                    x["forward"] = True
            return nodes[:first] + [{"kind": "LABELED", "line": n["line"], "text": label,
                                     "body": inner}] + self.wrap_gotos(nodes[k:])
        return nodes

    def n_LABELED(self, n, ind):
        self.emit(ind, f"'{n['text']}: {{", n["line"], f"C label {n['text']}: below; a goto breaks here")
        self.block(n["body"], ind + 1)
        self.emit(ind, "}")

    def n_LABEL(self, n, ind):
        self.emit(ind, f"// {n['text']}:", n["line"], "C label")

    def n_GOTO(self, n, ind):
        label = n["text"]
        if n.get("forward"):
            self.emit(ind, f"break '{label};", n["line"], f"goto {label}")
        else:
            self.emit(ind, f"todo!({rust_str('goto ' + label)});", n["line"], "backward or outer goto: restructure")

    def n_BLOCK(self, n, ind):
        self.block(n["body"], ind)

    def cond(self, n):
        return expr(n["text"], self.ctx(n["pre"]), True)

    def n_IF(self, n, ind):
        self.emit(ind, f"if {self.cond(n)} {{", n["line"], f"if ({n['text']})")
        self.block(n["then"], ind + 1)
        els = n.get("else")
        while els is not None:
            only = els[0] if len(els) == 1 and els[0]["kind"] == "IF" else None
            if only is not None and only["line"] == n.get("else_line"):
                self.emit(ind, f"}} else if {self.cond(only)} {{", only["line"], f"else if ({only['text']})")
                self.block(only["then"], ind + 1)
                n, els = only, only.get("else")
                continue
            self.emit(ind, "} else {", n.get("else_line"), "else")
            self.block(els, ind + 1)
            break
        self.emit(ind, "}")

    def n_LOOP(self, n, ind):
        text = n["text"]
        body = n["body"]
        if text.startswith("for "):
            init, cond, step = (text[4:].split(";") + ["", ""])[:3]
            init, cond, step = init.strip(), cond.strip(), step.strip()
            if init:
                self.stmt_set(init, n["line"], ind, n["pre"], "for-init")
            c = expr(cond, self.ctx(n["pre"]), True) if cond else "true"
            self.emit(ind, f"while {c} {{", n["line"], f"for ({init}; {cond}; {step})")
            self.loops.append(("loop", step))
            self.block(body, ind + 1)
            if step:
                self.stmt_set(step, n["line"], ind + 1, [], "for-step")
        elif text == "do":
            self.emit(ind, "loop {", n["line"], "do { ... } while")
            self.loops.append(("loop", None))
            self.block(body, ind + 1)
        else:
            c = text[6:] if text.startswith("while ") else text
            self.emit(ind, f"while {expr(c, self.ctx(n['pre']), True)} {{", n["line"], f"while ({c})")
            self.loops.append(("loop", None))
            self.block(body, ind + 1)
        self.loops.pop()
        self.emit(ind, "}")

    def n_WHILE(self, n, ind):
        self.emit(ind, f"if !({expr(n['text'], self.ctx(n['pre']), True)}) {{ break; }}", n["line"],
                  f"while ({n['text']})")

    def n_SWITCH(self, n, ind):
        cases = merge_labels(n["cases"])
        label = f"switch_{n['line']}"
        nested = any(has_break(c["body"], top=True) for c in cases)
        ctx = self.ctx(n["pre"])
        typed = ctx.translate(n["text"])
        head = f"match {typed[0] if typed else expr(n['text'], ctx)} {{"
        if nested:
            self.emit(ind, f"'{label}: {{", n["line"], "a break inside a case leaves the switch")
            ind += 1
        self.emit(ind, head, n["line"], f"switch ({n['text']})")
        self.loops.append(("switch", label if nested else None))
        default = False
        for k, c in enumerate(cases):
            pats = []
            for lab in c["labels"]:
                if lab == "default":
                    default = True
                    pats.append("_")
                else:
                    mapped = typed and c_expr.case_label(lab, typed[1], self.cmap)
                    pats.append(mapped or lab.replace(" ... ", "..="))
            pat = " | ".join(pats) or "_ /* statements before any case */"
            self.emit(ind + 1, f"{pat} => {{", c["line"], "case " + ", ".join(c["labels"]))
            self.block(c["body"], ind + 2, switch_case=True)
            if c["body"] and k < len(cases) - 1 and not ends(c["body"]):
                self.emit(ind + 2, "// C has no break here: falls through into the next case")
            self.emit(ind + 1, "}")
        if not default:
            self.emit(ind + 1, "_ => {}", note="C has no default")
        self.loops.pop()
        self.emit(ind, "}")
        if nested:
            self.emit(ind - 1, "}")

    def n_BREAK(self, n, ind):
        kind, extra = self.loops[-1] if self.loops else ("loop", None)
        if kind == "switch":
            self.emit(ind, f"break '{extra};" if extra else "break;", n["line"], "break out of the switch")
        else:
            self.emit(ind, "break;", n["line"], "break")

    def n_CONTINUE(self, n, ind):
        step = next((s for k, s in reversed(self.loops) if k == "loop"), None)
        if step:
            self.stmt_set(step, n["line"], ind, [], "for-step runs before continue")
        self.emit(ind, "continue;", n["line"], "continue")

    # -- statements

    def n_ROLL(self, n, ind):
        text = n["text"] if "(" in n["text"] else n["text"] + "()"  # c_logic's short form
        self.emit(ind, roll_rust(text, self.ctx([n])) + ";", n["line"], "draw: " + n["text"])

    def n_RET(self, n, ind):
        v = f" {expr(n['text'], self.ctx(n['pre']))}" if n["text"] else ""
        self.emit(ind, f"return{v};", n["line"], "return " + n["text"] if n["text"] else "return")

    def n_SET(self, n, ind):
        self.stmt_set(n["text"], n["line"], ind, n["pre"])

    def stmt_set(self, text, line, ind, pre, note=""):
        m = re.match(r"(.*?[^=!<>+\-*/%&|^])\s*([-+*/%&|^]?=|<<=|>>=)(?!=)\s*(.*)$", text)
        ctx = self.ctx(pre)
        if m and m.group(3):
            lhs, op, rhs = m.group(1).strip(), m.group(2), m.group(3)
            lhs_r, kind = self.place(lhs, ctx)
            if kind == "bool" and op == "=":
                rhs_r = {"0": "false", "1": "true"}.get(rhs.strip()) or expr(rhs, ctx, True)
            else:
                rhs_r = expr(rhs, ctx)
            code = f"{lhs_r} {op} {rhs_r};"
        elif re.fullmatch(r"(\+\+|--)\s*(.+)|(.+?)\s*(\+\+|--)", text):
            mm = re.fullmatch(r"(\+\+|--)\s*(.+)|(.+?)\s*(\+\+|--)", text)
            v, op = (mm.group(2), mm.group(1)) if mm.group(1) else (mm.group(3), mm.group(4))
            code = f"{self.place(v.strip(), ctx)[0]} {op[0]}= 1;"
        else:  # c_logic's short form: only the assigned name
            code = f"todo!({rust_str('set ' + text)});"
        self.emit(ind, code, line, f"{note + ': ' if note else ''}{text}")

    def place(self, lhs, ctx):
        """-> (Rust place, its type) of an assigned C lvalue; todo! when unmapped."""
        if lhs in self.locals and not self.cmap:
            return lhs, None
        done = self.cmap and c_expr.place(lhs, ctx.scope())
        return done or (f"todo!({rust_str(lhs)})", None)

    def n_LET(self, n, ind):
        m = re.match(r"(static\s+)?(.*?)\s*\b(\w+)\s*(?:=\s*(.*))?$", n["text"], re.S)
        static, ctype, name, init = m.groups() if m else (None, "", n["text"], None)
        self.locals.add(name)
        self.ltypes[name] = ctype
        if static:
            self.emit(ind, f"let mut {self.name(name)} = todo!({rust_str('static ' + (init or '0'))});",
                      n["line"], f"static {ctype} {name}: state that outlives the call")
            return
        flag = bool(self.cmap) and ctype.strip() == "boolean"
        v = (({"0": "false", "1": "true"}.get(init.strip()) if flag else None) or expr(init, self.ctx(n["pre"]), flag)
             if init else "todo!()")
        typed = init and not flag and self.ctx(n["pre"]).translate(init)
        if typed and self.cmap and typed[1] in self.cmap.enums:
            self.ltypes[name] = "=" + typed[1]  # an int local holding an enum: Rust infers the enum
        self.emit(ind, f"let mut {self.name(name)} = {v};", n["line"], f"{ctype} {name}")

    def call(self, n):
        name, args = parse_call(n["text"])
        ctx = self.ctx(n["pre"])
        rendered = ", ".join(expr(a, ctx) for a in args) if args is not None else "todo!()"
        return f"{name}({rendered});"

    def n_CALL(self, n, ind):
        self.emit(ind, self.call(n), n["line"], "mechanics call")

    def n_DO(self, n, ind):
        self.emit(ind, self.call(n), n["line"])

    def n_EXPR(self, n, ind):
        self.emit(ind, expr(n["text"], self.ctx(n["pre"])) + ";", n["line"], n["text"])

    def n_ASK(self, n, ind):
        name, args = parse_call(n["text"])
        ctx = self.ctx(n["pre"])
        a = ", ".join(expr(x, ctx) for x in args) if args else ""
        self.emit(ind, f"ask!({name}{', ' + a if a else ''});", n["line"], "prompt")

    def n_DEBUG(self, n, ind):
        self.emit(ind, f"// {n['text']}", n["line"], "wizard debug output only; not ported")

    def n_MSG(self, n, ind):
        self.emit(ind, self.message(n) + ";", n["line"], self.msg_note(n))

    def message(self, n):
        name, args = parse_call(n["text"])
        ctx = self.ctx(n["pre"])
        rows = self.msgs.get((self.meta["file"], n["line"]), [])
        row = next((r for r in rows if r["call"] == name), rows[0] if rows else None)
        if args is None:  # c_logic short form: `You "fmt"`
            name, _, fmt = n["text"].partition(" ")
            text = row["text"] if row else fmt.strip('"')
            return f"msg!({name}, {quote(text)})"
        parts, used = [], False
        for a in args:
            if not used and a.startswith('"'):
                used = True
                parts.append(quote(row["text"]) if row and not row["text"].startswith("<")
                             else a)
            else:
                parts.append(expr(a, ctx))
        return f"msg!({name}, {', '.join(parts)})"

    def msg_note(self, n):
        rows = self.msgs.get((self.meta["file"], n["line"]), [])
        return "logic-messages.tsv" if rows else "not in logic-messages.tsv"

    def n_other(self, n, ind):
        self.emit(ind, f"todo!({rust_str(n['kind'] + ' ' + n.get('text', ''))});", n.get("line"))


def quote(text):
    return '"' + text.replace('"', '\\"') + '"' if not text.startswith('"') else text


def parse_call(text):
    m = re.match(r"(\w+)\s*\(", text)
    if not m:
        return text.split(" ")[0], None
    return m.group(1), [a for a in c_logic.split_args(text, m.end()) if a != ""]


def merge_labels(cases):
    """`case A: case B:` with nothing between -> one arm."""
    out = []
    for c in cases:
        if out and not out[-1]["body"]:
            out[-1] = {"line": out[-1]["line"], "labels": out[-1]["labels"] + c["labels"], "body": c["body"]}
        else:
            out.append(dict(c))
    return out


def ends(body):
    return bool(body) and body[-1]["kind"] in ("BREAK", "RET", "CONTINUE", "GOTO")


def walk_nodes(nodes):
    for n in nodes:
        yield n
        for key in ("then", "else", "body"):
            yield from walk_nodes(n.get(key) or [])
        for c in n.get("cases", []):
            yield from walk_nodes(c["body"])


def has_goto(node, label):
    return any(x.get("kind") == "GOTO" and x.get("text") == label for x in walk_nodes([node]))


def has_break(nodes, top):
    """A BREAK that leaves the switch from inside an if (not the arm's last statement)."""
    for k, n in enumerate(nodes):
        if n["kind"] == "BREAK" and not (top and k == len(nodes) - 1):
            return True
        if n["kind"] in ("LOOP", "SWITCH"):
            continue
        for key in ("then", "else", "body"):
            if has_break(n.get(key) or [], False):
                return True
    return False


def skeleton(meta, events, messages=None, mech=(), cmap="default"):
    """Rust skeleton lines for one function's (extended or plain) sheet.
    `cmap`: the C-to-Rust map (default c_rust_map.toml; None: no translation)."""
    cmap = c_expr.default_map() if cmap == "default" else cmap
    return Render(meta, messages, mech, cmap).run(build(events))


def decision_points(events):
    """What the skeleton fixes, from the sheet: branch heads, case arms, loops, draws, messages."""
    kinds = [split_event(t)[0] for _, _, t in events]
    return {"if": kinds.count("IF"), "else": kinds.count("ELSE"), "case": kinds.count("CASE"),
            "loop": kinds.count("LOOP"), "draw": kinds.count("ROLL"), "msg": kinds.count("MSG")}


CLUSTERS = ROOT / "docs" / "parity" / "call-clusters.md"


def cluster_functions(cid, path=CLUSTERS):
    """The functions of cluster `cid` (M3-05, U-12) as file.c:name, from the clusters page
    (a cluster's row is `| id | file.c: a, b; file2.c: c | ...`, call_clusters.fn_cell's format)."""
    import call_clusters  # scripts/plan; its cell splitter reads the page it writes
    for line in Path(path).read_text().splitlines():
        cells = call_clusters.split_cells(line) if line.startswith("|") else []
        if len(cells) > 1 and cells[0] == cid:
            out = []
            for part in cells[1].split(";"):
                f, _, names = part.strip().partition(":")
                out += [f"{f.strip()}:{n.strip()}" for n in names.split(",") if n.strip()]
            return out
    raise SystemExit(f"no cluster {cid} in {path}")


def one(function, a, index, mech, msgs, cmap, emap=None):
    if a.sheet_file:
        meta, events = read_sheet(Path(a.sheet_file).read_text(), function.rpartition(":")[2])
    else:
        meta, events = extended_sheet(function, a.src, index)
    if a.count:
        return [" ".join(f"{k}={v}" for k, v in decision_points(events).items())]
    if a.dump_sheet:
        return dump_sheet(meta, events)
    head = []
    if emap:
        head = [f"// Engine map of C {meta['file']} {meta['name']} (scripts/plan/engine_map.py; --no-engine-map hides it)",
                ] + [("// " + ln).rstrip() for ln in emap.lines_for(meta["file"], meta["name"])] + [""]
    return head + skeleton(meta, events, msgs, mech, cmap)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("function", nargs="?", help="C function name or file.c:name")
    ap.add_argument("--functions", help="comma-separated C functions: their skeletons in one file")
    ap.add_argument("--cluster", help="a cluster id of docs/parity/call-clusters.md (M3-05, U-12)")
    ap.add_argument("--sheet-file", help="build from this saved sheet instead of clang")
    ap.add_argument("--dump-sheet", action="store_true", help="print the extended sheet only")
    ap.add_argument("--count", action="store_true", help="print what the skeleton fixes, as counts")
    ap.add_argument("--no-map", action="store_true", help="no C-to-Rust map: every C atom stays todo!")
    ap.add_argument("--no-engine-map", action="store_true", help="no engine map at the head of each skeleton")
    ap.add_argument("--map", default=str(c_expr.MAP), help="the C-to-Rust map")
    ap.add_argument("--src", default=str(nhv.tree(ROOT)))
    ap.add_argument("--index", default=str(c_logic.INDEX))
    ap.add_argument("--messages", default=str(c_logic.MESSAGES))
    a = ap.parse_args(argv)
    names = ([a.function] if a.function else []) + [f.strip() for f in (a.functions or "").split(",") if f.strip()]
    names += cluster_functions(a.cluster) if a.cluster else []
    if not names:
        ap.error("name a function, --functions or --cluster")
    index = c_logic.json.loads(Path(a.index).read_text()) if Path(a.index).exists() else None
    mech = c_logic.mech_names(index)
    msgs = load_messages(a.messages)
    cmap = None if a.no_map else c_expr.CMap(a.map)
    emap = None if a.no_engine_map or a.count or a.dump_sheet else engine_map.EngineMap(ROOT, a.src, a.index, a.messages)
    out = []
    for k, f in enumerate(names):
        if len(names) > 1:
            out += ([""] if k else []) + [f"// ---- {f}"]
        out += one(f, a, index, mech, msgs, cmap, emap)
    print("\n".join(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
