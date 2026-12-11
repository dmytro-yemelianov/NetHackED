#!/usr/bin/env python3
"""C expressions of a port sheet as engine Rust, through scripts/plan/c_rust_map.toml.

`translate(text, scope)` returns `(rust, type)` when every atom of the C
expression has a certain Rust form, else None (the skeleton keeps `todo!("C")`):

- a local or parameter of the function: its name in snake_case; a field of a
  local of a mapped C type (`mtmp->mhp`) through the map's `[field."<C type>"]`;
- a literal; `TRUE`/`FALSE`;
- a C global, macro or constant with a `[global]`, `[call]` or `[enum.*]` entry,
  or a name a `[[rule]]` takes from the engine's generated tables;
- a draw (`rn2(x)`, `self.rn2(x)`) or a call of a mechanics function (kept by
  its C name, as the skeleton's calls are);
- a C operator with a Rust equivalent. Types decide the spelling: `!n` of an
  int is `n == 0`, a nullable engine handle in a condition is `.is_some()`, an
  enum the engine orders the other way allows only `==` and `!=`.

Standard library only.
"""
import re
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MAP = HERE / "c_rust_map.toml"

TOKEN_RE = re.compile(r"""\s*("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\d[\w.]*|[A-Za-z_]\w*|->|\+\+|--|<<=|>>=
                      |<=|>=|==|!=|&&|\|\||[-+*/%&|^]=|<<|>>|\.\.\.|\S)""", re.X)
# C binary operators by precedence (higher binds tighter)
BINARY = {"*": 13, "/": 13, "%": 13, "+": 12, "-": 12, "<<": 11, ">>": 11, "<": 10, "<=": 10,
          ">": 10, ">=": 10, "==": 9, "!=": 9, "&": 8, "^": 7, "|": 6, "&&": 5, "||": 4}
# Rust precedence of what a template or an operator produces (higher binds tighter)
RUST_PREC = {"*": 80, "/": 80, "%": 80, "+": 70, "-": 70, "<<": 60, ">>": 60, "&": 50, "^": 45,
             "|": 40, "<": 30, "<=": 30, ">": 30, ">=": 30, "==": 30, "!=": 30, "&&": 20, "||": 10}
ATOM, UNARY, LOWEST = 100, 90, 0
TYPE_WORDS = set("boolean int long char short unsigned signed schar uchar xchar coordxy aligntyp void "
                 "struct const size_t genericptr_t".split())
INT_TYPES = set("int long short char unsigned signed schar uchar xchar coordxy size_t int8 int16 int32 "
                "uint8 uint16 uint32 int64 uint64 aligntyp".split())
RUST_KEYWORDS = set("as async await box break const continue crate dyn else enum extern false fn for if "
                    "impl in let loop match mod move mut pub ref return self static struct super trait "
                    "true type unsafe use where while yield".split())
DRAWS = set("rn2 rnd rn1 rnl rne rnz d".split())


class Untranslatable(Exception):
    pass


def tokens(text):
    out, pos = [], 0
    while True:
        m = TOKEN_RE.match(text, pos)
        if not m or m.end() == pos:
            if text[pos:].strip():
                raise Untranslatable(text[pos:])
            return out
        out.append(m.group(1))
        pos = m.end()


def rust_name(c_name):
    """A C local's name as a Rust local: snake_case, keywords raw (`r#type`)."""
    s = re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", c_name).lower()
    return "r#" + s if s in RUST_KEYWORDS else s


# ---------------------------------------------------------------- the map

class CMap:
    """c_rust_map.toml, with its `[[rule]]` names read from the engine's generated tables."""

    def __init__(self, path=MAP, root=ROOT):
        data = tomllib.loads(Path(path).read_text())
        self.globals = data.get("global", {})
        self.calls = data.get("call", {})
        self.fields = data.get("field", {})
        self.enums = {}
        self.consts = {}  # C name -> (rust, enum type)
        for name, e in data.get("enum", {}).items():
            self.enums[name] = e
            for c, r in e.get("values", {}).items():
                self.consts[c] = (r, name)
        for rule in data.get("rule", []):
            for name in rule_names(rule, root):
                c = rule["c"].format(name=name)
                self.consts.setdefault(c, (rule["rust"].format(name=name), rule["type"]))
            self.enums.setdefault(rule["type"], {"ordered": False})

    def entries(self):
        """Every (section, C atom, entry) of the map, rules expanded."""
        for k, e in self.globals.items():
            yield "global", k, e
        for k, e in self.calls.items():
            yield "call", k, e
        for t, fs in self.fields.items():
            for k, e in fs.items():
                yield f"field {t}", k, e
        for c, (r, t) in self.consts.items():
            yield f"enum {t}", c, {"rust": r}


