#!/usr/bin/env python3
"""Every field the oracle kit writes is compared, or its skip names an owner (GR11-4).

  check-oracle-fields.py [--root DIR] [--plan PLAN] [--allowed FILE] [--check]

scripts/oracle/oraclestate.h writes a `hero` line (orc_hero_text) and a `mon` line (orc_mon_text). Each key
is compared when the engine's side has it: the hero's by compare_hero (the NUMS and NUMS2 tables of
crates/nethacked-sim/src/oracle/hero.rs, minus the fields its loop skips, the HELD keys of hero_state.rs,
the tables of hero_magic.rs,
`track` and `pack`), the monster's by compare_mon (every key, but SKIPPED_MON_FIELDS of mon_fields.rs). A
key that is not compared is fine only if the comment above its entry in a skip table names an owner (an F,
GR or T row of docs/findings.md, a card of the newest plan, M6a to M8). Any other is a finding;
scripts/oracle-fields-allowed.txt (`<hero|mon> | <key> | <reason>  # <owner>`) lists those that stay,
with the comment required, and an entry that matches nothing fails. --check exits 1 on a finding.
Standard library only.
"""
import argparse
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
OWNER = re.compile(r"\b(?:F\d+|GR\d+(?:-\d+)?|T\d+|M[67][abc]?|M8)\b")
TASK = re.compile(r"^### Task ([A-Za-z0-9-]+):", re.M)
ORACLE = "crates/nethacked-sim/src/oracle/"


def c_function(text, marker):
    """The text of the C function that holds MARKER, up to the `}` in column 0."""
    i = text.index(marker)
    start = max(text.rfind("\n\n", 0, i), 0)
    return text[start:text.index("\n}\n", i)]


def literals(code):
    return "".join(re.findall(r'"((?:[^"\\]|\\.)*)"', code))


def kit_keys(root):
    """{"hero": set of keys, "mon": set of keys} of oraclestate.h."""
    text = (root / "scripts/oracle/oraclestate.h").read_text()
    out = {}
    for line, marker in (("hero", '"hero x=%d'), ("mon", '"mon %u mnum')):
        body = c_function(text, marker)
        keys = set(re.findall(r"(?<![\w%\\])([a-z_0-9]+)=", literals(body)))
        keys |= set(re.findall(r"\bMF\((\w+)\)", body))
        keys |= set(re.findall(r'osb_put\(b, " (\w+)=', body))
        out[line] = keys
    # M7a: the `@magic` fields of the hero's line, written by a function of their own
    if "orc_hero_magic(OSB" in text:
        out["hero"] |= set(re.findall(r"(?<![\w%\\])([a-z_0-9]+)=", literals(c_function(text, '" spells=['))))
    # M7c: the `@forms` fields, in a header of their own
    forms = root / "scripts/oracle/orcforms.h"
    if forms.exists():
        body = c_function(forms.read_text(), '" unweapon=')
        out["hero"] |= set(re.findall(r"(?<![\w%\\])([a-z_0-9]+)=", literals(body)))
    return out


def block(text, name):
    """The text of `const NAME ... = [ ... ];`."""
    m = re.search(rf"\bconst {name}\b[^=]*= \[(.*?)\n\];", text, re.S)
    return m.group(1) if m else ""


def entries(blk):
    """[(key, the comment above it)] of the string literals of a skip table."""
    out, comment = [], []
    for ln in blk.split("\n"):
        s = ln.strip()
        if s.startswith("//"):
            comment.append(s)
        elif s:
            m = re.match(r'"(\w+)",', s)
            if m:
                out.append((m.group(1), " ".join(comment)))
            else:
                comment = []
                continue
            # the comment above a run of keys belongs to the run: keep it until a line that is no key
    return out


def skip_entries(blk):
    """Like entries(), but a comment applies to the keys after it until the next comment."""
    out, comment, fresh = [], "", True
    for ln in blk.split("\n"):
        s = ln.strip()
        if s.startswith("//"):
            comment = (comment + " " if not fresh else "") + s
            fresh = False
        elif (m := re.match(r'"(\w+)",', s)):
            out.append((m.group(1), comment))
            fresh = True
    return out


