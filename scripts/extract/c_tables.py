#!/usr/bin/env python3
"""Extract NetHack 5.0 static tables (objects.h, monsters.h) into TOML data.

The C headers are only *text-expanded* with the system C preprocessor
(`cc -E`): we define the table macros (OBJECT, MON, ...) ourselves so every
record comes out as a brace tree with symbolic names intact. Nothing is
compiled or executed. Every symbol is validated against the identifiers the C
headers define; an unknown symbol aborts with its source line.

Usage: c_tables.py [--check] [--out DIR]
    writes data/<version>/*.toml (objects, monsters, ..., and the display symbols of
    include/defsym.h; the version folder and the C tree come from scripts/nhversion.py), or into DIR,
    which scripts/plan/upstream_diff.py uses to compare two C trees without touching the repository
"""
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)
# the C tree: $NETHACK_SRC (as the oracle kit reads it), else the link in the repo root (scripts/nhversion.py)
C = nhv.tree(ROOT)
INC = C / "include"
OUT = nhv.data_dir(ROOT, C)
C_TAG = nhv.tag(C)  # github.com/NetHack/NetHack tag the tree must match
DEFINES = ["MAIL_STRUCTURES"]  # unconditional in include/global.h
EXPECT_OBJECTS = 463  # objects[] minus strange object, generics and terminator
EXPECT_MONSTERS = 383
EXPECT_MATERIALS = 22  # enum obj_material_types: 0 (mysterious) .. 21 (stone)


def die(msg):
    sys.exit(f"c_tables: {msg}")


# ---------------------------------------------------------------- C facts

def header_defs():
    """All identifiers the relevant headers define, with integer values where known."""
    names, values = set(), {}
    for h in ["objclass.h", "skills.h", "prop.h", "color.h", "monattk.h",
              "monflag.h", "weight.h", "align.h", "artifact.h", "you.h", "attrib.h", "defsym.h", "sym.h"]:
        text = (INC / h).read_text(errors="replace")
        for m in re.finditer(r"^\s*#\s*define\s+([A-Z_][A-Z0-9_]*)\s+(\S+)", text, re.M):
            names.add(m[1])
            v = m[2].strip("()").rstrip("L").rstrip("U")
            if re.fullmatch(r"-?(0x[0-9a-fA-F]+|\d+)", v):
                values[m[1]] = int(v, 0)
            elif v in values:
                values[m[1]] = values[v]
        for m in re.finditer(r"^\s*([A-Z_][A-Z0-9_]*)\s*(?:=\s*(-?\d+)\s*,?|,)\s*(?:/\*.*)?$", text, re.M):
            names.add(m[1])
            if m[2] is not None:
                values[m[1]] = int(m[2])
        for body in re.findall(r"\benum\b[^{;]*\{(.*?)\}", re.sub(r"/\*.*?\*/", "", text, flags=re.S), re.S):
            for item in body.split(","):
                m = re.fullmatch(r"\s*([A-Z_][A-Z0-9_]*)\s*(?:=.*)?", item, re.S)
                if m:
                    names.add(m[1])
    for m in re.finditer(r"OBJCLASS2?\(\s*(\d+),\s*'(.)',\s*(\w+)", (INC / "defsym.h").read_text()):
        names.add(m[3] + "_CLASS")
        values[m[3] + "_CLASS"] = int(m[1])
        OBJ_GLYPH[m[3].lower()] = m[2]
    return names, values


OBJ_GLYPH = {}
NAMES, VALUES = header_defs()
COLOR_ALIAS = dict(re.findall(r"#define\s+(\w+)\s+(CLR_\w+)", (INC / "color.h").read_text()))
MONSYM = {m[2]: (m[1], m[0]) for m in re.findall(
    r"MONSYM\(\s*\d+,\s*'(\\?.)',\s*(\w+),\s*(S_\w+)", (INC / "defsym.h").read_text())}
# MONSYM tuple: S_X -> (BASENAME, glyph)
MONSYM = {k: (v[0], v[1].lstrip('\\')) for k, v in MONSYM.items()}
NAMES |= set(MONSYM)


# ------------------------------------------------------------ preprocessing

def cpp(source: str) -> str:
    args = ["cc", "-E", "-P", "-x", "c", f"-I{INC}"] + [f"-D{d}" for d in DEFINES] + ["-"]
    r = subprocess.run(args, input=source, capture_output=True, text=True)
    if r.returncode != 0:
        die("cc -E failed:\n" + r.stderr[-2000:])
    return r.stdout


TOKEN = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\[0-7]{1,3}|\\.|[^\'\\])\'|0x[0-9a-fA-F]+[UL]*|\d+[UL]*|[A-Za-z_]\w*|@@|[{}(),|*+\-]|\S')


def parse_records(text: str, tag: str):
    """Yield brace trees following each `@@ tag` marker."""
    toks = TOKEN.findall(text)
    i = 0
    while i < len(toks):
        if toks[i] == "@@" and toks[i + 1] == tag:
            node, i = brace(toks, i + 2)
            yield node
        else:
            i += 1


def brace(toks, i):
    """Parse `{ a, {..}, b }` into nested lists; scalars are token lists."""
    assert toks[i] == "{", toks[i:i + 5]
    i += 1
    items, cur = [], []
    while True:
        t = toks[i]
        if t == "{":
            node, i = brace(toks, i)
            cur = node
            continue
        if t in (",", "}"):
            items.append(cur)
            cur = []
            i += 1
            if t == "}":
                return items, i
            continue
        cur.append(t)
        i += 1


def scalar(toks, where):
    """Token list -> str | None | int | list of (sign, ident-or-int) terms."""
    toks = [t for t in toks if t not in ("(", ")")]
    if toks == ["char", "*", "0"] or toks == []:
        return None
    if not toks[0].startswith('"') and any(t in "/*+<>=" for t in toks):
        # arithmetic or comparison (e.g. HARDGEM(n) -> (n >= 8), 200 / 20 + 5):
        # evaluate as C integer arithmetic over literals and known constants
        expr = []
        for t in toks:
            if re.fullmatch(r"\d+[UL]*", t):
                expr.append(t.rstrip("UL"))
            elif t in VALUES:
                expr.append(str(VALUES[t]))
            elif t in "+-*<>=":
                expr.append(t)
            elif t == "/":
                expr.append("//")
            else:
                die(f"{where}: cannot evaluate {toks}")
        return [(1, int(eval("".join(expr).replace(">//", ">/"), {"__builtins__": {}})))]
    if toks[0].startswith('"'):
        return "".join(bytes(t[1:-1], "utf-8").decode("unicode_escape") for t in toks)
    terms, sign = [], 1
    for t in toks:
        if t == "|":
            continue
        if t == "-":
            sign = -1
            continue
        if re.fullmatch(r"0x[0-9a-fA-F]+[UL]*|\d+[UL]*", t):
            terms.append((sign, int(t.rstrip("UL"), 0)))
        elif re.fullmatch(r"[A-Za-z_]\w*", t):
            if t not in NAMES:
                die(f"{where}: unknown C symbol {t}")
            terms.append((sign, t))
        else:
            die(f"{where}: unexpected token {t!r} in {toks}")
        sign = 1
    return terms


def num(v, where):
    """Resolve a numeric field (ints and #define'd constants, summed)."""
    if v is None:
        return 0
    total = 0
    for sign, t in v:
        if isinstance(t, str):
            if t not in VALUES:
                die(f"{where}: no numeric value for {t}")
            t = VALUES[t]
        total += sign * t
    return total


def sym(v, where, prefix="", suffix=""):
    """A single symbolic value -> lowercase name without C prefix/suffix (or None)."""
    if v is None or v == [(1, 0)]:
        return None
    if len(v) != 1 or not isinstance(v[0][1], str):
        die(f"{where}: expected one symbol, got {v}")
    s = v[0][1]
    if not (s.startswith(prefix) and s.endswith(suffix)):
        die(f"{where}: {s} lacks {prefix}*{suffix}")
    return s[len(prefix):len(s) - len(suffix) if suffix else None].lower()


def flags(v, where, prefix):
    """`A | B | 3` -> (sorted names, integer remainder)."""
    names, rest = [], 0
    for sign, t in v or []:
        if isinstance(t, int):
            rest += sign * t
        elif t.startswith(prefix):
            names.append(t[len(prefix):].lower())
        else:
            die(f"{where}: {t} is not a {prefix}* flag")
    return names, rest


def color(v, where):
    s = v[0][1] if v and isinstance(v[0][1], str) else None
    if s is None:
        return None if num(v, where) == 0 else die(f"{where}: numeric color {v}")
    s = COLOR_ALIAS.get(s, s)
    if s == "NO_COLOR":
        return None
    return sym([(1, s)], where, "CLR_")


def source_lines(path: Path):
    """Map each C enum tag (last macro argument) to the line that ends the record."""
    out = {}
    for n, line in enumerate(path.read_text().splitlines(), 1):
        for m in re.finditer(r"\b([A-Z][A-Z0-9_]*)\s*\)\s*,?\s*(?:/\*.*)?$", line):
            out.setdefault(m[1], n)
    return out


# ------------------------------------------------------------------ objects

OBJ_MACROS = """
#define OBJ(name, desc) { name, desc }
#define BITS(nmkn,mrg,uskn,ctnr,mgc,chrg,uniq,nwsh,big,tuf,dir,sub,mtrl) \\
    { nmkn,mrg,uskn,ctnr,mgc,chrg,uniq,nwsh,big,tuf,dir,sub,mtrl }
#define OBJECT(obj,bits,prp,sym,prob,dly,wt,cost,sdam,ldam,oc1,oc2,nut,color,sn) \\
    @@ OBJECT { obj, bits, prp, sym, prob, dly, wt, cost, sdam, ldam, oc1, oc2, nut, color, sn }
#define MARKER(tag, sn)
"""
BIT_NAMES = ["name_known", "mergeable", "uses_known", "container", "magic",
             "charged", "unique", "no_wish", "bimanual", "tough"]


def objects():
    path = INC / "objects.h"
    text = path.read_text()
    start = text.index("#if defined(OBJECTS_DESCR_INIT)")
    end = text.index("\n", text.index("#endif  /* OBJECTS_DESCR_INIT"))
    src = OBJ_MACROS + text[:start] + text[end:]
    lines = source_lines(path)
    out = []
    for r in parse_records(cpp(src), "OBJECT"):
        (name, desc), bits, prp, cls, prob, dly, wt, cost, sdam, ldam, oc1, oc2, nut, col, sn = r
        if len(sn) != 1:
            die(f"objects.h: bad enum tag {sn}")
        sn = sn[0]
        if sn == "STRANGE_OBJECT" or sn.startswith("GENERIC_"):
            continue  # objects[0..MAXOCLASSES): placeholders, "none are actual objects"
        w = f"objects.h:{lines.get(sn, '?')} {sn}"
        b = [scalar(x, w) for x in bits]
        skill = num(b[11], w) if b[11] and isinstance(b[11][0][1], int) else None
        sub = b[11][0] if b[11] else None
        rec = {
            "id": sn,
            "name": scalar(name, w),
            "appearance": scalar(desc, w),
            "class": sym(scalar(cls, w), w, "", "_CLASS"),
            "glyph": None,
            "prob": num(scalar(prob, w), w),
            "delay": num(scalar(dly, w), w),
            "weight": num(scalar(wt, w), w),
            "cost": num(scalar(cost, w), w),
            "damage_small": num(scalar(sdam, w), w),
            "damage_large": num(scalar(ldam, w), w),
            "oc1": num(scalar(oc1, w), w),
            "oc2": num(scalar(oc2, w), w),
            "nutrition": num(scalar(nut, w), w),
            "color": color(scalar(col, w), w),
            "property": sym(scalar(prp, w), w),
            "material": sym(b[12], w),
            "flags": [n for n, v in zip(BIT_NAMES, b[:10]) if num(v, w)],
            "src": f"include/objects.h:{lines.get(sn, 0)}",
        }
        if sub and isinstance(sub[1], str) and sub[1] != "P_NONE":
            if sub[1].startswith("P_"):
                rec["skill"] = sub[1][2:].lower()
                rec["skill_is_ammo"] = sub[0] < 0 or None
            elif sub[1].startswith("ARM_"):
                rec["armor_slot"] = sub[1][4:].lower()
            else:
                die(f"{w}: unknown sub {sub}")
        elif skill:
            die(f"{w}: numeric sub {skill}")
        d = b[10]
        if d and d != [(1, 0)]:
            rec["dir"] = [t.lower() for _, t in d] if all(isinstance(t, str) for _, t in d) else die(f"{w}: dir {d}")
        rec["glyph"] = OBJ_GLYPH[rec["class"]]
        if rec["name"] is None and rec["appearance"] is None:
            die(f"{w}: object with neither name nor appearance")
        out.append(rec)
    return out


