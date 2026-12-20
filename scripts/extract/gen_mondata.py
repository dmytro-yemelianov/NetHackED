#!/usr/bin/env python3
"""Generate crates/nethacked-data/src/mondata.rs: one function per macro of include/mondata.h.

The macros come from data/nethack-5.0/mondata.toml (scripts/extract/c_tables.py), the flag bits from
monster_flags.toml, species and classes from monsters.toml and monster_classes.toml. Needs no C tree.

A macro that takes only a `permonst *` becomes `fn name(m: &MonsterDef) -> bool` (or `i32`). The body is
parsed as C: flag tests on `mflags1..3`, `msize`, `mlet`, `geno`, `mattk[i]`; comparisons with
`&mons[PM_X]`; `attacktype`, `dmgtype` and `dmgtype_fromattack`; calls of other such macros; `&&`, `||`,
`!`, `?:`, `+` and the comparisons. Anything else stops the run with the macro's name: nothing is guessed.
A macro that is left out is in EXCLUDED with its reason; a macro in neither place stops the run too.

Usage: gen_mondata.py [--check]
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_rust  # noqa: E402  (the C -> Rust vocabulary: attack types, damage types, sizes)

OUT = gen_rust.ROOT / "crates" / "nethacked-data" / "src" / "mondata.rs"

# The macros that are not generated, with the reason, in the order of the header.
EXCLUDED = {
    "monsndx": "reads `pmidx`; a `MonsterDef` has `id: Option<MonsterSpeciesId>` (`id.index()`)",
    "pm_resistance": "takes a mask as its second argument; use `MResist::intersects` on `resists`",
    "grounded": "reads game state (`has_ceiling(&u.uz)`)",
    "has_horns": "calls `num_horns`, a function of mondata.c, not a macro",
    "your_race": "reads the hero's race (`gu.urace.selfmask`)",
    "race_hostile": "reads the hero's race (`gu.urace.hatemask`); see `roles::race_hostile`",
    "race_peaceful": "reads the hero's race (`gu.urace.lovemask`); see `roles::race_peaceful`",
    "cantweararm": "calls `breakarm` and `sliparm`, functions of mondata.c, not macros",
    "befriend_with_obj": "takes an object as its second argument",
    "pmname": "takes a gender as its second argument; see `monsters::pmname`",
    "monsym": "reads the `def_monsyms` table; the class symbol of a `MonsterDef` is `glyph`",
}
FLAG = re.compile(r"M[123]_\w+$")
TOKEN = re.compile(r"\s*(0x[0-9a-fA-F]+[UL]*|\d+[UL]*|[A-Za-z_]\w*|->|&&|\|\||==|!=|<=|>=|[()\[\]&|!?:+<>,.])")
CMP = {"==": "==", "!=": "!=", "<": "<", "<=": "<=", ">": ">", ">=": ">="}


class Unsupported(Exception):
    pass


def tokens(text):
    out, i = [], 0
    while i < len(text):
        if text[i].isspace():
            i += 1
            continue
        m = TOKEN.match(text, i)
        if not m:
            raise Unsupported(f"cannot read {text[i:i + 12]!r}")
        out.append(m[1])
        i = m.end()
    return out


class Parser:
    """C expression -> tuples: ('num', n), ('id', s), ('un', op, x), ('bin', op, a, b), ('cond', c, a, b),
    ('arrow', x, field), ('dot', x, field), ('index', x, i), ('call', name, args)."""

    def __init__(self, text):
        self.toks, self.i = tokens(text), 0

    def peek(self):
        return self.toks[self.i] if self.i < len(self.toks) else None

    def take(self, want=None):
        t = self.peek()
        if t is None or want is not None and t != want:
            raise Unsupported(f"expected {want!r}, found {t!r}")
        self.i += 1
        return t

    def parse(self):
        node = self.cond()
        if self.peek() is not None:
            raise Unsupported(f"unexpected {self.peek()!r}")
        return node

    def cond(self):
        c = self.binary(0)
        if self.peek() == "?":
            self.take()
            a = self.cond()
            self.take(":")
            return ("cond", c, a, self.cond())
        return c

    LEVELS = [["||"], ["&&"], ["|"], ["&"], ["==", "!="], ["<", "<=", ">", ">="], ["+"]]

    def binary(self, level):
        if level == len(self.LEVELS):
            return self.unary()
        node = self.binary(level + 1)
        while self.peek() in self.LEVELS[level]:
            op = self.take()
            node = ("bin", op, node, self.binary(level + 1))
        return node

    def unary(self):
        if self.peek() in ("!", "&"):
            op = self.take()
            return ("un", op, self.unary())
        return self.postfix()

    def postfix(self):
        node = self.primary()
        while True:
            t = self.peek()
            if t == "->" or t == ".":
                self.take()
                node = ("arrow" if t == "->" else "dot", node, self.take())
            elif t == "[":
                self.take()
                node = ("index", node, self.cond())
                self.take("]")
            elif t == "(" and node[0] == "id":
                self.take()
                args = []
                while self.peek() != ")":
                    args.append(self.cond())
                    if self.peek() == ",":
                        self.take()
                self.take(")")
                node = ("call", node[1], args)
            else:
                return node

    def primary(self):
        t = self.take()
        if t == "(":
            node = self.cond()
            self.take(")")
            return node
        if re.fullmatch(r"0x[0-9a-fA-F]+[UL]*|\d+[UL]*", t):
            return ("num", int(t.rstrip("UL"), 0))
        if re.fullmatch(r"[A-Za-z_]\w*", t):
            return ("id", t)
        raise Unsupported(f"unexpected {t!r}")


def strip_outer(code):
    """`(a || b)` -> `a || b` when the first parenthesis closes at the end."""
    if not (code.startswith("(") and code.endswith(")")):
        return code
    depth = 0
    for i, c in enumerate(code):
        depth += (c == "(") - (c == ")")
        if depth == 0 and i < len(code) - 1:
            return code
    return code[1:-1]


def wrap(code, width=100):
    """Break a long body at its top-level `||` and `&&`, one operand a line."""
    if "\n" in code or len(code) + 4 <= width:
        return "\n".join("    " + line if line else line for line in code.split("\n"))
    parts, depth, start = [], 0, 0
    for i, c in enumerate(code):
        depth += (c in "([{") - (c in ")]}")
        if depth == 0 and code[i:i + 4] in (" || ", " && "):
            parts.append(code[start:i])
            start = i + 1
    parts.append(code[start:])
    return "    " + "\n        ".join(parts)


class Gen:
    def __init__(self, macros, species, classes, gens, flags):
        self.macros = {m["name"]: m for m in macros}
        self.species, self.classes, self.gens, self.flags = species, classes, gens, flags
        self.done, self.busy = {}, set()
        self.calls = []  # per macro being translated: the mondata.c functions its body calls

    # ---- names of C constants
    def const(self, name):
        """A C constant -> (rust, type)."""
        if FLAG.match(name):
            if name[3:].lower() not in self.flags[name[:2].lower()]:
                raise Unsupported(f"unknown flag {name}")
            return f"mflags::{name}", "word"
        if name.startswith("MZ_"):
            return f"MonsterSize::{gen_rust.pick(gen_rust.SIZE, name[3:].lower(), name)}", "size"
        if name.startswith("S_"):
            sym = self.classes.get(name[2:].lower())
            if sym is None:
                raise Unsupported(f"unknown class {name}")
            return gen_rust.rs_char(sym), "cls"
        if name.startswith("MS_"):
            return f"MonsterSound::{gen_rust.pick(gen_rust.SOUND, name[3:].lower(), name)}", "snd"
        if name.startswith("AT_") and name != "AT_ANY":
            return f"AttackType::{gen_rust.pick(gen_rust.AT, name[3:].lower(), name)}", "at"
        if name.startswith("AD_"):
            return f"DamageType::{gen_rust.pick(gen_rust.AD, name[3:].lower(), name)}", "ad"
        raise Unsupported(f"unknown name {name}")

    # ---- coercions
    @staticmethod
    def boolean(code, ty):
        if ty == "bool":
            return code
        if ty in ("word", "int"):
            return f"({code} != 0)"
        raise Unsupported(f"a {ty} used as a condition")

    @staticmethod
    def integer(code, ty):
        if ty == "bool":
            return f"({code} as i32)"
        if ty in ("int", "num"):
            return code
        raise Unsupported(f"a {ty} used as a number")

    def pm(self, name):
        if not name.startswith("PM_") or name[3:] not in self.species:
            raise Unsupported(f"unknown species {name}")
        return name[3:]

    # ---- expressions
    def tr(self, node, param):
        kind = node[0]
        if kind == "num":
            return str(node[1]), "num"
        if kind == "id":
            if node[1] == param:
                return "m", "ptr"
            return self.const(node[1])
        if kind == "arrow":
            return self.arrow(node, param)
        if kind == "un":
            return self.unary(node, param)
        if kind == "bin":
            return self.binary(node, param)
        if kind == "cond":
            return self.cond_chain(node, param)
        if kind == "call":
            return self.call(node, param)
        if kind == "dot":
            return self.attack_field(node, param)
        raise Unsupported(f"cannot translate {kind}")

    def cond_chain(self, node, param):
        """`c ? a : d ? b : e` as `if c { a } else if d { b } else { e }`; branches of one value share a test."""
        arms, tail = [], node
        while tail[0] == "cond":
            arms.append((self.tr(tail[1], param), self.tr(tail[2], param)))
            tail = tail[3]
        last = self.tr(tail, param)
        both = last[1] == "bool" and all(v[1] == "bool" for _, v in arms)
        lift = (lambda x: x[0]) if both else (lambda x: self.integer(*x))
        merged = []
        for c, v in arms:
            test = strip_outer(self.boolean(*c))
            if merged and merged[-1][1] == lift(v):
                merged[-1] = (f"{merged[-1][0]} || {test}", lift(v))
            else:
                merged.append((test, lift(v)))
        if merged[-1][1] == lift(last):
            raise Unsupported("a last branch that repeats the one before")
        text = " else ".join(f"if {t} {{\n    {v}\n}}" for t, v in merged)
        return f"{text} else {{\n    {lift(last)}\n}}", "bool" if both else "int"

    def arrow(self, node, param):
        _, base, field = node
        if self.tr(base, param)[1] != "ptr":
            raise Unsupported("a field of something else than the argument")
        if field in ("mflags1", "mflags2", "mflags3"):
            return f"m.flags{field[-1]}", "word"
        if field == "msize":
            return "m.size", "size"
        if field == "msound":
            return "m.msound", "snd"
        if field == "mlet":
            return "m.glyph", "cls"
        if field == "geno":
            return "geno", "geno"
        raise Unsupported(f"field {field}")

    def attack_field(self, node, param):
        _, (kind, (k2, base, field), idx), what = node[0], node[1], node[2]
        if kind != "index" or k2 != "arrow" or field != "mattk" or what not in ("aatyp", "adtyp") or idx[0] != "num":
            raise Unsupported("an attack field that is not `mattk[n].aatyp` or `.adtyp`")
        return f"{'at' if what == 'aatyp' else 'ad'}@{idx[1]}", "slot"

    def unary(self, node, param):
        _, op, x = node
        if op == "&":  # &mons[PM_X]
            if x[0] != "index" or x[1] != ("id", "mons") or x[2][0] != "id":
                raise Unsupported("an address other than `&mons[PM_X]`")
            return self.pm(x[2][1]), "species"
        code, ty = self.tr(x, param)
        return f"!{self.boolean(code, ty)}", "bool"

    def binary(self, node, param):
        _, op, a, b = node
        ca, ta = self.tr(a, param)
        if ta == "geno":
            if op != "&":
                raise Unsupported(f"`{op}` of `geno`")
            return f'm.gen_flags.iter().any(|g| g == "{self.flag_of_gen(b)}")', "bool"
        cb, tb = self.tr(b, param)
        if op in ("&&", "||"):
            left = self.boolean(ca, ta)
            if a[0] == "bin" and a[1] == op:  # a chain of one operator: one pair of parentheses
                left = left[1:-1]
            return f"({left} {op} {self.boolean(cb, tb)})", "bool"
        if op in ("&", "|"):
            if ta == tb == "word":
                return f"({ca} {op} {cb})", "word"
            raise Unsupported(f"`{op}` of {ta} and {tb}")
        if op == "+":
            left = self.integer(ca, ta)
            if a[0] == "bin" and a[1] == "+":
                left = left[1:-1]
            return f"({left} + {self.integer(cb, tb)})", "int"
        return self.compare(op, (ca, ta), (cb, tb))

    def flag_of_gen(self, node):
        if node[0] != "id" or not node[1].startswith("G_") or node[1][2:].lower() not in self.gens:
            raise Unsupported("`geno` masked with something else than a `G_*` flag")
        return node[1][2:].lower()

    def compare(self, op, a, b):
        (ca, ta), (cb, tb) = a, b
        if ta == "species" or tb == "species":
            return self.compare_species(op, a, b)
        if ta == "slot" or tb == "slot":
            slot, other = (a, b) if ta == "slot" else (b, a)
            if op not in ("==", "!=") or other[1] not in ("at", "ad"):
                raise Unsupported("a slot of `mattk` compared with something else than a type")
            field, n = slot[0].split("@")
            at = "first()" if n == "0" else f"get({n})"
            found = f"m.attacks.{at}.is_some_and(|a| a.{field} == {other[0]})"
            return (found if op == "==" else f"!{found}"), "bool"
        if ta in ("bool",) and cb == "0" and op in ("!=", "=="):  # `attacktype(..) != 0`: already a truth value
            return (ca if op == "!=" else f"!{ca}"), "bool"
        if ta == tb and ta in ("size", "cls", "at", "ad", "snd") or ta in ("word", "int") and tb in ("num", "word", "int"):
            return f"({ca} {CMP[op]} {cb})", "bool"
        if ta == "num" and tb in ("word", "int"):
            return f"({ca} {CMP[op]} {cb})", "bool"
        raise Unsupported(f"`{op}` of {ta} and {tb}")

    def compare_species(self, op, a, b):
        (ca, ta), (cb, tb) = a, b
        if ta == "species":
            (ca, ta), (cb, tb), op = (cb, tb), (ca, ta), {"<": ">", "<=": ">=", ">": "<", ">=": "<="}.get(op, op)
        if ta != "ptr" or tb != "species":
            raise Unsupported("a species compared with something else than the argument")
        sp = f"MonsterSpeciesId::{cb}"
        if op in ("==", "!="):
            return f"(m.id {CMP[op]} Some({sp}))", "bool"
        return f"m.id.is_some_and(|id| id.index() {CMP[op]} {sp}.index())", "bool"

    def call(self, node, param):
        _, name, args = node
        if name in ("attacktype", "dmgtype", "dmgtype_fromattack"):
            return self.attack_call(name, args, param)
        if name in self.macros and name not in EXCLUDED and len(args) == 1 and self.tr(args[0], param)[1] == "ptr":
            _, ty = self.function(name)
            return f"{name}(m)", ty
        raise Unsupported(f"call of {name}")

    def attack_call(self, name, args, param):
        want = {"attacktype": 2, "dmgtype": 2, "dmgtype_fromattack": 3}[name]
        if self.calls and name not in self.calls[-1]:
            self.calls[-1].append(name)
        if len(args) != want or self.tr(args[0], param)[1] != "ptr":
            raise Unsupported(f"{name} with other arguments")
        consts = [self.const(a[1]) if a[0] == "id" and a[1] != "AT_ANY" else ("ANY", "any") for a in args[1:]]
        if any(a[0] != "id" for a in args[1:]):
            raise Unsupported(f"{name} with a computed argument")
        if name == "attacktype":
            at = self.expect(consts[0], "at", name)
            return f"m.attacks.iter().any(|a| a.at == {at})", "bool"
        ad = self.expect(consts[0], "ad", name)
        if name == "dmgtype":
            return f"m.attacks.iter().any(|a| a.ad == {ad})", "bool"
        if args[2] == ("id", "AT_ANY"):
            return f"m.attacks.iter().any(|a| a.ad == {ad})", "bool"
        at = self.expect(consts[1], "at", name)
        return f"m.attacks.iter().any(|a| a.ad == {ad} && a.at == {at})", "bool"

    @staticmethod
    def expect(const, ty, name):
        if const[1] != ty:
            raise Unsupported(f"{name}: {const[0]} is not a {ty}")
        return const[0]

    # ---- one macro
    def function(self, name):
        """(source of `pub fn`, return type) of macro `name`."""
        if name in self.done:
            return self.done[name]
        m = self.macros[name]
        if name in self.busy:
            raise Unsupported("a macro that calls itself")
        self.busy.add(name)
        self.calls.append([])
        try:
            code, ty = self.tr(Parser(m["body"]).parse(), m["params"][0])
        except Unsupported as e:
            raise Unsupported(f"{name}: {e}") from None
        finally:
            self.busy.discard(name)
            calls = self.calls.pop()
        ret = {"bool": "bool", "int": "i32"}.get(ty)
        if ty == "word":  # C returns the masked word; nonzero is true
            code, ret = f"{code} != 0", "bool"
        if ret is None:
            raise Unsupported(f"{name}: the result is a {ty}")
        note = "" if ty != "word" else "\n///\n/// C returns the masked word; this is `word != 0`."
        # the mondata.c function the macro calls is made here too (scripts/plan/call_tree.py reads the tag)
        via = "".join(f", mondata.c {c}" for c in calls)
        src = (f"/// C `{name}({m['params'][0]})` ({m['src']}).{note}\n// C: mondata.h {name}{via}\n"
               f"pub fn {name}(m: &MonsterDef) -> {ret} {{\n{wrap(strip_outer(code))}\n}}\n")
        self.done[name] = (src, ret if ret == "bool" else "int")
        return self.done[name]


def build(data):
    """The text of mondata.rs from the loaded tables."""
    macros = data["macro"]
    classes = {c["id"]: c["symbol"] for c in data["monster_class"]}
    flags = {g: {f["name"] for f in data["flag"] if f["group"] == g} for g in ("m1", "m2", "m3")}
    gens = {g for m in data["monster"] for g in m.get("gen", [])}
    gen = Gen(macros, {m["id"] for m in data["monster"]}, classes, gens, flags)
    names = [m["name"] for m in macros]
    unknown = [n for n in EXCLUDED if n not in names]
    if unknown:
        raise Unsupported(f"{unknown[0]}: excluded, but not in include/mondata.h")
    bodies = []
    for m in macros:
        if m["name"] in EXCLUDED:
            continue
        if len(m["params"]) != 1:
            raise Unsupported(f"{m['name']}: takes {len(m['params'])} arguments and is not excluded")
        bodies.append(gen.function(m["name"])[0])
    head = ("// GENERATED by scripts/extract/gen_mondata.py from data/" + gen_rust.nhv.data_name() + "/*.toml.\n"
            "// Do not edit: change the data or the generator.\n"
            "//! C's `include/mondata.h`: the macros that take only a `permonst *`, as functions of a [`MonsterDef`].\n//!\n"
            "//! A species is asked through these, never by its name. A macro that tests a bit returns `bool`; the ones\n"
            "//! that count (`eyecount`, `emits_light`) return `i32`. Left out, and why:\n//!\n"
            + "".join(f"//! - `{n}`: {why}.\n" for n, why in EXCLUDED.items())
            + "\nuse nethacked_types::{AttackType, DamageType};\n\n"
            "use crate::mflags;\nuse crate::monsters::{MonsterSize, MonsterSound, MonsterSpeciesId};\nuse crate::ruleset::MonsterDef;\n\n")
    return head + "\n".join(bodies)


def load_all():
    load = gen_rust.load
    return {"macro": load("mondata.toml", "macro"), "monster_class": load("monster_classes.toml", "monster_class"),
            "flag": load("monster_flags.toml", "flag"), "monster": load("monsters.toml", "monster")}


def main():
    try:
        text = build(load_all())
    except Unsupported as e:
        sys.exit(f"gen_mondata: {e}")
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text() != text:
            sys.exit("gen_mondata: stale: mondata.rs (run scripts/extract/gen_mondata.py)")
    else:
        OUT.write_text(text)
    print("generated: mondata.rs")


if __name__ == "__main__":
    main()