def compared_hero(root):
    hero = (root / ORACLE / "hero.rs").read_text()
    nums = set()
    for name in ("NUMS", "NUMS2"):
        nums |= set(re.findall(r'\(\s*"(\w+)",', block(hero, name)))
    skip_loop = set()
    for m in re.finditer(r"if \[([^\]]*)\]\.contains\(field\) \{\s*continue;", hero):
        skip_loop |= set(re.findall(r'"(\w+)"', m.group(1)))
    held = set(re.findall(r'"(\w+)",', block((root / ORACLE / "hero_state.rs").read_text(), "HELD")))
    # X2: the keys of shop_state.rs, the numbers of NUMS3 and the room lists of ROOM_LISTS
    shop = (root / ORACLE / "shop_state.rs").read_text()
    nums |= set(re.findall(r'\(\s*"(\w+)",', block(shop, "NUMS3")))
    lists = re.search(r"ROOM_LISTS: \[&str; \d+\] = \[([^\]]*)\]", shop)
    held |= set(re.findall(r'"(\w+)"', lists.group(1))) if lists else set()
    # M7a: the numbers of NUMS4, the lists of LISTS and the count ADVANCED of hero_magic.rs
    magic = root / ORACLE / "hero_magic.rs"
    if magic.exists():
        magic = magic.read_text()
        nums |= set(re.findall(r'\(\s*"(\w+)",', block(magic, "NUMS4")))
        lists = re.search(r"LISTS: \[&str; \d+\] = \[([^\]]*)\]", magic)
        held |= set(re.findall(r'"(\w+)"', lists.group(1))) if lists else set()
        held |= set(re.findall(r'const ADVANCED: &str = "(\w+)"', magic))
    # M7c: the numbers of NUMS5 and the object TRAPINFO of hero_forms.rs
    forms = root / ORACLE / "hero_forms.rs"
    if forms.exists():
        forms = forms.read_text()
        nums |= set(re.findall(r'\(\s*"(\w+)",', block(forms, "NUMS5")))
        held |= set(re.findall(r'const TRAPINFO: &str = "(\w+)"', forms))
    return (nums - skip_loop) | held | {"track", "pack"}, skip_loop


def find(root, plan=None):
    """[(line, key, why)] of the keys that are neither compared nor skipped with an owner."""
    root = Path(root)
    plan = Path(plan) if plan else sorted((root / "docs/superpowers/plans").glob("*.md"))[-1]
    cards = set(TASK.findall(plan.read_text()))
    # an owner is `card X` of the plan or a fixed owner, as in check-markers-owned: a bare token that matches a
    # card id of the plan (M5a's `D1`, `H2`) owns nothing
    owned = lambda t: bool(OWNER.search(t)) or any(c in cards for c in re.findall(r"\bcard ([A-Z]+\d+)\b", t))
    keys = kit_keys(root)
    found = []
    compared, skip_loop = compared_hero(root)
    hero = (root / ORACLE / "hero.rs").read_text()
    skips = {}
    for name in ("SKIPPED_HERO_FIELDS", "SKIPPED_HERO_FLAGS"):
        skips.update(dict(skip_entries(block(hero, name))))
    for k in sorted(keys["hero"] - compared):
        if k in skip_loop:
            found.append(("hero", k, "skipped by the loop of compare_hero with no owner"))
        elif k not in skips:
            found.append(("hero", k, "written by the kit and neither compared nor skipped"))
        elif not owned(skips[k]):
            found.append(("hero", k, "skipped, and the comment of its entry names no owner"))
    mon_skips = dict(skip_entries(block((root / ORACLE / "mon_fields.rs").read_text(), "SKIPPED_MON_FIELDS")))
    for k in sorted(keys["mon"] & set(mon_skips)):
        if not owned(mon_skips[k]):
            found.append(("mon", k, "skipped, and the comment of its entry names no owner"))
    return found


def allowed(path):
    out = {}
    if path.is_file():
        for raw in path.read_text().splitlines():
            if raw.strip() and not raw.startswith("#"):
                body, _, comment = raw.partition("  # ")
                p = [x.strip() for x in body.split(" | ")] + ["", ""]
                out[(p[0], p[1])] = bool(comment.strip())
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--plan")
    ap.add_argument("--allowed")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args(argv)
    ok = allowed(Path(a.allowed) if a.allowed else Path(a.root) / "scripts/oracle-fields-allowed.txt")
    bad, hit = 0, set()
    for line, key, why in find(a.root, a.plan):
        if (line, key) in ok:
            hit.add((line, key))
            continue
        bad += 1
        print(f"oraclestate.h `{line}` line, key {key}: {why}")
    for k, has_comment in ok.items():
        if not has_comment:
            bad += 1
            print(f"allowed entry without a comment: {' | '.join(k)}")
        if k not in hit:
            bad += 1
            print(f"allowed entry that matches nothing: {' | '.join(k)}")
    print(f"check-oracle-fields: {bad} problem(s), {len(hit)} allowed")
    return 1 if (bad and a.check) else 0


if __name__ == "__main__":
    sys.exit(main())