def rule_names(rule, root=ROOT):
    """`pub const NAME: Self` inside `impl <rule.impl> {` of the rule's file."""
    text = (Path(root) / rule["file"]).read_text()
    m = re.search(r"^impl " + re.escape(rule["impl"]) + r" \{\n(.*?)^\}", text, re.S | re.M)
    names = re.findall(r"^\s*pub const ([A-Z][A-Z0-9_]*): Self\b", m.group(1), re.M) if m else []
    skip = tuple(rule.get("skip", []))
    return [n for n in names if not (skip and n.startswith(skip))]


_MAP = None


def default_map():
    global _MAP
    if _MAP is None:
        _MAP = CMap()
    return _MAP


# ---------------------------------------------------------------- parse

class Parser:
    """A C expression -> nested tuples; assignments, `++`, `--`, `,` and `sizeof` raise."""

    def __init__(self, text):
        self.toks, self.i = tokens(text), 0

    def peek(self, k=0):
        return self.toks[self.i + k] if self.i + k < len(self.toks) else None

    def take(self, want=None):
        t = self.peek()
        if t is None or want is not None and t != want:
            raise Untranslatable(f"expected {want}")
        self.i += 1
        return t

    def parse(self):
        node = self.ternary()
        if self.i != len(self.toks):
            raise Untranslatable(self.peek())
        return node

    def ternary(self):
        c = self.binary(0)
        if self.peek() != "?":
            return c
        self.take()
        a = self.ternary()
        self.take(":")
        return ("?", c, a, self.ternary())

    def binary(self, least):
        left = self.unary()
        while self.peek() in BINARY and BINARY[self.peek()] >= least:
            op = self.take()
            left = ("bin", op, left, self.binary(BINARY[op] + 1))
        return left

    def unary(self):
        t = self.peek()
        if t in ("!", "~", "-", "+", "&", "*"):
            self.take()
            return ("un", t, self.unary())
        if t in ("++", "--", "sizeof"):
            raise Untranslatable(t)
        if t == "(" and self.cast_end():
            self.i = self.cast_end()
            return self.unary()  # a cast changes no value the skeleton spells
        return self.postfix(self.primary())

    def cast_end(self):
        """Index after a `(type)` cast that starts here, else 0."""
        if self.peek(1) not in TYPE_WORDS:
            return 0
        k = self.i + 1
        while k < len(self.toks) and self.toks[k] != ")":
            if not re.fullmatch(r"\w+|\*", self.toks[k]):
                return 0
            k += 1
        nxt = self.toks[k + 1] if k + 1 < len(self.toks) else None
        return k + 1 if nxt is not None and (nxt not in BINARY or nxt in ("-", "*", "&")) else 0

    def primary(self):
        t = self.take()
        if t == "(":
            e = self.ternary()
            self.take(")")
            return e
        if t[0] == '"':
            while self.peek() and self.peek()[0] == '"':
                t = t[:-1] + self.take()[1:]
            return ("str", t)
        if t[0] == "'":
            return ("chr", t)
        if t[0].isdigit():
            return ("num", t)
        if re.fullmatch(r"[A-Za-z_]\w*", t):
            return ("id", t)
        raise Untranslatable(t)

    def postfix(self, n):
        while True:
            t = self.peek()
            if t in (".", "->"):
                self.take()
                n = ("mem", n, t, self.take())
            elif t == "[":
                self.take()
                n = ("idx", n, self.ternary())
                self.take("]")
            elif t == "(":
                self.take()
                args = []
                while self.peek() != ")":
                    args.append(self.ternary())
                    if self.peek() == ",":
                        self.take()
                    elif self.peek() != ")":
                        raise Untranslatable("call")
                self.take(")")
                n = ("call", n, args)
            elif t in ("++", "--"):
                raise Untranslatable(t)
            else:
                return n


# ---------------------------------------------------------------- render

class R:
    """Rendered Rust: code, its type (map type name, `int`, `bool`, ...) and precedence."""

    def __init__(self, code, type_="int", prec=ATOM, place=False):
        self.code, self.type, self.prec, self.place = code, type_, prec, place


def paren(r, prec):
    return r.code if r.prec >= prec else f"({r.code})"


def template_prec(t):
    """ATOM unless the template has an operator outside brackets."""
    s, depth = re.sub(r"\{\d+\}", "X", t), 0
    for k, ch in enumerate(s):
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        elif depth == 0 and re.match(r" (?:[-+*/%^|&<>]|[=!<>]=|&&|\|\||<<|>>) ", s[k:]):
            return LOWEST
    return ATOM