# ----------------------------------------------------------------- monsters

MON_MACROS = """
#define MON(nam, sym, lvl, gen, atk, siz, mr1, mr2, flg1, flg2, flg3, d, col, bn) \\
    @@ MON { nam, sym, lvl, gen, atk, siz, mr1, mr2, flg1, flg2, flg3, d, col, bn }
#define NAM(name) { 0, 0, name }
#define NAMS(namm, namf, namn) { namm, namf, namn }
#define LVL(lvl, mov, ac, mr, aln) { lvl, mov, ac, mr, aln }
#define SIZ(wt, nut, snd, siz) { wt, nut, snd, siz }
#define ATTK(at, ad, n, d) { at, ad, n, d }
#define A(a1, a2, a3, a4, a5, a6) { a1, a2, a3, a4, a5, a6 }
#define NO_ATTK { 0, 0, 0, 0 }
#include "monsters.h"
"""
SIZES = {VALUES[k]: k for k in NAMES if k.startswith("MZ_") and k in VALUES and k not in ("MZ_HUMAN",)}


def corpse_timeout_facts():
    """Retain source identity tests, without running C or inferring display names.

    Pinned 5.0 start_corpse_timeout: mkobj.c:1403-1406 exempts before RNG;
    mondata.h:161-163 defines Rider identity. Troll's class already is glyph.
    Refuse a changed predicate rather than silently creating incomplete facts.
    """
    text = (C / "src" / "mkobj.c").read_text()
    match = re.search(r"if \(body->corpsenm == (PM_\w+) \|\| body->corpsenm == (PM_\w+)\)\s*return;", text)
    if not match:
        die("mkobj.c: unsupported nonrotting corpse predicate")
    never = {symbol.removeprefix("PM_") for symbol in match.groups()}
    text = (INC / "mondata.h").read_text()
    match = re.search(r"#define is_rider\(ptr\)(.*?)(?=\n/\*)", text, re.S)
    if not match:
        die("mondata.h: missing is_rider predicate")
    predicate = " ".join(match[1].replace("\\\n", "").split())
    if not re.fullmatch(r"\(\(ptr\) == &mons\[PM_\w+\](?: \|\|\s*\(ptr\) == &mons\[PM_\w+\])*\)", predicate):
        die("mondata.h: unsupported is_rider predicate")
    riders = {symbol.removeprefix("PM_") for symbol in re.findall(r"PM_\w+", predicate)}
    if never & riders:
        die("overlapping corpse timeout source predicates")
    return never, riders


def corpse_thaw_facts():
    """Pinned pickup.c:2779-2798; retain both mtraits and corpsenm branches.

    The assignment clears norevive for the exception, and sets it otherwise.
    Refuse changed predicates or assignments rather than inventing policy.
    """
    text = (C / "src" / "pickup.c").read_text()
    match = re.search(r"void\s+removed_from_icebox\(struct obj \*obj\)\s*\{(.*?)\n\}", text, re.S)
    if not match:
        die("pickup.c: missing removed_from_icebox")
    body = " ".join(re.sub(r"/\*.*?\*/", "", match[1], flags=re.S).split())
    match = re.search(r"struct monst \*m = get_mtraits\(obj, FALSE\); boolean iceT = m \? \(m->data == &mons\[(PM_\w+)\]\) : \(obj->corpsenm == (PM_\w+)\); obj->norevive = iceT \? 0 : 1; start_corpse_timeout\(obj\);", body)
    if not match or match[1] != match[2]:
        die("pickup.c: unsupported corpse thaw predicate/assignment")
    return match[1].removeprefix("PM_")


def monsters():
    never, riders = corpse_timeout_facts()
    thaw_exception = corpse_thaw_facts()
    lines = source_lines(INC / "monsters.h")
    out = []
    for r in parse_records(cpp(MON_MACROS), "MON"):
        nam, s, lvl, gen, atk, siz, mr1, mr2, f1, f2, f3, diff, col, bn = r
        bn = bn[0]
        w = f"monsters.h:{lines.get(bn, '?')} {bn}"
        male, female, neutral = (None if scalar(x, w) == [(1, 0)] else scalar(x, w) for x in nam)
        cls = scalar(s, w)[0][1]
        if cls not in MONSYM:
            die(f"{w}: unknown monster class {cls}")
        lv, mov, ac, mr, aln = (num(scalar(x, w), w) for x in lvl)
        gflags, freq = flags(scalar(gen, w), w, "G_")
        attacks = []
        for a in atk:
            at, ad, n, d = (scalar(x, w) for x in a)
            if num(at, w) == 0 and num(ad, w) == 0 and num(n, w) == 0 and num(d, w) == 0:
                continue
            attacks.append({"at": sym(at, w, "AT_"), "ad": sym(ad, w, "AD_"),
                            "n": num(n, w), "d": num(d, w)})
        wt, nut, snd, size = (scalar(x, w) for x in siz)
        size_sym = size[0][1] if isinstance(size[0][1], str) else SIZES.get(num(size, w))
        rec = {
            "id": bn,
            "name": neutral,
            "name_male": male,
            "name_female": female,
            "class": MONSYM[cls][0].lower(),
            "glyph": MONSYM[cls][1],
            "corpse_timeout_policy": "never" if bn in never else "rider" if bn in riders else "ordinary",
            "corpse_thaw_policy": "ice_troll" if bn == thaw_exception else "ordinary",
            "level": lv, "speed": mov, "ac": ac, "mr": mr, "alignment": aln,
            "gen": gflags, "frequency": freq,
            "attacks": attacks,
            "weight": num(wt, w), "nutrition": num(nut, w),
            "sound": "silent" if snd == [(1, 0)] else sym(snd, w, "MS_"),  # C writes MS_SILENT as a bare 0
            "size": sym([(1, size_sym)], w, "MZ_"),
            "resists": flags(scalar(mr1, w), w, "MR_")[0],
            "conveys": flags(scalar(mr2, w), w, "MR_")[0],
            "flags1": flags(scalar(f1, w), w, "M1_")[0],
            "flags2": flags(scalar(f2, w), w, "M2_")[0],
            "flags3": flags(scalar(f3, w), w, "M3_")[0],
            "difficulty": num(scalar(diff, w), w),
            "color": color(scalar(col, w), w),
            "src": f"include/monsters.h:{lines.get(bn, 0)}",
        }
        out.append(rec)
    ids = {m["id"] for m in out}
    if thaw_exception not in ids:
        die("corpse thaw predicate references unknown monster identity")
    if (never | riders) - ids:
        die("corpse timeout predicate references unknown monster identities")
    return out


# ---------------------------------------------------------------- artifacts

ART_MACRO = """
#define A(nam, typ, s1, s2, mt, atk, dfn, cry, inv, al, cl, rac, gs, gv, cost, clr, bn) \\
    @@ ART { nam, typ, s1, s2, mt, atk, dfn, cry, inv, al, cl, rac, gs, gv, cost, clr, bn }
"""


def artifacts(objs, mons):
    path = INC / "artilist.h"
    text = path.read_text()
    start = text.index("#if defined(MAKEDEFS_C)")
    end = text.index("\n", text.index("#endif /* MAKEDEFS_C"))
    helpers = text[text.index("/* clang-format off */"):text.index("/* clang-format on */")]
    NAMES.update(o["id"] for o in objs)
    NAMES.update("PM_" + m["id"] for m in mons)
    NAMES.add("NON_PM")
    lines = source_lines(path)
    out = []
    for r in parse_records(cpp(ART_MACRO + helpers + text[:start] + text[end:]), "ART"):
        nam, typ, s1, s2, mt, atk, dfn, cry, inv, al, cl, rac, gs, gv, cost, clr, bn = r
        bn = bn[0]
        if bn in ("NONARTIFACT", "TERMINATOR"):
            continue
        w = f"artilist.h:{lines.get(bn, '?')} {bn}"

        def attack(a):
            _, ad, n, d = (scalar(x, w) for x in a)
            if num(ad, w) == 0 and num(n, w) == 0 and num(d, w) == 0 and ad in (None, [(1, 0)]):
                return None
            return {"ad": sym(ad, w, "AD_") or "phys", "n": num(n, w), "d": num(d, w)}

        def pm(v):
            s = sym(v, w)
            return None if s in (None, "non_pm") else s.upper()[3:]

        rec = {
            "id": bn,
            "name": scalar(nam, w),
            "base": sym(scalar(typ, w), w).upper(),
            "spfx": flags(scalar(s1, w), w, "SPFX_")[0],
            "cspfx": flags(scalar(s2, w), w, "SPFX_")[0],
            # meaning depends on spfx: DCLAS -> S_ class, DMONS -> PM_, DFLAG2 -> M2_ flags
            "targets": [t for _, t in scalar(mt, w) or [] if isinstance(t, str)],
            "attack": attack(atk),
            "defense": attack(dfn),
            "carried": attack(cry),
            "invoke": sym(scalar(inv, w), w),
            "alignment": num(scalar(al, w), w),
            "role": pm(scalar(cl, w)),
            "race": pm(scalar(rac, w)),
            "gen_spe": num(scalar(gs, w), w),
            "gift_value": num(scalar(gv, w), w),
            "cost": num(scalar(cost, w), w),
            "color": color(scalar(clr, w), w),
            "src": f"include/artilist.h:{lines.get(bn, 0)}",
        }
        out.append(rec)
    return out


# ------------------------------------------------------- class probabilities

def class_probs():
    """`static const struct icp NAME[] = { { prob, X_CLASS }, ... };` from mkobj.c."""
    path = C / "src" / "mkobj.c"
    text = path.read_text()
    out = []
    for m in re.finditer(r"static const struct icp (\w+)\[\]\s*=\s*\{(.*?)\};", text, re.S):
        line = text.count("\n", 0, m.start()) + 1
        w = f"mkobj.c:{line} {m[1]}"
        entries = []
        for prob, cls in re.findall(r"\{\s*(\d+)\s*,\s*(\w+)\s*\}", m[2]):
            if cls not in NAMES or not cls.endswith("_CLASS"):
                die(f"{w}: unknown class {cls}")
            entries.append({"class": cls[:-6].lower(), "prob": int(prob)})
        if sum(e["prob"] for e in entries) != 100:
            die(f"{w}: probabilities sum to {sum(e['prob'] for e in entries)}, mkobj() rolls rnd(100)")
        out.append({"id": m[1], "entries": entries, "src": f"src/mkobj.c:{line}"})
    if [t["id"] for t in out] != ["mkobjprobs", "boxiprobs", "rogueprobs", "hellprobs"]:
        die(f"unexpected icp tables {[t['id'] for t in out]}")
    return out


