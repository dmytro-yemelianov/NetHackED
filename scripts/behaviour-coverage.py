#!/usr/bin/env python3
"""Report which C data tags have engine behaviour (docs/parity/behaviour-coverage.md).

Data completeness is 100% by construction (scripts/extract/); behaviour is
Rust code. This lists every attack type, damage type and object kind with an
effect (wands, potions, scrolls, spellbooks, rings, amulets, tools) from
data/nethack-5.0/*.toml and checks whether engine code (nethacked-sim and
nethacked-core, excluding generated tables) names it: `AttackType::X`,
`DamageType::X`, `ItemKindId::ID`, or the object's name as a string literal.
A reference is evidence of handling, not proof of C fidelity; the parity
tables judge fidelity.

Usage: behaviour-coverage.py [--check]
"""
import re
import sys
try:
    import tomllib
except ImportError:
    import tomli as tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)
sys.path.insert(0, str(ROOT / "scripts" / "extract"))
import gen_rust  # noqa: E402  (C vocabulary -> Rust variant maps)

OUT = ROOT / "docs" / "parity" / "behaviour-coverage.md"
ENGINE = [ROOT / "crates" / "nethacked-sim" / "src", ROOT / "crates" / "nethacked-core" / "src"]
EFFECT_CLASSES = ["wand", "potion", "scroll", "spbook", "ring", "amulet", "tool"]


def _skip_lit(t, i):
    """The index after the comment, string or char literal that starts at t[i]; i when none does."""
    if t.startswith("//", i):
        j = t.find("\n", i)
        return len(t) if j < 0 else j
    if t.startswith("/*", i):
        j = t.find("*/", i + 2)
        return len(t) if j < 0 else j + 2
    m = re.compile(r'b?r(#*)"').match(t, i)
    if m:
        j = t.find('"' + m.group(1), m.end())
        return len(t) if j < 0 else j + 1 + len(m.group(1))
    if t[i] == '"':
        j = i + 1
        while j < len(t) and t[j] != '"':
            j += 2 if t[j] == "\\" else 1
        return j + 1
    m = re.compile(r"'(?:\\.[^']*|[^\\'])'").match(t, i)  # a char literal, not a lifetime
    return m.end() if m else i


def strip_cfg_test(text):
    """`text` without the items that carry `#[cfg(test)]`: inline test modules, test-only fns and uses.

    The item runs from the attribute to its first `;` or to the `}` that closes its first `{`
    (comments, strings and char literals skipped), so `mod tests { .. }`, `mod x;` and `fn f() { .. }` go.
    """
    out, i = [], 0
    while True:
        j = text.find("#[cfg(test)]", i)
        if j < 0:
            out.append(text[i:])
            return "".join(out)
        out.append(text[i:j])
        k, depth = j + len("#[cfg(test)]"), 0
        while k < len(text):
            e = _skip_lit(text, k)
            if e != k:
                k = e
                continue
            c = text[k]
            k += 1
            if c in "([":
                depth += 1
            elif c in ")]":
                depth -= 1
            elif c == ";" and depth <= 0:
                break
            elif c == "{" and depth <= 0:
                level = 1
                while k < len(text) and level:
                    e = _skip_lit(text, k)
                    if e != k:
                        k = e
                        continue
                    level += (text[k] == "{") - (text[k] == "}")
                    k += 1
                break
        i = k


def engine_text():
    parts = []
    for d in ENGINE:
        for p in sorted(d.rglob("*.rs")):
            # test-only files and inline `#[cfg(test)]` items name objects without acting on them
            if "generated" not in p.parts and not p.name.endswith("tests.rs"):
                parts.append(strip_cfg_test(p.read_text()))
    return "\n".join(parts)


def main():
    data = nhv.data_dir(ROOT)
    mons = tomllib.loads((data / "monsters.toml").read_text())["monster"]
    objs = tomllib.loads((data / "objects.toml").read_text())["object"]
    code = engine_text()
    lower = code.lower()

    def used_by(key):
        users = {}
        for m in mons:
            for a in m.get("attacks", []):
                users.setdefault(a[key], set()).add(m["name"])
        return users

    sections, summary = [], []
    for title, key, table, enum in [("Attack types (AT_*)", "at", gen_rust.AT, "AttackType"),
                                    ("Damage types (AD_*)", "ad", gen_rust.AD, "DamageType")]:
        users = used_by(key)
        rows, handled = [], 0
        for c, variant in sorted(table.items()):
            if c not in users:
                continue
            ok = re.search(rf"\b{enum}::{variant}\b", code) is not None
            handled += ok
            rows.append(f"| `{key.upper()}_{c.upper()}` | `{enum}::{variant}` | {len(users[c])} | "
                        f"{'✅' if ok else '❌'} |")
        summary.append((title, len(rows), handled))
        sections.append(f"## {title}\n\n| C | Rust | Species using it | Engine references it |\n"
                        f"|---|---|---|---|\n" + "\n".join(rows) + "\n")

    for cls in EFFECT_CLASSES:
        rows, handled = [], 0
        for o in objs:
            if o["class"] != cls or "name" not in o:
                continue
            name = gen_rust.object_name(o)
            ok = (re.search(rf"\b(?:ItemKindId|K)::{o['id']}\b", code) is not None
                  or f'"{name.lower()}"' in lower)
            handled += ok
            rows.append(f"| `{o['id']}` | {name} | {'✅' if ok else '❌'} |")
        title = f"Objects: {gen_rust.CLASS[cls].lower()}s"
        summary.append((title, len(rows), handled))
        sections.append(f"## {title}\n\n| C id | Name | Engine references it |\n|---|---|---|\n"
                        + "\n".join(rows) + "\n")

    head = ["# Behaviour coverage", "",
            "GENERATED by `scripts/behaviour-coverage.py` (CI runs `--check`). Every row is C data that",
            "exists in NetHackED; ✅ means engine code (`nethacked-sim`, `nethacked-core`) names it, so some",
            "behaviour is attached. ❌ means the data exists but nothing acts on it yet. Fidelity to C is",
            "judged in the other parity tables. Test files and inline `#[cfg(test)]` items do not count.", "",
            "| Category | Total | Referenced | % |", "|---|---|---|---|"]
    head += [f"| {t} | {n} | {h} | {100 * h // n if n else 0}% |" for t, n, h in summary]
    text = "\n".join(head) + "\n\n" + "\n".join(sections)

    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text() != text:
            sys.exit("behaviour coverage stale (run scripts/behaviour-coverage.py)")
        print("behaviour coverage up to date")
    else:
        OUT.write_text(text)
        for t, n, h in summary:
            print(f"{t}: {h}/{n}")


if __name__ == "__main__":
    main()