def fill(template, args):
    """Put rendered arguments into `{0}`, `{1}`; one standing alone needs no parentheses."""
    def sub(m):
        r = args[int(m.group(1))]
        left, right = template[:m.start()], template[m.end():]
        alone = re.search(r"(^|[(\[,]\s*)$", left) and re.match(r"\s*($|[)\],])", right)
        return r.code if alone else paren(r, ATOM)
    return re.sub(r"\{(\d+)\}", sub, template)


def from_entry(e, args=()):
    """An entry's template with `args` filled in; the entry's `args` list the C
    argument types it is certain for (`int` takes a mechanics call's result too)."""
    want = e.get("args")
    if want is not None and (len(want) != len(args) or any(
            a.type not in ({"int", "unknown"} if w == "int" else {w}) for a, w in zip(args, want))):
        raise Untranslatable(e["rust"])
    t = e["rust"]
    return R(fill(t, list(args)), e.get("type", "int"), template_prec(t), e.get("place", False))


class Scope:
    """What an expression is rendered against: local names and C types, mechanics
    functions (calls kept by C name), draw heads, the map."""

    def __init__(self, ltypes, mech=(), cmap=None):
        self.ltypes, self.mech = dict(ltypes), set(mech)
        self.map = cmap or default_map()

    def local_type(self, name):
        if self.ltypes[name].startswith("="):  # typed by its initializer
            return self.ltypes[name][1:]
        t = re.sub(r"\s+", " ", self.ltypes[name].replace("const ", "")).strip()
        if "[" in t:
            return "array"
        if t == "boolean":
            return "bool"
        if t.endswith("*"):
            return t if t in self.map.fields else "ptr"
        if t in self.map.fields:
            return t
        return "int" if set(t.split()) <= INT_TYPES else "unknown"


class Renderer:
    def __init__(self, scope):
        self.s = scope
        self.map = scope.map

    def go(self, n):
        return getattr(self, "r_" + {"?": "tern"}.get(n[0], n[0]))(n)

    # -- leaves

    def r_num(self, n):
        m = re.fullmatch(r"(0[xX][0-9a-fA-F]+|\d+)[uUlL]*", n[1])
        return R(m.group(1) if m else n[1])

    def r_str(self, n):
        return R(n[1], "str")

    def r_chr(self, n):
        return R(n[1], "char")

    def r_id(self, n):
        name = n[1]
        if name in self.s.ltypes:
            return R(rust_name(name), self.s.local_type(name), place=True)
        if name in ("TRUE", "FALSE"):
            return R(name.lower(), "bool")
        if name == "NULL":
            return R("NULL", "null")
        if name in self.map.globals:
            return from_entry(self.map.globals[name])
        if name in self.map.consts:
            rust, t = self.map.consts[name]
            return R(rust, t)
        raise Untranslatable(name)

    # -- access

    def chain(self, n):
        """`u.ualign.record` -> the text of a member chain of names, else None."""
        if n[0] == "id":
            return n[1]
        if n[0] == "mem" and n[2] == ".":
            head = self.chain(n[1])
            return head and f"{head}.{n[3]}"
        if n[0] == "un" and n[1] == "&":
            head = self.chain(n[2])
            return head and "&" + head
        return None

    def r_mem(self, n):
        whole = self.chain(n)
        if whole in self.map.globals:
            return from_entry(self.map.globals[whole])
        base = self.go(n[1])
        entry = self.map.fields.get(base.type, {}).get(n[3])
        if entry is None or (n[2] == "->") != base.type.endswith("*"):
            raise Untranslatable(n[3])
        return from_entry(entry, [base])

    def r_idx(self, n):
        whole = self.chain(n[1])
        entry = self.map.globals.get(f"{whole}[]") if whole else None
        if entry is None:
            raise Untranslatable("index")
        return from_entry(entry, [self.go(n[2])])

    def r_call(self, n):
        if n[1][0] != "id":
            raise Untranslatable("call")
        name, args = n[1][1], [self.go(a) for a in n[2]]
        if any(a.type in ("option", "null") for a in args):
            raise Untranslatable("nullable argument")
        if name in DRAWS:
            return R(f"self.{name}({', '.join(a.code for a in args)})")
        if name in self.map.calls:
            return from_entry(self.map.calls[name], args)
        if name in self.s.mech:
            return R(f"{name}({', '.join(a.code for a in args)})", "unknown")
        raise Untranslatable(name)

    # -- operators

    def r_un(self, n):
        op = n[1]
        if op == "!":
            return negate(self.go(n[2]))
        if op == "&":
            whole = self.chain(n)
            if whole in self.map.globals:
                return from_entry(self.map.globals[whole])
            raise Untranslatable("&")
        a = self.go(n[2])
        if op == "-" and a.type in ("int", "unknown"):
            return R(f"-{paren(a, UNARY)}", a.type, UNARY)
        if op == "+" and a.type in ("int", "unknown"):
            return a
        if op == "~" and a.type in ("int", "unknown"):
            return R(f"!{paren(a, UNARY)}", a.type, UNARY)
        raise Untranslatable(op)

    def r_bin(self, n):
        op = n[1]
        if op in ("&&", "||"):
            a, b = as_bool(self.go(n[2])), as_bool(self.go(n[3]))
            p = RUST_PREC[op]
            return R(f"{paren(a, p)} {op} {paren(b, p + 1)}", "bool", p)
        if op in ("==", "!="):
            return self.equality(op, n[2], n[3])
        a, b = self.go(n[2]), self.go(n[3])
        p = RUST_PREC[op]
        if op in ("<", "<=", ">", ">="):
            same_enum = a.type == b.type and self.map.enums.get(a.type, {}).get("ordered")
            if not (same_enum or numeric(a) and numeric(b)):
                raise Untranslatable(op)
            return R(f"{paren(a, p + 1)} {op} {paren(b, p + 1)}", "bool", p)
        if op == "|" and a.type == b.type == "wornmask":
            return R(f"{paren(a, p)} | {paren(b, p + 1)}", "wornmask", p)
        if not (numeric(a) and numeric(b)):
            raise Untranslatable(op)
        t = "int" if "int" in (a.type, b.type) else "unknown"
        return R(f"{paren(a, p)} {op} {paren(b, p + 1)}", t, p)

    def equality(self, op, x, y):
        a, b = self.go(x), self.go(y)
        if b.type == "null":
            a, b = b, a
        if a.type == "null":
            if b.type != "option":
                raise Untranslatable("NULL")
            return R(f"{paren(b, ATOM)}.{'is_none' if op == '==' else 'is_some'}()", "bool")
        if a.type.endswith("?") and b.type == a.type[:-1]:
            b = R(f"Some({b.code})", a.type)
        elif b.type.endswith("?") and a.type == b.type[:-1]:
            a = R(f"Some({a.code})", b.type)
        ok = (a.type == b.type and a.type not in ("option", "null", "str", "char", "array")
              or numeric(a) and numeric(b))
        if not ok:
            raise Untranslatable(op)
        p = RUST_PREC[op]
        return R(f"{paren(a, p + 1)} {op} {paren(b, p + 1)}", "bool", p)

    def r_tern(self, n):
        c, a, b = as_bool(self.go(n[1])), self.go(n[2]), self.go(n[3])
        t = a.type if a.type == b.type else "int" if numeric(a) and numeric(b) else None
        if t is None:
            raise Untranslatable("?:")
        return R(f"if {c.code} {{ {a.code} }} else {{ {b.code} }}", t, LOWEST)