# ------------------------------------------------------------ roles / races

def c_array(path, decl, line=None):
    """The `{ ... }` initializer body of `decl` (e.g. `roles[NUM_ROLES+1]`).

    With `line`, `decl` must stand on that line (1-based): a `static` array inside a function body
    is found by its name and line, so a later use of the same name is never taken for it.
    """
    text = path.read_text()
    if line is None:
        at = text.index(decl)
    else:
        at = sum(len(l) + 1 for l in text.split("\n")[:line - 1])
        at = text.find(decl, at)
        if at < 0 or text.count("\n", 0, at) + 1 != line:
            die(f"{path.name}:{line}: no `{decl}` on that line")
    start = text.index("{", at)
    depth = 0
    for i in range(start, len(text)):
        depth += {"{": 1, "}": -1}.get(text[i], 0)
        if depth == 0:
            body = text[start:i + 1]
            if re.search(r"^\s*#", body, re.M):  # `#ifdef OS2` names of other ports: not ours
                body = cpp(body)
            return body, text.count("\n", 0, start) + 1
    die(f"{path.name}: unterminated {decl}")


# ------------------------------------------- M4: naming, grammar and o_init tables

def c_rows(path, decl, line=None):
    """Top-level elements of the C initializer of `decl`: token lists, or nested rows for `{ .. }`.

    A trailing comma and the C terminator row (`0`, `{ 0, .. }`) are the caller's to drop.
    """
    body, line = c_array(path, decl, line)
    node, _ = brace(TOKEN.findall(blank_comments(body)), 0)
    while node and node[-1] == []:
        node.pop()
    return node, line


def c_str(toks, where):
    """A C string constant (adjacent literals joined); a null pointer is None."""
    strs = [t for t in toks if t.startswith('"')]
    if strs:
        return "".join(bytes(t[1:-1], "utf-8").decode("unicode_escape") for t in strs)
    if toks and toks[-1] == "0":
        return None
    die(f"{where}: not a string: {toks}")


def c_ident(toks, where):
    t = [x for x in toks if x not in ("(", ")") and x not in ("char", "short", "int", "const")]
    if len(t) != 1:
        die(f"{where}: not one name: {toks}")
    return t[0]


def table_rows(path, decl, cols, kinds, terminator=True, line=None):
    """Rows of a C table as dicts: `cols` names the cells, `kinds` (str, char, obj, class, int) reads each."""
    rel = f"src/{path.name}"
    rows, line = c_rows(path, decl, line)
    where = f"{rel}:{line} {decl}"
    read = {"str": c_str, "obj": c_ident, "class": c_ident, "char": lambda t, w: chr(char_code(t[0], w))}
    out = []
    for r in rows:
        cells = r if r and isinstance(r[0], list) else [r]
        if terminator and (not cells[0] or cells[0][-1] == "0" and not any(t.startswith('"') for t in cells[0])):
            continue
        if len(cells) != len(cols):
            die(f"{where}: row {r} has {len(cells)} cells, expected {len(cols)}")
        rec = {c: num(scalar(cell, where), where) if k == "int" else read[k](cell, where)
               for c, k, cell in zip(cols, kinds, cells)}
        rec["src"] = f"{rel}:{line}"
        out.append(rec)
    return out


def m4_tables(objs, mons):
    """The C static tables of M4 (objnam.c, o_init.c, invent.c, mkobj.c, options.c, ...)."""
    src = C / "src"
    oid = {o["id"] for o in objs}

    def objref(rows, col):
        for r in rows:
            if r[col] not in oid:
                die(f"{r['src']}: unknown object {r[col]}")
        return rows

    def classref(rows, col):
        for r in rows:
            n = r[col]
            if not n.endswith("_CLASS") or n not in NAMES:
                die(f"{r['src']}: unknown class {n}")
            r[col] = n[:-6].lower()
        return rows

    def strs(path, decl, ncol="value", **kw):
        return table_rows(path, decl, [ncol], ["str"], **kw)

    grammar = {
        "special_subjs": strs(src / "objnam.c", "special_subjs[]"),
        "one_off": table_rows(src / "objnam.c", "sing_plur one_off[]", ["sing", "plur"], ["str", "str"]),
        "as_is": strs(src / "objnam.c", "*const as_is[]"),
        "already_plural": strs(src / "objnam.c", "*const already_plural[]"),
        "ch_k": strs(src / "objnam.c", "*const ch_k[]"),
        "no_men": strs(src / "objnam.c", "*const no_men[]"),
        "no_man": strs(src / "objnam.c", "*const no_man[]"),
        "compounds": strs(src / "objnam.c", "*const compounds[]"),
        "sir_terry_novels": strs(src / "do_name.c", "*const sir_Terry_novels[]"),
        "candy_wrappers": strs(src / "read.c", "*const candy_wrappers[]"),
        "shirt_msgs": strs(src / "read.c", "*const shirt_msgs[]"),
        "hawaiian_motifs": strs(src / "read.c", "*const hawaiian_motifs[]"),
        "apron_msgs": strs(src / "read.c", "*const apron_msgs[]"),
        "tintxts": table_rows(src / "eat.c", "} tintxts[] =", ["txt", "nut", "fodder", "greasy"],
                              ["str", "int", "int", "int"], terminator=False),
        "names": table_rows(src / "invent.c", "const char *names[] =", ["value"], ["str"], terminator=False),
        "disco_orders_descr": strs(src / "o_init.c", "*const disco_orders_descr[]"),
    }
    for r in grammar["tintxts"]:
        r["fodder"], r["greasy"] = bool(r["fodder"]), bool(r["greasy"])
    grammar["capital_mons"] = capital_mons(mons)
    tables = {
        "japanese_items": objref(table_rows(src / "objnam.c", "Jitem Japanese_items[]", ["obj", "name"], ["obj", "str"]), "obj"),
        "wrp": strs(src / "objnam.c", "*const wrp[]"),
        "wrpsym": classref(table_rows(src / "objnam.c", "char wrpsym[]", ["class"], ["class"]), "class"),
        "o_ranges": classref(objref(objref(table_rows(
            src / "objnam.c", "o_range o_ranges[]", ["name", "class", "first", "last"],
            ["str", "class", "obj", "obj"]), "first"), "last"), "class"),
        "spellings": objref(table_rows(src / "objnam.c", "} spellings[] =", ["sp", "ob"], ["str", "obj"]), "ob"),
        "shuffle_classes": classref(table_rows(src / "o_init.c", "shuffle_classes[] =", ["class"], ["class"]), "class"),
        "shuffle_types": objref(table_rows(src / "o_init.c", "shuffle_types[] =", ["obj"], ["obj"]), "obj"),
        "uniq_objs": objref(table_rows(src / "o_init.c", "uniq_objs[] =", ["obj"], ["obj"]), "obj"),
        "def_inv_order": classref(table_rows(src / "options.c", "def_inv_order[MAXOCLASSES] =", ["class"], ["class"]), "class"),
        "grownups": grownups(mons),
        "alt_names": alt_names(mons),
        "dknowns": classref(table_rows(src / "mkobj.c", "dknowns[] =", ["class"], ["class"]), "class"),
        # decl.c:90, indexed by `enum obj_material_types` (objclass.h): one word per material, 0..LAST_MATERIAL
        "materialnm": table_rows(src / "decl.c", "*materialnm[] =", ["value"], ["str"], terminator=False),
    }
    if len(tables["materialnm"]) != EXPECT_MATERIALS:
        die(f"{len(tables['materialnm'])} materialnm words, expected {EXPECT_MATERIALS}")
    return grammar, tables


def grownups(mons):
    """`grownups[][2]` (src/mondata.c:1228): `(little, big)` species, in C order.

    The `#if 0` DEFERRED row is not compiled and the `NON_PM` terminator row is dropped
    (`little_to_big` stops at the first entry below LOW_PM).
    """
    path = C / "src" / "mondata.c"
    body, line = c_array(path, "grownups[][2]")
    body = re.sub(r"#if 0.*?#endif", "", blank_comments(body), flags=re.S)
    node, _ = brace(TOKEN.findall(body), 0)
    ids = {m["id"] for m in mons}
    where = f"src/mondata.c:{line} grownups[][2]"
    out = []
    for row in node:
        if not row or not isinstance(row[0], list):
            continue
        names = [c_ident(c, where) for c in row]
        if names == ["NON_PM", "NON_PM"]:
            break
        if len(names) != 2 or any(not n.startswith("PM_") or n[3:] not in ids for n in names):
            die(f"{where}: bad row {names}")
        out.append({"little": names[0][3:], "big": names[1][3:], "src": f"src/mondata.c:{line}"})
    return out


def alt_names(mons):
    """`names[]` of `name_to_monplus` (src/mondata.c:946): `struct alt_spl` rows, in C order.

    The alternate spellings, outdated names and irregular plurals a wish or `#genesis` accepts, each with
    its species and gender hint (`enum mgender`, include/monflag.h:214). The `{ 0, NON_PM, NEUTRAL }`
    terminator is dropped.
    """
    path = C / "src" / "mondata.c"
    body, line = c_array(path, "struct alt_spl names[]")
    node, _ = brace(TOKEN.findall(blank_comments(body)), 0)
    ids = {m["id"] for m in mons}
    where = f"src/mondata.c:{line} struct alt_spl names[]"
    out = []
    for row in node:
        if not row or not isinstance(row[0], list):
            continue
        if len(row) != 3:
            die(f"{where}: bad row {row}")
        name = c_str(row[0], where)
        if name is None:
            break
        pm, gender = c_ident(row[1], where), c_ident(row[2], where)
        if not pm.startswith("PM_") or pm[3:] not in ids:
            die(f"{where}: unknown species {pm}")
        if gender not in ("MALE", "FEMALE", "NEUTRAL"):
            die(f"{where}: unknown gender hint {gender}")
        out.append({"name": name, "species": pm[3:], "gender": gender.lower(), "src": f"src/mondata.c:{line}"})
    return out


def capital_mons(mons):
    """`init_CapMons` pass 1 (rumors.c:836): the capitalized `pmnames` of `mons[]`, in order."""
    out = []
    for m in mons:
        uniq = "uniq" in m["gen"]
        # C: objnam.c the_unique_pm
        if "pname" in m["flags2"]:
            the_unique = False
        else:
            if m["id"] in ("HIGH_CLERIC", "LONG_WORM_TAIL"):
                uniq = False
            if m["id"] == "WIZARD_OF_YENDOR":
                uniq = True
            the_unique = uniq
        if "uniq" in m["gen"] and not the_unique:
            continue
        for nam in (m.get("name_male"), m.get("name_female"), m.get("name")):  # MALE, FEMALE, NEUTRAL
            if nam and nam[0] != nam[0].lower():
                out.append({"value": nam, "mon": m["id"], "src": m["src"]})
    return out


def innate_abilities():
    """C `*_abil[]` (attrib.c): `{ ulevel, &H<prop>, gainstr, losestr }` by role/race filecode."""
    path = C / "src" / "attrib.c"
    text = path.read_text()
    row = re.compile(r'\{\s*(\d+),\s*&\(?H(\w+)\)?,\s*"([^"]*)",\s*"([^"]*)"\s*\}')
    props = (INC / "youprop.h").read_text()
    out = {}
    for m in re.finditer(r"\b(\w{3})_abil\[\] = \{(.*?)\{ 0, 0, 0, 0 \} \}", text, re.S):
        line = text.count("\n", 0, m.start()) + 1
        rows = row.findall(m[2])
        if len(rows) != m[2].count("&"):
            die(f"attrib.c:{line}: {m[1]}_abil has rows the extractor cannot read")
        for _, prop, _, _ in rows:
            if f"#define H{prop} " not in props:
                die(f"attrib.c:{line}: unknown property H{prop}")
        out[m[1].capitalize()] = [{"level": int(lv), "property": prop.lower(), "gain": g, "lose": lo,
                                   "src": f"src/attrib.c:{line}"} for lv, prop, g, lo in rows]
    if len(out) != 18:
        die(f"attrib.c: {len(out)} *_abil tables, expected 18")
    return out


