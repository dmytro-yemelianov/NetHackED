#!/usr/bin/env python3
# reads: crates/
"""scripts/plan/c_rust_map.toml: every engine name a template targets exists in the code.

Each identifier of each `rust` template (and each enum's `rust_type`) is looked up with
`git grep -w` in crates/; the `seen` "<file> <symbol>" of each entry must name a symbol
that file contains. Std methods and Rust keywords are the only names not looked up.
Standard library only; needs git, not clang or the C tree.
"""
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "plan"))
import c_expr  # noqa: E402

# Not engine names: Rust syntax, std/core methods and types, and a closure's own parameter.
STD = set("""self Self Some None Ok Err true false if else let match as in
  min max abs signum len is_some is_none and_then map unwrap_or unwrap clone iter
  def id""".split())
IDENT = re.compile(r"[A-Za-z_]\w*")
_cache = {}


def in_code(word):
    if word not in _cache:
        r = subprocess.run(["git", "grep", "-w", "-q", "-e", word, "--", "crates"], cwd=ROOT)
        _cache[word] = r.returncode == 0
    return _cache[word]


def template_words(t):
    t = re.sub(r"\{\d+\}", " ", t)
    t = re.sub(r"\|\w+\|", " ", t)  # closure parameters
    t = re.sub(r"\b\d\w*", " ", t)
    return [w for w in IDENT.findall(t) if w not in STD]


class MapTargetsExist(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cmap = c_expr.CMap()
        cls.entries = list(cls.cmap.entries())

    def test_map_is_not_empty(self):
        self.assertGreater(len(self.entries), 100)

    def test_every_template_identifier_is_in_the_code(self):
        missing = []
        for section, c, e in self.entries:
            for w in template_words(e["rust"]):
                if not in_code(w):
                    missing.append(f"[{section}] {c} -> {e['rust']}: `{w}` is nowhere in crates/")
        self.assertEqual(missing, [], "\n" + "\n".join(missing))

    def test_enum_types_exist(self):
        missing = [f"{n}: {e['rust_type']}" for n, e in self.cmap.enums.items()
                   if e.get("rust_type") and not in_code(e["rust_type"])]
        self.assertEqual(missing, [])

    def test_seen_names_a_symbol_of_a_file(self):
        bad = []
        for section, c, e in self.entries:
            seen = e.get("seen")
            if not seen:
                continue
            f, _, sym = seen.partition(" ")
            path = ROOT / f
            if not path.is_file():
                bad.append(f"[{section}] {c}: no file {f}")
            elif sym and not re.search(r"\b" + re.escape(sym) + r"\b", path.read_text(errors="replace")):
                bad.append(f"[{section}] {c}: `{sym}` not in {f}")
        self.assertEqual(bad, [], "\n" + "\n".join(bad))

    def test_checker_catches_a_missing_name(self):
        self.assertFalse(in_code("definitely_not_an_engine_name_zq"))
        self.assertTrue(in_code("hero_coord"))

    def test_no_duplicate_c_names_across_sections(self):
        seen = {}
        for section, c, _ in self.entries:
            if section.startswith("field"):
                continue
            seen.setdefault(c, []).append(section)
        self.assertEqual({c: s for c, s in seen.items() if len(s) > 1}, {})


if __name__ == "__main__":
    unittest.main()