def numeric(r):
    return r.type in ("int", "unknown")


def as_bool(r):
    """`r` in a C condition."""
    if r.type == "int":
        return R(f"{paren(r, RUST_PREC['!='] + 1)} != 0", "bool", RUST_PREC["!="])
    if r.type == "option":
        return R(f"{paren(r, ATOM)}.is_some()", "bool")
    if r.type in ("bool", "ptr", "unknown"):
        return r  # a pointer local or a mechanics call stays as C tests it
    raise Untranslatable(f"condition of {r.type}")


def negate(r):
    """C `!r`."""
    if r.type == "int":
        return R(f"{paren(r, RUST_PREC['=='] + 1)} == 0", "bool", RUST_PREC["=="])
    if r.type == "option":
        return R(f"{paren(r, ATOM)}.is_none()", "bool")
    if r.type in ("bool", "ptr", "unknown"):
        return R(f"!{paren(r, UNARY)}", "bool" if r.type == "bool" else r.type, UNARY)
    raise Untranslatable(f"! of {r.type}")


def translate(text, scope, boolean=False):
    """-> (rust, type) for C expression `text`, or None if an atom has no certain Rust form."""
    try:
        r = Renderer(scope).go(Parser(text).parse())
        if boolean:
            r = as_bool(r)
        elif r.type in ("null", "option"):
            return None
    except (Untranslatable, IndexError, KeyError):
        return None
    return r.code, r.type


def place(text, scope):
    """-> (rust place, type) for an assignable C lvalue, or None."""
    try:
        r = Renderer(scope).go(Parser(text).parse())
    except (Untranslatable, IndexError, KeyError):
        return None
    return (r.code, r.type) if r.place else None


def case_label(label, head_type, cmap=None):
    """A `case` label in Rust when its constant has the switch head's type."""
    cmap = cmap or default_map()
    c = cmap.consts.get(label)
    if c is None:
        e = cmap.globals.get(label)
        return e["rust"] if e and e.get("type", "int") == "int" and head_type in ("int", "unknown") else None
    rust, t = c
    if t == head_type:
        return rust
    if head_type == t + "?":
        return f"Some({rust})"
    return None