def roles_races(objs, mons, arts):
    path = C / "src" / "role.c"
    NAMES.update("PM_" + m["id"] for m in mons)
    NAMES.update("ART_" + a["id"] for a in arts)
    NAMES.update(o["id"] for o in objs)
    NAMES.update(["NON_PM"])
    stats = ["str", "int", "wis", "dex", "con", "cha"]
    adv = ["infix", "inrnd", "lofix", "lornd", "hifix", "hirnd"]

    def advance(v, w):
        return dict(zip(adv, (num(scalar(x, w), w) for x in v)))

    def pm(v, w):
        s_ = sym(scalar(v, w), w)
        return None if s_ in (None, "non_pm") else s_.upper()[3:]

    def rolename(v, w):
        m, f = (scalar(x, w) for x in v)
        return {k: x for k, x in (("male", m), ("female", f)) if x not in (None, [(1, 0)])}

    roles, races = [], []
    abil = innate_abilities()
    body, line = c_array(path, "roles[NUM_ROLES+1]")
    (tree,) = parse_records(cpp('#define STR18(x) (18 + (x))\n@@ ROLES ' + body), "ROLES")
    for r in tree:
        if len(r) != 32:
            continue  # terminator / trailing comma
        name = rolename(r[0], "role.c")
        w = f"role.c roles[] {name['male']}"
        (rname, ranks, lg, ng, cg, fc, home, inter, mnum, pet, ldr, guard, nem, en1, en2, es1, es2,
         qarti, allow, abase, adist, hpadv, enadv, xlev, initrec, sbase, sheal, sshld, sarmr, sstat,
         sspec, ssbon) = r
        roles.append({
            "id": name["male"].upper(), "name": name["male"], "name_female": name.get("female"),
            "ranks": [rolename(x, w) for x in ranks],
            # Priests have no gods of their own (0): they borrow another role's pantheon
            "gods": [g if isinstance(g, str) else "" for g in (scalar(x, w) for x in (lg, ng, cg))],
            "filecode": scalar(fc, w), "homebase": scalar(home, w), "intermed": scalar(inter, w),
            "monster": pm(mnum, w), "pet": pm(pet, w), "leader": pm(ldr, w), "guardian": pm(guard, w),
            "nemesis": pm(nem, w), "enemy1": pm(en1, w), "enemy2": pm(en2, w),
            "enemy1_class": sym(scalar(es1, w), w, "S_"), "enemy2_class": sym(scalar(es2, w), w, "S_"),
            "quest_artifact": (sym(scalar(qarti, w), w) or "").upper()[4:] or None,
            "allow": [t[1].lower() for t in scalar(allow, w) if isinstance(t[1], str)],
            "attr_base": dict(zip(stats, (num(scalar(x, w), w) for x in abase))),
            "attr_dist": dict(zip(stats, (num(scalar(x, w), w) for x in adist))),
            "hp_advance": advance(hpadv, w), "energy_advance": advance(enadv, w),
            "xlev": num(scalar(xlev, w), w), "initial_record": num(scalar(initrec, w), w),
            "spell_base": num(scalar(sbase, w), w), "spell_heal": num(scalar(sheal, w), w),
            "spell_shield": num(scalar(sshld, w), w), "spell_armor": num(scalar(sarmr, w), w),
            "spell_stat": sym(scalar(sstat, w), w, "A_"), "spell_special": sym(scalar(sspec, w), w).upper(),
            "spell_special_bonus": num(scalar(ssbon, w), w),
            "abilities": [{k: v for k, v in a.items() if k != "src"} for a in abil[scalar(fc, w)]],
            "src": f"src/role.c:{line}",
        })
    body, line = c_array(path, "races[NUM_RACES + 1]")
    (tree,) = parse_records(cpp('#define STR18(x) (18 + (x))\n@@ RACES ' + body), "RACES")
    for r in tree:
        if len(r) != 16:
            continue  # UNDEFINED_RACE terminator / trailing comma
        noun = scalar(r[0], "role.c")
        if noun in (None, [(1, 0)]):
            continue
        w = f"role.c races[] {noun}"
        (noun_, adj, coll, fc, indiv, mnum, mummy, zombie, allow, selfmask, lovemask, hatemask,
         amin, amax, hpadv, enadv) = r
        flagl = lambda v: [t[1].lower() for t in (scalar(v, w) or []) if isinstance(t[1], str)]
        races.append({
            "id": noun.upper(), "noun": noun, "adjective": scalar(adj, w), "collective": scalar(coll, w),
            "filecode": scalar(fc, w), "individual": rolename(indiv, w),
            "monster": pm(mnum, w), "mummy": pm(mummy, w), "zombie": pm(zombie, w),
            "allow": flagl(allow), "self": flagl(selfmask), "loves": flagl(lovemask), "hates": flagl(hatemask),
            "attr_min": dict(zip(stats, (num(scalar(x, w), w) for x in amin))),
            "attr_max": dict(zip(stats, (num(scalar(x, w), w) for x in amax))),
            "hp_advance": advance(hpadv, w), "energy_advance": advance(enadv, w),
            "abilities": [{k: v for k, v in a.items() if k != "src"} for a in abil[scalar(fc, w)]],
            "src": f"src/role.c:{line}",
        })
    if len(roles) != 13 or len(races) != 5:
        die(f"{len(roles)} roles / {len(races)} races, expected 13 / 5")
    return roles, races


# --------------------------------------------- properties, skills and kits

def blank_comments(text):
    """C comments blanked out, newlines kept, so offsets still give line numbers."""
    return re.sub(r"/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m[0]), text, flags=re.S)


def line_at(text, pos):
    return text.count("\n", 0, pos) + 1


def c_enum(path, name):
    """`enum name { A = 1, B = 2, ... }` -> [(A, 1, line)]; aliases (`X = A`) dropped."""
    text = blank_comments(path.read_text())
    m = re.search(r"\benum\s+" + name + r"\s*\{(.*?)\}", text, re.S)
    if not m:
        die(f"{path.name}: no enum {name}")
    out = []
    for e in re.finditer(r"([A-Z_][A-Z0-9_]*)\s*=\s*(-?\d+)", m[1]):
        out.append((e[1], int(e[2]), line_at(text, m.start(1) + e.start())))
    return out


def c_mask(expr, known, where):
    """A `#define` mask expression of hex literals, known names, `|` and parens."""
    total = 0
    for tok in re.findall(r"0x[0-9a-fA-F]+L?|\w+|\S", expr):
        if tok in "()|":
            continue
        if re.fullmatch(r"0x[0-9a-fA-F]+L?", tok):
            total |= int(tok.rstrip("L"), 16)
        elif tok in known:
            total |= known[tok]
        else:
            die(f"{where}: cannot evaluate {expr!r}")
    return total


def properties():
    """C `enum prop_types` (include/prop.h) with `propertynames[]` (src/timeout.c)."""
    props = c_enum(INC / "prop.h", "prop_types")
    if [v for _, v, _ in props] != list(range(1, len(props) + 1)):
        die("prop.h: prop_types is not 1..LAST_PROP")
    path = C / "src" / "timeout.c"
    text = blank_comments(path.read_text())
    body = re.search(r"propertynames\[\]\s*=\s*\{(.*?)\};", text, re.S)
    names = {}
    for m in re.finditer(r'\{\s*(\w+)\s*,\s*"([^"]*)"\s*\}', body[1]):
        if m[1] in names:
            die(f"timeout.c:{line_at(text, body.start(1) + m.start())}: {m[1]} named twice")
        names[m[1]] = (m[2], line_at(text, body.start(1) + m.start()))
    out = []
    for c, v, line in props:
        if c not in names:
            die(f"prop.h:{line}: {c} has no propertynames[] entry")
        out.append({"id": c, "value": v, "name": names[c][0],
                    "src": f"include/prop.h:{line}", "name_src": f"src/timeout.c:{names[c][1]}"})
    if len(names) != len(props):
        die(f"timeout.c: propertynames[] names {set(names) - {c for c, _, _ in props}}")
    return out


MASK_DEFS = re.compile(r"^#define\s+(W_\w+|TIMEOUT|FROM\w+|INTRINSIC|I_SPECIAL)\s+(.+?)\s*(?:/\*.*)?$", re.M)


def masks():
    """C `W_*` worn masks and the `intrinsic` bits of `struct prop` (include/prop.h)."""
    text = (INC / "prop.h").read_text()
    known, out = {}, []
    for m in MASK_DEFS.finditer(text):
        w = f"prop.h:{line_at(text, m.start())} {m[1]}"
        known[m[1]] = c_mask(m[2], known, w)
        out.append({"id": m[1], "value": known[m[1]], "kind": "worn" if m[1].startswith("W_") else "intrinsic",
                    "src": f"include/prop.h:{line_at(text, m.start())}"})
    if known.get("W_RINGL") != 0x20000 or known.get("W_ARMOR") != 0x7F or "FROMOUTSIDE" not in known:
        die("prop.h: unexpected W_* masks")
    return out


def skills():
    """C `enum p_skills` and `enum skill_levels` (include/skills.h), with the
    `P_*` aliases and `P_SKILL_LIMIT`."""
    path = INC / "skills.h"
    sk = c_enum(path, "p_skills")
    levels = c_enum(path, "skill_levels")
    num = dict((c, v) for c, v, _ in sk)
    if num.pop("P_NONE", None) != 0 or num.pop("P_NUM_SKILLS", None) != len(num) + 1:
        die("skills.h: p_skills is not P_NONE, 1..P_NUM_SKILLS-1, P_NUM_SKILLS")
    out = [{"id": c[2:], "value": v, "src": f"include/skills.h:{line}"}
           for c, v, line in sk if c in num]
    lv = [{"id": c[2:], "value": v, "src": f"include/skills.h:{line}"} for c, v, line in levels]
    text = path.read_text()
    alias = []
    for m in re.finditer(r"^#define\s+(P_\w+)\s+(P_\w+|\d+)\s*(?:/\*.*)?$", text, re.M):
        target = {"target": m[2][2:]} if m[2].startswith("P_") else {"value": int(m[2])}
        if "target" in target and m[2] not in num:
            die(f"skills.h:{line_at(text, m.start())}: {m[2]} is not a skill")
        alias.append({"id": m[1][2:], **target, "src": f"include/skills.h:{line_at(text, m.start())}"})
    return out, lv, alias


def skill_names(sk, objs):
    """C `P_NAME` (src/weapon.c): each skill's name from `skill_names_indices[]`,
    an object's name or `odd_skill_names[]`; bare hands from `barehands_or_martial[]`."""
    path = C / "src" / "weapon.c"
    text = blank_comments(path.read_text())
    pn = {m[1]: int(m[2]) for m in re.finditer(r"^#define\s+(PN_\w+)\s+\((-\d+)\)", text, re.M)}
    strings = lambda decl: re.findall(r'"([^"]*)"', re.search(decl + r"\[\]\s*=\s*\{(.*?)\};", text, re.S)[1])
    odd, bare = strings("odd_skill_names"), strings("barehands_or_martial")
    m = re.search(r"skill_names_indices\[P_NUM_SKILLS\]\s*=\s*\{(.*?)\};", text, re.S)
    line = line_at(text, m.start())
    idx = [x.strip() for x in m[1].split(",") if x.strip()]
    names = {o["id"]: o["name"] for o in objs if "name" in o}
    if len(idx) != len(sk) + 1 or len(bare) != 2:
        die(f"weapon.c:{line}: skill_names_indices[] has {len(idx)} entries for {len(sk) + 1} skills")
    for s, x in zip(sk, idx[1:]):
        if s["id"] == "BARE_HANDED_COMBAT":
            s["name"], s["martial_name"] = bare
        elif x in pn:
            s["name"] = odd[-pn[x]]
        elif x in names:
            s["name"] = names[x]
        else:
            die(f"weapon.c:{line}: skill_names_indices {x}")
        s["name_src"] = f"src/weapon.c:{line}"


def role_names(roles):
    """C `PM_<role>` -> the role's C name (`roles[].name.m`)."""
    return {"PM_" + r["monster"]: r["name"] for r in roles}


def role_skills(roles, sk, levels, alias):
    """Every role's `Skill_*[]` maximums (src/u_init.c), by `skills_for_role`;
    an alias (`P_MARTIAL_ARTS`) is resolved to its skill."""
    path = C / "src" / "u_init.c"
    text = blank_comments(path.read_text())
    skill_ids, level_ids = {s["id"] for s in sk}, {lv["id"] for lv in levels}
    to_skill = {a["id"]: a["target"] for a in alias if "target" in a}
    tables = {}
    for m in re.finditer(r"static const struct def_skill (Skill_\w+)\[\]\s*=\s*\{(.*?)\};", text, re.S):
        rows = []
        for e in re.finditer(r"\{\s*(\w+)\s*,\s*(\w+)\s*\}", m[2]):
            if e[1] == "P_NONE":
                break
            skill = to_skill.get(e[1][2:], e[1][2:])
            if skill not in skill_ids or e[2][2:] not in level_ids:
                die(f"u_init.c:{line_at(text, m.start(2) + e.start())}: {e[1]} {e[2]}")
            rows.append({"skill": skill, "max": e[2][2:]})
        tables[m[1]] = (rows, line_at(text, m.start()))
    names = role_names(roles)
    out = []
    for m in re.finditer(r"case (PM_\w+):\s*skills = (Skill_\w+);", text):
        if m[1] not in names or m[2] not in tables:
            die(f"u_init.c:{line_at(text, m.start())}: skills_for_role {m[1]} {m[2]}")
        rows, line = tables[m[2]]
        out.append({"id": names[m[1]], "table": m[2], "skills": rows, "src": f"src/u_init.c:{line}"})
    if len(out) != len(roles):
        die(f"u_init.c: skills_for_role covers {len(out)} of {len(roles)} roles")
    return out


KIT_MACROS = ("UNDEF_TYP", "UNDEF_SPE", "UNDEF_BLESS")


def kit_macros(text):
    out = {}
    for name in KIT_MACROS:
        m = re.search(r"^#define\s+" + name + r"\s+(\S+)", text, re.M)
        v = m[1]
        out[name] = char_code(v, f"u_init.c {name}") if v.startswith("'") else int(v)
    return out


def kit_entry(fields, undef, objs, where):
    """One C `struct trobj` (u_init.c:8-15): type, spe, class, quantity range, bless."""
    otyp, spe, cls, qmin, qmax, bless = (f.strip() for f in fields)
    rec = {}
    if otyp not in ("UNDEF_TYP", str(undef["UNDEF_TYP"])):
        if otyp not in objs:
            die(f"{where}: unknown object {otyp}")
        rec["otyp"] = otyp
    rec["spe"] = "UNDEF_SPE" if spe == "UNDEF_SPE" else int(spe)
    rec["class"] = sym([(1, cls)], where, "", "_CLASS")
    rec["quan_min"], rec["quan_max"] = int(qmin), int(qmax)
    rec["bless"] = "UNDEF_BLESS" if bless == "UNDEF_BLESS" else int(bless)
    return rec


def kits(roles, races, objs):
    """C `trobj` kits (src/u_init.c): each role's (by `u_init_role`), the optional
    extras, the Monk's spellbook choice, the elven instruments and `inv_subs[]`."""
    path = C / "src" / "u_init.c"
    raw = path.read_text()
    text = blank_comments(raw)
    undef = kit_macros(raw)
    obj_ids = {o["id"] for o in objs}
    extras_at = raw.index("Optional extra inventory items")
    kit_list, by_name = [], {}
    for m in re.finditer(r"static const struct trobj (\w+)\[\]\s*=\s*\{(.*?)\};", text, re.S):
        line = line_at(text, m.start())
        items = []
        for e in re.finditer(r"\{([^{}]*)\}", m[2]):
            fields = e[1].split(",")
            if len(fields) != 6:
                die(f"u_init.c:{line}: {m[1]} entry {e[1]!r}")
            if all(f.strip() == "0" for f in fields):
                break
            items.append(kit_entry(fields, undef, obj_ids, f"u_init.c:{line} {m[1]}"))
        rec = {"id": m[1], "extra": m.start() > extras_at, "items": items, "src": f"src/u_init.c:{line}"}
        kit_list.append(rec)
        by_name[m[1]] = rec
    names = role_names(roles)
    body = re.search(r"\nu_init_role\(void\)\n\{(.*?)\n\}\n", text, re.S)
    for case in re.finditer(r"case (PM_\w+):(.*?)(?=case PM_|\Z)", body[1], re.S):
        role_kits = [k for k in re.findall(r"ini_inv\((\w+)\)", case[2]) if not by_name[k]["extra"]]
        if case[1] not in names or not role_kits:
            die(f"u_init.c: u_init_role {case[1]} has no kit")
        for i, k in enumerate(role_kits):
            by_name[k]["role"], by_name[k]["choice"] = names[case[1]], i
    if sum(1 for k in kit_list if "role" in k) != sum(1 for k in kit_list if not k["extra"]):
        die("u_init.c: a role kit no role uses")
    choices = []
    m = re.search(r"static const struct trobj \*M_spell\[\]\s*=\s*\{(.*?)\};", text, re.S)
    choices.append({"id": "M_spell", "kits": [k.strip() for k in m[1].split(",") if k.strip()],
                    "src": f"src/u_init.c:{line_at(text, m.start())}"})
    m = re.search(r"static const int trotyp\[\]\s*=\s*\{(.*?)\};", text, re.S)
    instruments = [k.strip() for k in m[1].split(",") if k.strip()]
    if any(k not in obj_ids for k in instruments) or any(k not in by_name for k in choices[0]["kits"]):
        die("u_init.c: unknown object or kit in M_spell[] / trotyp[]")
    choices.append({"id": "trotyp", "objects": instruments, "src": f"src/u_init.c:{line_at(text, m.start())}"})
    race_of = {"PM_" + r["monster"]: r["noun"] for r in races}
    subs = []
    m = re.search(r"inv_subs\[\]\s*=\s*\{(.*?)\};", text, re.S)
    for e in re.finditer(r"\{\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)\s*\}", m[1]):
        line = line_at(text, m.start(1) + e.start())
        if e[1] == "NON_PM":
            break
        if e[1] not in race_of or e[2] not in obj_ids or e[3] not in obj_ids:
            die(f"u_init.c:{line}: inv_subs {e[0]}")
        subs.append({"race": race_of[e[1]], "item": e[2], "subs": e[3], "src": f"src/u_init.c:{line}"})
    macros = [{"id": k, "value": v} for k, v in undef.items()]
    return kit_list, choices, subs, macros


# ----------------------------------------------------------------- commands

def char_code(lit, where):
    """A C char literal ('a', '\\\\', '\\177', '\\0') -> its byte."""
    s = bytes(lit[1:-1], "utf-8").decode("unicode_escape")
    if len(s) != 1:
        die(f"{where}: bad char literal {lit}")
    return ord(s)


def class_syms():
    """`X_SYM` -> its default char, from the OBJCLASS rows of defsym.h."""
    text = (INC / "defsym.h").read_text()
    syms = {m[2] + "_SYM": m[1] for m in re.finditer(r"OBJCLASS\(\s*\d+,\s*'(.)',\s*(\w+)", text)}
    syms.update({m[2]: m[1] for m in re.finditer(r"OBJCLASS2\(\s*\d+,\s*'(.)',\s*\w+,\s*(\w+)", text)})
    return syms


def key_code(toks, where, syms):
    """C key: 'c', C('c') (c & 0x1f), M('c') (c | 0x80) or X_SYM -> its byte (0: none)."""
    t = [x for x in toks if x not in ("(", ")")]
    if len(t) == 2 and t[0] in ("C", "M") and t[1].startswith("'"):
        c = char_code(t[1], where)
        return c & 0x1F if t[0] == "C" else c | 0x80
    if len(t) == 1 and t[0].startswith("'"):
        return char_code(t[0], where)
    if len(t) == 1 and t[0] in syms:
        return ord(syms[t[0]])
    die(f"{where}: cannot read key {toks}")


def c_string(toks, where):
    t = [x for x in toks if x not in ("(", ")")]
    return None if t in (["NULL"], ["char", "*", "0"]) else scalar(toks, where)


def ext_commands():
    """C `extcmdlist[]` (src/cmd.c): every command's key, name and description."""
    path = C / "src" / "cmd.c"
    body, line = c_array(path, "extcmdlist[] =")
    lines = path.read_text().splitlines()
    syms = class_syms()
    (tree,) = parse_records(cpp("@@ CMDS " + body), "CMDS")
    out, keys = [], set()
    for r in tree:
        if len(r) != 6:
            continue  # trailing comma
        w = f"cmd.c extcmdlist[{len(out)}]"
        name = c_string(r[1], w)
        if name is None:
            continue  # sentinel
        key = key_code(r[0], w, syms)
        if key and key in keys:
            die(f"{w}: key {key:#x} bound twice")
        keys.add(key)
        src = next(n for n in range(line, len(lines) + 1) if f'"{name}"' in lines[n - 1])
        out.append({"name": name, "key": key or None, "description": c_string(r[2], w),
                    "src": f"src/cmd.c:{src}"})
    return out


def direction_keys():
    """C `sdir` (cmd.c reset_commands, number_pad off) in `enum movementdirs` order."""
    text = (C / "src" / "cmd.c").read_text()
    m = re.search(r'static const char sdir\[\] = "([^"]*)"', text)
    line = text.count("\n", 0, m.start()) + 1
    body = re.search(r"enum movementdirs \{(.*?)\}", (INC / "hack.h").read_text(), re.S)[1]
    dirs = [d[4:].lower() for d in re.findall(r"\b(DIR_\w+)", body) if d != "DIR_ERR"]
    if len(dirs) != len(m[1]):
        die(f"sdir has {len(m[1])} keys for {len(dirs)} directions")
    out = [{"key": k, "dir": d, "src": f"src/cmd.c:{line}"} for k, d in zip(m[1], dirs)]
    # C `spkeys[NHKF_GETDIR_SELF]`, `[NHKF_GETDIR_SELF2]`: getdir's keys for the hero's own spot
    for s in re.finditer(r"\{ NHKF_GETDIR_SELF2?,\s*'(.)',", text):
        out.append({"key": s[1], "dir": "self", "src": f"src/cmd.c:{text.count(chr(10), 0, s.start()) + 1}"})
    if [d["key"] for d in out if d["dir"] == "self"] != [".", "s"]:
        die("cmd.c: NHKF_GETDIR_SELF keys are not '.' and 's'")
    return out


# ------------------------------------------------------------------ symbols

def macro_params(text, macro):
    """The parameter names of `macro`, from its #defines in defsym.h (all must agree)."""
    found = {tuple(p.strip() for p in m[1].split(","))
             for m in re.finditer(rf"#\s*define\s+{macro}\(([^)]*)\)", text)}
    if len(found) != 1:
        die(f"defsym.h: {macro} has parameter lists {sorted(found)}")
    return list(found.pop())


def defsym_calls(*macros):
    """Every call of `macros` in defsym.h, in source order, as {parameter: tokens}.

    Read by macro call through `cc -E`, not by line: some calls span two lines.
    The parameter names (and so the argument order) are the ones defsym.h's own
    #defines of each macro give.
    """
    text = (INC / "defsym.h").read_text()
    params = {m: macro_params(text, m) for m in macros}
    lines = text.replace("\\\n", " ").splitlines()
    calls = "\n".join(line for line in lines if not line.lstrip().startswith("#"))
    defs = "".join(f"#define {m}({', '.join(p)}) @@ CALL {{ {m}, {', '.join(p)} }}\n"
                   for m, p in params.items())
    where = {}
    for n, line in enumerate(text.splitlines(), 1):
        m = re.match(rf"\s*({'|'.join(macros)})\(.*?\b(S_\w+)", line)
        if m:
            where.setdefault(m[2], n)
    out = []
    for r in parse_records(cpp(defs + calls), "CALL"):
        (macro,), *args = r
        call = dict(zip(params[macro], args))
        if call["sym"][0] not in where:
            die(f"defsym.h: no source line for {call['sym'][0]}")
        call["src"] = f"include/defsym.h:{where[call['sym'][0]]}"
        out.append(call)
    return out


def indexed(calls, first, what):
    """Check the C `idx` arguments run first, first+1, ... in source order."""
    idx = [num(scalar(c["idx"], what), what) for c in calls]
    if idx != list(range(first, first + len(idx))):
        die(f"defsym.h: {what} indices are not {first}.. in order: {idx}")
    return calls


def rogue_class_syms():
    """C `def_r_oc_syms[]` (drawing.c): the Rogue level's object symbols by class, row 0 first."""
    m = re.search(r"def_r_oc_syms\[MAXOCLASSES\]\s*=\s*\{(.*?)\};", (C / "src" / "drawing.c").read_text(), re.S)
    if not m:
        die("drawing.c: no def_r_oc_syms")
    syms = class_syms()
    items = re.findall(r"'(?:\\.|[^'])+'|\w+", re.sub(r"/\*.*?\*/", "", m[1], flags=re.S))
    return [chr(char_code(x, "drawing.c")) if x.startswith("'") else syms[x] for x in items]


def rogue_map_syms():
    """C `init_rogue_symbols` (symbols.c): the map symbols the Rogue level changes."""
    body = re.search(r"^init_rogue_symbols\(void\)\n\{(.*?)^\}", (C / "src" / "symbols.c").read_text(), re.M | re.S)
    if not body:
        die("symbols.c: no init_rogue_symbols")
    out = {}
    for m in re.finditer(r"((?:gr\.rogue_syms\[S_\w+\]\s*=\s*)+)('.')\s*;", body[1]):
        for name in re.findall(r"\[(S_\w+)\]", m[1]):
            out[name] = chr(char_code(m[2], "symbols.c"))
    if not out:
        die("symbols.c: init_rogue_symbols changes no map symbol")
    return out


def altar_colors():
    """C `enum altar_colors` (display.h) without USE_GENERAL_ALTAR_COLORS, which nothing defines."""
    text = (INC / "display.h").read_text()
    body = re.search(r"enum altar_colors \{(.*?)\};", text, re.S)
    if not body:
        die("display.h: no enum altar_colors")
    plain = re.sub(r"#if defined\(USE_GENERAL_ALTAR_COLORS\).*?#else", "", body[1], flags=re.S)
    return [{"id": m[1], "color": m[2].removeprefix("CLR_").lower(), "src": "include/display.h"}
            for m in re.finditer(r"altar_color_(\w+)\s*=\s*(CLR_\w+)", plain)]


def object_classes():
    """C `def_oc_syms[]` (drawing.c): OBJCLASS rows of defsym.h; row 0 is a placeholder."""
    out = []
    rogue = rogue_class_syms()
    for c in indexed(defsym_calls("OBJCLASS", "OBJCLASS2"), 1, "OBJCLASS"):
        w = c["src"]
        rec = {"id": c["basename"][0].lower(), "symbol": chr(char_code(c["ch"][0], w)),
               "name": scalar(c["name"], w), "explanation": scalar(c["explain"], w),
               "rogue_symbol": rogue[len(out) + 1], "src": w}
        if OBJ_GLYPH.get(rec["id"]) != rec["symbol"]:
            die(f"{w}: {rec['id']} symbol disagrees with the OBJCLASS line scan")
        out.append(rec)
    return out


def monster_classes():
    """C `def_monsyms[]` (drawing.c): MONSYM rows of defsym.h; row 0 is a placeholder."""
    out = []
    for c in indexed(defsym_calls("MONSYM"), 1, "MONSYM"):
        w = c["src"]
        out.append({"id": c["basename"][0].lower(), "symbol": chr(char_code(c["ch"][0], w)),
                    "explanation": scalar(c["desc"], w), "src": w})
    return out


def map_symbols():
    """C `defsyms[]` (drawing.c): PCHAR and PCHAR2 rows of defsym.h, by `S_` index."""
    out = []
    rogue = rogue_map_syms()
    for c in indexed(defsym_calls("PCHAR", "PCHAR2"), 0, "PCHAR"):
        w = c["src"]
        out.append({"id": c["sym"][0], "symbol": chr(char_code(c["ch"][0], w)),
                    "explanation": scalar(c["desc"], w), "color": color(scalar(c["clr"], w), w),
                    "src": w})
        if c["sym"][0] in rogue:
            out[-1]["rogue_symbol"] = rogue[c["sym"][0]]
    return out


def colors():
    """C colour indices (include/color.h): `CLR_*` below `CLR_MAX`, and `NO_COLOR`."""
    text = (INC / "color.h").read_text()
    out = []
    for n, line in enumerate(text.splitlines(), 1):
        m = re.match(r"#define\s+(CLR_\w+|NO_COLOR)\s+(\d+)", line)
        if m and m[1] != "CLR_MAX":
            out.append({"id": m[1].removeprefix("CLR_").lower(), "index": int(m[2]),
                        "src": f"include/color.h:{n}"})
    if sorted(c["index"] for c in out) != list(range(VALUES["CLR_MAX"])):
        die(f"color.h: colours are not 0..CLR_MAX: {out}")
    return out


# --------------------------------------------------------------------- TOML

def toml_val(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str):
        return '"' + v.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{k} = {toml_val(x)}" for k, x in v.items() if x is not None) + " }"
    if isinstance(v, list):
        if v and isinstance(v[0], dict):
            return "[\n" + "".join("  { " + ", ".join(f"{k} = {toml_val(x)}" for k, x in d.items()) + " },\n" for d in v) + "]"
        return "[" + ", ".join(toml_val(x) for x in v) + "]"
    raise TypeError(v)


def to_toml(table, records, header):
    out = [f"# {header}", f"# GENERATED by scripts/extract/c_tables.py from NetHack/NetHack tag {C_TAG}.",
           "# Do not edit by hand: change the extractor or override in a rule pack.", ""]
    for r in records:
        out.append(f"[[{table}]]")
        for k, v in r.items():
            if v is None or v == []:
                continue
            out.append(f"{k} = {toml_val(v)}")
        out.append("")
    return "\n".join(out)


def to_toml_tables(header, *tables):
    """Several `[[table]]` arrays in one file, under one header."""
    first, *rest = tables
    return to_toml(*first, header) + "".join(
        "\n" + to_toml(table, records, header).split("\n", 4)[4] for table, records in rest)


def check_unique(records, what):
    seen = set()
    for r in records:
        if r["id"] in seen:
            die(f"duplicate {what} id {r['id']}")
        seen.add(r["id"])


# ------------------------------------------------ M5a: species data, tables and circles

def c_define(name, *paths):
    """The integer value of `#define name expr` (one line), where expr is literals, `+ - * /`, parens
    and other such defines of `paths`, the first path that defines it first."""
    for p in paths:
        m = re.search(rf"^#\s*define\s+{name}\s+(.+?)\s*(?:/\*.*)?$", p.read_text(), re.M)
        if m:
            expr = re.sub(r"[A-Za-z_]\w*", lambda t: str(c_define(t[0], *paths)), m[1])
            if not re.fullmatch(r"[\d\s()+*/-]+", expr):
                die(f"{p.name}: #define {name} is not integer arithmetic: {m[1]}")
            return int(eval(expr.replace("/", "//"), {"__builtins__": {}}))
    die(f"no #define {name} in {[p.name for p in paths]}")


def monster_flag_bits():
    """`M1_*`, `M2_*`, `M3_*`, `MR_*` and `MR2_*` of include/monflag.h with their bits, in file order.

    `MR2_*` go to group `mr` too (they share `mresists`' word); `c` is the full C name."""
    path = INC / "monflag.h"
    text = blank_comments(path.read_text())
    out, seen = [], {}
    for m in re.finditer(r"^#\s*define\s+(M[123]|MR2?)_(\w+)\s+(0x[0-9a-fA-F]+)[UL]*\s*$", text, re.M):
        group, name, bit = m[1].lower().rstrip("2") if m[1] == "MR2" else m[1].lower(), m[2].lower(), int(m[3], 16)
        if (group, name) in seen:  # M1_METALLIVORE and M2_MAGIC: one value in two `#if` branches
            if seen[group, name] != bit:
                die(f"monflag.h: {group}_{name} has two values")
            continue
        seen[group, name] = bit
        out.append({"group": group, "name": name, "c": f"{m[1]}_{m[2]}", "bit": bit, "src": f"include/monflag.h:{line_at(text, m.start())}"})
    for g in ("m1", "m2", "m3", "mr"):
        if not any(r["group"] == g for r in out):
            die(f"monflag.h: no {g} flags")
    return out


def mondata_macros():
    """The function-like macros of include/mondata.h: name, parameters and body (comments dropped)."""
    text = blank_comments((INC / "mondata.h").read_text())
    lines = text.split("\n")
    out, i = [], 0
    while i < len(lines):
        m = re.match(r"#\s*define\s+(\w+)\(([^)]*)\)\s*(.*)$", lines[i])
        if m:
            start, body = i + 1, m[3]
            while body.rstrip().endswith("\\"):
                i += 1
                body = body.rstrip()[:-1] + " " + lines[i]
            out.append({"name": m[1], "params": [p.strip() for p in m[2].split(",")],
                        "body": " ".join(body.split()), "src": f"include/mondata.h:{start}"})
        i += 1
    if len(out) < 100:
        die(f"mondata.h: only {len(out)} macros")
    return out


def shop_goods(cells, where):
    """One `{ iprob, itype }` of a shop: a class, a pseudo-class, or `-OBJECT`."""
    prob, itype = num(scalar(cells[0], where), where), [t for t in cells[1] if t not in ("(", ")")]
    if itype == ["0"]:
        return None
    if itype[0] == "-":
        return {"prob": prob, "obj": itype[1]}
    name = c_ident(itype, where)
    if name == "RANDOM_CLASS":
        return {"prob": prob, "class": "random"}
    if name == "VEGETARIAN_CLASS":
        return {"prob": prob, "class": "vegetarian"}
    return {"prob": prob, "class": class_name(name, where)}


def class_name(name, where):
    if not name.endswith("_CLASS") or name not in NAMES:
        die(f"{where}: unknown class {name}")
    return name[:-6].lower()


def shop_types(oid):
    """C `shtypes[]` (shknam.c:209): shop name, annotation, class, share and goods, without the sentinel."""
    path = C / "src" / "shknam.c"
    if not re.search(r"^#define VEGETARIAN_CLASS \(MAXOCLASSES \+ 1\)", path.read_text(), re.M):
        die("shknam.c: VEGETARIAN_CLASS changed")
    rows, line = c_rows(path, "const struct shclass shtypes[] =")
    where = f"src/shknam.c:{line} shtypes[]"
    out = []
    for r in rows:
        if len(r) != 7:
            die(f"{where}: row of {len(r)} cells")
        name = c_str(r[0], where)
        if name is None:  # the sentinel row
            break
        note = None if r[1] == ["NULL"] else c_str(r[1], where)
        goods = [shop_goods(g, where) for g in r[5]]
        goods = [g for g in goods if g]
        if any(g.get("obj") and g["obj"] not in oid for g in goods):
            die(f"{where}: unknown object in {name}")
        sym = c_ident(r[2], where)
        out.append({"name": name, "annotation": note,
                    "class": "random" if sym == "RANDOM_CLASS" else class_name(sym, where),
                    "share": num(scalar(r[3], where), where), "goods": goods, "src": f"src/shknam.c:{line}"})
    if sum(s["share"] for s in out) != 100:
        die(f"{where}: shares do not add up to 100")
    return out


def quick_mimics(oid, pms, mapids):
    """C `qm[]` (dogmove.c:1429): what a pet that ate a mimic may look like. `species` or `class` names the pets
    of a row; the last row has neither and fits any."""
    rows = table_rows(C / "src" / "dogmove.c", "} qm[] =", ["pm", "mlet", "shape", "ap"], ["obj"] * 4, terminator=False)
    known = {"M_AP_MONSTER": ("monster", {"PM_" + p for p in pms}), "M_AP_OBJECT": ("object", oid),
             "M_AP_FURNITURE": ("furniture", mapids)}
    out = []
    for r in rows:
        pm, mlet, shape, ap, where = r["pm"], r["mlet"], r["shape"], r["ap"], r["src"]
        if pm != "0" and pm[3:] not in pms or mlet != "0" and mlet not in MONSYM or pm != "0" != mlet:
            die(f"{where}: unsupported pets {pm}, {mlet}")
        if ap not in known or shape not in known[ap][1]:
            die(f"{where}: unsupported shape {shape}, {ap}")
        row = {"species": pm[3:]} if pm != "0" else {"class": MONSYM[mlet][1]} if mlet != "0" else {}
        out.append({**row, "as": known[ap][0], "shape": shape.removeprefix("PM_"), "src": where})
    if any("species" not in r and "class" not in r for r in out[:-1]) or "species" in out[-1] or "class" in out[-1]:
        die("dogmove.c: the row for any pet is not the last of qm[]")
    return out


def monster_tables(objs, maps, mons):
    """The weapon, mimic, ghost and shop tables of M5a (weapon.c, makemon.c, do_name.c, shknam.c, dogmove.c)."""
    src, oid = C / "src", {o["id"] for o in objs}

    def objs_of(path, decl):
        rows = table_rows(path, decl, ["obj"], ["obj"], terminator=False)
        for r in rows:
            if r["obj"] not in oid:
                die(f"{r['src']}: unknown object {r['obj']}")
        return rows

    hack = INC / "hack.h"
    aklys = c_define("AKLYS_LIM", src / "weapon.c", hack)
    arwep, (rows, line) = [], c_rows(src / "weapon.c", "arwep[] =")
    where = f"src/weapon.c:{line} arwep[]"
    for row in rows:
        otyp, rng, tethered = (c_ident(row[0], where),
                               [t for t in row[1] if t not in ("(", ")")], num(scalar(row[2], where), where))
        if otyp not in oid or rng != ["AKLYS_LIM", "*", "AKLYS_LIM"]:
            die(f"{where}: unsupported row {row}")
        arwep.append({"obj": otyp, "range": aklys * aklys, "tethered": tethered, "src": f"src/weapon.c:{line}"})
    mapids = {m["id"] for m in maps}
    syms = table_rows(src / "makemon.c", "char syms[]", ["value"], ["obj"], terminator=False)
    for r in syms:
        v = r["value"]
        if v not in ("MAXOCLASSES", "S_MIMIC_DEF"):
            class_name(v, r["src"])
    furn = table_rows(src / "makemon.c", "int furnsyms[]", ["value"], ["obj"], terminator=False)
    for r in furn:
        if r["value"] not in mapids:
            die(f"{r['src']}: unknown map symbol {r['value']}")
    nasties = table_rows(src / "wizard.c", "int nasties[]", ["pm"], ["obj"], terminator=False)
    for r in nasties:
        if not r["pm"].startswith("PM_") or r["pm"][3:] not in {m["id"] for m in mons}:
            die(f"{r['src']}: unknown monster {r['pm']}")
        r["pm"] = r["pm"][3:]
    return {
        "nasties": nasties,
        "rwep": objs_of(src / "weapon.c", "int rwep[]"),
        "pwep": objs_of(src / "weapon.c", "int pwep[]"),
        "arwep": arwep,
        "hwep": objs_of(src / "weapon.c", "short hwep[]"),
        "mimic_syms": syms,
        "furnsyms": furn,
        "ghostnames": table_rows(src / "do_name.c", "*const ghostnames[]", ["value"], ["str"], terminator=False),
        "shtype": shop_types(oid),
        "quick_mimic": quick_mimics(oid, {m["id"] for m in mons}, mapids),
    }


def attack_tables(mons):
    """The tables of the monsters' attacks of M5b (mcastu.c, minion.c, wizard.c, mthrowu.c, zap.c, explode.c)."""
    src, mid = C / "src", {m["id"] for m in mons}
    head = (INC / "mcastu.h").read_text()
    mcf = [{"name": m[1], "value": int(m[2], 16)}
           for m in re.finditer(r"^#define\s+(MCF_\w+)\s+(0x[0-9a-fA-F]+)", head, re.M)]
    bits = {m["name"]: m["value"] for m in mcf}
    spells = []
    for m in re.finditer(r"^MONSPELL\((\w+),\s*(\d+),\s*([^)]*)\)", head, re.M):
        flags = 0
        for f in m[3].split("|"):
            flags |= bits[f.strip()]
        spells.append({"name": m[1], "level": int(m[2]), "flags": flags, "src": f"include/mcastu.h:{line_at(head, m.start())}"})
    names = {s["name"] for s in spells}

    def spell_list(decl):
        rows = table_rows(src / "mcastu.c", decl, ["spell"], ["obj"], terminator=False)
        for r in rows:
            if not r["spell"].startswith("MCAST_") or r["spell"][6:] not in names:
                die(f"{r['src']}: unknown spell {r['spell']}")
            r["spell"] = r["spell"][6:]
        return rows

    elementals = table_rows(src / "minion.c", "elementals[4]", ["pm"], ["obj"], terminator=False)
    for r in elementals:
        if r["pm"][3:] not in mid:
            die(f"{r['src']}: unknown monster {r['pm']}")
        r["pm"] = r["pm"][3:]
    strs = lambda f, d: table_rows(src / f, d, ["value"], ["str"], terminator=False)
    destroy = table_rows(src / "zap.c", "destroy_strings[][3]", ["one", "plural", "killer"], ["str"] * 3, terminator=False)
    rows, line = c_rows(src / "explode.c", "int explosion[3][3]")
    expl_map = [{"row": i, "col": j, "value": c_ident(cell, "explode.c explosion[][]"), "src": f"src/explode.c:{line}"}
                for i, row in enumerate(rows) for j, cell in enumerate(row)]
    zap = (src / "zap.c").read_text()
    zt = [{"name": m[1], "ad": m[2], "value": c_define(m[2], INC / "monattk.h") - 1, "src": f"src/zap.c:{line_at(zap, m.start())}"}
          for m in re.finditer(r"^#define (ZT_(?!WAND|SPELL|BREATH)\w+) \((AD_\w+) - 1\)", zap, re.M)]
    expl = [{"name": n, "value": v, "src": f"include/display.h:{ln}"} for n, v, ln in c_enum(INC / "display.h", "explosion_types")]
    worm = [{"name": "MAX_NUM_WORMS", "value": c_define("MAX_NUM_WORMS", INC / "monst.h"), "src": "include/monst.h:160"}]
    return {
        "mcf": mcf, "mcast_data": spells,
        "mon_cleric_spells": spell_list("mon_cleric_spells[]"), "mon_wizard_spells": spell_list("mon_wizard_spells[]"),
        "elementals": elementals,
        "random_insult": strs("wizard.c", "random_insult[]"), "random_malediction": strs("wizard.c", "random_malediction[]"),
        "hallublasts": strs("mthrowu.c", "hallublasts[]"), "flash_types": strs("zap.c", "flash_types[]"),
        "destroy_strings": destroy, "explosion": expl_map, "zt": zt, "expl": expl, "worm": worm,
    }


def wizard_tables(mons):
    """`wizapp[]` of wizard.c (:52): the forms the Wizard's clone may seem to be, in C's order."""
    mid = {m["id"] for m in mons}
    rows = table_rows(C / "src" / "wizard.c", "wizapp[]", ["pm"], ["obj"], terminator=False)
    for r in rows:
        if r["pm"][3:] not in mid:
            die(f"{r['src']}: unknown monster {r['pm']}")
        r["pm"] = r["pm"][3:]
    return {"wizapp": rows}


def engrave_tables():
    """`rubouts[]` of engrave.c (:66): what a worn character turns into, in C's order."""
    rows = table_rows(C / "src" / "engrave.c", "rubouts[]", ["from", "to"], ["char", "str"], terminator=False)
    if len({r["from"] for r in rows}) != len(rows) or not all(r["to"] for r in rows):
        die("engrave.c: rubouts[] has a character twice, or one with no substitute")
    return {"rubouts": rows}


def quest_texts():
    """`angel_cuss` and `demon_cuss` of the `common` table of dat/quest.lua (cuss, wizard.c:846), in C's order."""
    path = C / "dat" / "quest.lua"
    lines = path.read_text().split("\n")
    start = next((i for i, l in enumerate(lines) if l == "   common = {"), None)
    if start is None:
        die("quest.lua: no common table")
    out = {}
    for name in ("angel_cuss", "demon_cuss"):
        head = next((i for i in range(start, len(lines)) if lines[i] == f"      {name} = {{"), None)
        if head is None:
            die(f"quest.lua: no {name}")
        recs = []
        for i in range(head + 1, len(lines)):
            if lines[i] == "      },":
                break
            m = re.fullmatch(r'         "((?:[^"\\]|\\.)*)",', lines[i])
            if not m:
                die(f"dat/quest.lua:{i + 1}: cannot read {lines[i]!r}")
            text = re.sub(r"\\(.)", lambda e: lua_escape(e[1], i + 1), m[1])
            recs.append({"value": text, "src": f"dat/quest.lua:{i + 1}"})
        else:
            die(f"quest.lua: {name} is not closed")
        out[name] = recs
    return out


def padlines(lines):
    """makedefs' padline: each (text, src) padded with `_` to MD_PAD_RUMORS bytes, its newline the last
    of them. C draws rn2 of the sum of those lengths (get_rnd_line), so the layout is part of the data."""
    pad = re.search(r"#define MD_PAD_RUMORS (\d+)u", (C / "include" / "global.h").read_text())
    if not pad:
        die("global.h: no MD_PAD_RUMORS")
    width = int(pad[1]) - 1
    return [{"value": t + "_" * max(0, width - len(t.encode())), "src": s} for t, s in lines]


def rnd_access_file(name, file):
    """dat/<file> as makedefs writes it (do_rnd_access_file): the default line first, then every line
    that is not a comment or empty. Its grep leaves out what `^?NAME` to `^.` keeps for an option:
    MAIL, the one named, is off in the game of the traces (sys/unix/hints/macOS.500: NOMAIL)."""
    src = (C / "util" / "makedefs.c").read_text().split("\n")
    at = next((i for i, l in enumerate(src) if f"do_rnd_access_file({name}" in l), None)
    if at is None:
        die(f"makedefs.c: no do_rnd_access_file({name}")
    default = next((m for l in src[at:at + 6] if (m := re.fullmatch(r'\s*"([^"]*)",', l))), None)
    if not default:
        die(f"makedefs.c: no default line of {name}")
    lines = [(default[1], "util/makedefs.c:%d" % (src.index(default[0]) + 1))]
    writing = True
    for i, line in enumerate((C / "dat" / file).read_text().split("\n")):
        if line.startswith("^"):
            if line not in ("^?MAIL", "^."):
                die(f"{file}:{i + 1}: {line!r} of makedefs' grep is not known")
            writing = line == "^."
        elif writing and line and not line.startswith("#"):
            lines.append((line, f"dat/{file}:{i + 1}"))
    return padlines(lines)


def epitaphs():
    return {"epitaphs": rnd_access_file("EPITAPHFILE", "epitaph.txt")}


def rumors():
    """The two halves of the rumors file (read_rumors_file: every line, comments too), and the random
    engravings."""
    half = {}
    for table, file in (("true_rumors", "rumors.tru"), ("false_rumors", "rumors.fal")):
        text = (C / "dat" / file).read_text().removesuffix("\n").split("\n")
        half[table] = padlines([(line, f"dat/{file}:{i + 1}") for i, line in enumerate(text)])
    return {**half, "engravings": rnd_access_file("ENGRAVEFILE", "engrave.txt")}


# (table, file, C name, declaration line): the shopkeepers' names (shknam.c) and the texts of the
# level's sounds (sounds.c, priest.c). A `static` inside a function is found by its name and line.
SHOP_SOUND_ARRAYS = [
    *[(n, "shknam.c", n.lower(), l) for n, l in [
        ("SHKLIQUORS", 32), ("SHKBOOKS", 47), ("SHKARMORS", 58), ("SHKWANDS", 69), ("SHKRINGS", 80),
        ("SHKFOODS", 92), ("SHKWEAPONS", 105), ("SHKTOOLS", 116), ("SHKLIGHT", 151), ("SHKGENERAL", 162),
        ("SHKHEALTHFOODS", 178)]],
    ("THRONE_MSG", "sounds.c", "throne_msg", 35), ("ZOO_MSG", "sounds.c", "zoo_msg", 120),
    ("TEMPLE_MSG", "sounds.c", "temple_msg", 146), ("ORA_MSG", "sounds.c", "ora_msg", 189),
    ("FOUNTAIN_MSG", "sounds.c", "fountain_msg", 214), ("SINK_MSG", "sounds.c", "sink_msg", 221),
    ("SWAMP_MSG", "sounds.c", "swamp_msg", 231), ("BARRACKS_MSG", "sounds.c", "barracks_msg", 287),
    ("SHOP_MSG", "sounds.c", "shop_msg", 321), ("H_SOUNDS", "sounds.c", "h_sounds", 341),
    ("VAMPMSG", "sounds.c", "vampmsg", 786), ("LAUGH_MSG", "sounds.c", "laugh_msg", 977),
    ("ARREST_MSG", "sounds.c", "arrest_msg", 1134), ("WALLTALK", "sounds.c", "walltalk", 1354),
    ("CRANKY_MSG", "priest.c", "cranky_msg", 585),
]


def shop_tables():
    """The name and sound arrays of SHOP_SOUND_ARRAYS, each read from C by name and line, sentinel dropped."""
    out = {}
    for rust, file, name, line in SHOP_SOUND_ARRAYS:
        rows = table_rows(C / "src" / file, f"const char *const {name}[", ["value"], ["str"], line=line)
        if not rows:
            die(f"{file}:{line}: {name} is empty")
        out[name] = rows
    return out


def lua_escape(ch, line):
    if ch in '"\\\'':
        return ch
    die(f"dat/quest.lua:{line}: unknown Lua escape \\{ch}")


def circles():
    """C `circle_data[]` and `circle_start[]` (vision.c:27, :53): the squares of a circle of sight, by radius."""
    path = C / "src" / "vision.c"
    rows = {}
    for name in ("circle_data", "circle_start"):
        node, line = c_rows(path, f"coordxy {name}[]")
        rows[name] = [{"value": num(scalar(c, f"vision.c:{line}"), f"vision.c:{line}"),
                       "src": f"src/vision.c:{line}"} for c in node]
    radius = c_define("MAX_RADIUS", INC / "vision.h")
    data, start = [r["value"] for r in rows["circle_data"]], [r["value"] for r in rows["circle_start"]]
    if len(start) != radius + 1 or data[-1] != radius + 1:
        die("vision.c: circle tables do not match MAX_RADIUS")
    for rad, first in enumerate(start):  # radius r has r + 1 offsets, and the next circle follows
        end = start[rad + 1] if rad < radius else len(data) - 1
        if end - first != rad + 1:
            die(f"vision.c: circle of radius {rad} has {end - first} offsets")
    return rows


def u_init_files(objs, mons, arts):
    """properties.toml, skills.toml and kits.toml (prop.h, timeout.c, skills.h, u_init.c)."""
    roles, races = roles_races(objs, mons, arts)
    sk, levels, alias = skills()
    skill_names(sk, objs)
    kit_list, choices, subs, macros = kits(roles, races, objs)
    return {
        "properties.toml": to_toml_tables(
            "properties from include/prop.h prop_types and src/timeout.c propertynames[]; W_* and intrinsic masks",
            ("property", properties()), ("mask", masks())),
        "skills.toml": to_toml_tables(
            "skills from include/skills.h; role maximums from src/u_init.c Skill_*[]",
            ("skill", sk), ("skill_level", levels), ("skill_alias", alias),
            ("role_skills", role_skills(roles, sk, levels, alias))),
        "kits.toml": to_toml_tables(
            "starting inventories from src/u_init.c: trobj kits, inv_subs[], M_spell[], trotyp[]",
            ("kit", kit_list), ("kit_choice", choices), ("inv_sub", subs), ("kit_macro", macros)),
    }


def main():
    objs, mons = objects(), monsters()
    arts = artifacts(objs, mons)
    check_unique(arts, "artifact")
    oid, mid = {o["id"] for o in objs}, {m["id"] for m in mons}
    for a in arts:
        if a["base"] not in oid or any(a[k] and a[k] not in mid for k in ("role", "race")):
            die(f"artifact {a['id']} references an unknown object or monster")
    check_unique(objs, "object")
    check_unique(mons, "monster")
    if len(objs) != EXPECT_OBJECTS:
        die(f"{len(objs)} objects, expected {EXPECT_OBJECTS}")
    if len(mons) != EXPECT_MONSTERS:
        die(f"{len(mons)} monsters, expected {EXPECT_MONSTERS}")
    # C keeps objects[] in ascending class order (o_init.c init_objects panics otherwise).
    order = []
    for o in objs:
        if not order or order[-1] != o["class"]:
            if o["class"] in order:
                die(f"object class {o['class']} not contiguous at {o['id']}")
            order.append(o["class"])
    cmds = ext_commands()
    map_syms = map_symbols()
    grammar, tables = m4_tables(objs, mons)
    files = {
        "objects.toml": to_toml("object", objs, f"{len(objs)} object types from include/objects.h"),
        "artifacts.toml": to_toml("artifact", arts, f"{len(arts)} artifacts from include/artilist.h"),
        "class_probs.toml": to_toml("class_probs", class_probs(), "object class probabilities from src/mkobj.c"),
        **dict(zip(("roles.toml", "races.toml"), (to_toml(t, recs, f"{t}s from src/role.c") for t, recs in zip(("role", "race"), roles_races(objs, mons, arts))))),
        "monsters.toml": to_toml("monster", mons, f"{len(mons)} monster species from include/monsters.h"),
        "commands.toml": to_toml("command", cmds, f"{len(cmds)} commands from src/cmd.c extcmdlist[]"),
        "directions.toml": to_toml("direction", direction_keys(),
                                   "direction keys from src/cmd.c sdir and getdir self keys"),
        "object_classes.toml": to_toml("object_class", object_classes(),
                                       "object class symbols from src/drawing.c def_oc_syms[]"),
        "monster_classes.toml": to_toml("monster_class", monster_classes(),
                                        "monster class symbols from src/drawing.c def_monsyms[]"),
        "map_symbols.toml": to_toml_tables("map symbols from src/drawing.c defsyms[]",
                                           ("map_symbol", map_symbols()), ("altar_color", altar_colors())),
        "colors.toml": to_toml("color", colors(), "colour indices from include/color.h"),
        "grammar.toml": to_toml_tables(
            "word lists the naming and grammar code reads (objnam.c, do_name.c, read.c, eat.c, invent.c, "
            "o_init.c, rumors.c init_CapMons)", *grammar.items()),
        "object_tables.toml": to_toml_tables(
            "object tables of naming and o_init (objnam.c, o_init.c, options.c, mkobj.c)", *tables.items()),
        "monster_flags.toml": to_toml("flag", monster_flag_bits(), "M1_*, M2_*, M3_* and MR_* bits of include/monflag.h"),
        "mondata.toml": to_toml("macro", mondata_macros(), "function-like macros of include/mondata.h"),
        "monster_tables.toml": to_toml_tables(
            "monster tables of weapon.c, makemon.c, do_name.c, shknam.c, dogmove.c and wizard.c",
            *monster_tables(objs, map_syms, mons).items()),
        "attack_tables.toml": to_toml_tables(
            "attack tables of M5b (mcastu.c, minion.c, wizard.c, mthrowu.c, zap.c, explode.c, worm.c)",
            *attack_tables(mons).items()),
        "circles.toml": to_toml_tables("circles of sight from src/vision.c", *circles().items()),
        "wizard_tables.toml": to_toml_tables("tables of wizard.c (wizapp)", *wizard_tables(mons).items()),
        "engrave_tables.toml": to_toml_tables("tables of engrave.c (rubouts)", *engrave_tables().items()),
        "quest_texts.toml": to_toml_tables("cuss lines of dat/quest.lua common (wizard.c cuss)", *quest_texts().items()),
        "epitaphs.toml": to_toml_tables("epitaphs of dat/epitaph.txt in makedefs' layout", *epitaphs().items()),
        "rumors.toml": to_toml_tables("rumors and random engravings (dat/rumors.tru, rumors.fal, engrave.txt) in "
                                      "makedefs' layout", *rumors().items()),
        "shop_tables.toml": to_toml_tables("shopkeeper names and sound texts (shknam.c, sounds.c, priest.c)",
                                           *shop_tables().items()),
        **u_init_files(objs, mons, arts),
    }
    check = "--check" in sys.argv
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else OUT
    stale = []
    for name, text in files.items():
        p = out / name
        if check:
            if not p.exists() or p.read_text() != text:
                stale.append(name)
        else:
            out.mkdir(parents=True, exist_ok=True)
            p.write_text(text)
    print(f"objects: {len(objs)}  monsters: {len(mons)}  artifacts: {len(arts)}")
    if stale:
        die("stale: " + ", ".join(stale) + " (run scripts/extract/c_tables.py)")


if __name__ == "__main__":
    main()
