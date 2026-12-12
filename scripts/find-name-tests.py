#!/usr/bin/env python3
"""Find branches that depend on the text of an object's, a monster's, an artifact's or a role's name.

  find-name-tests.py [--root DIR] [--allowed FILE] [--check]

C asks the type (`ItemKindId`), the species (`MonsterSpeciesId`), a flag of `permonst` or
`objclass`, or the role's id. Code that asks the name (`item.name.contains("acid")`,
`a.name == "shopkeeper"`) is a copy of C's rule that breaks as soon as two names share a word.
Looked at: .rs files of crates/*/src outside `generated/`, `tests/`, `owner_persistence/`,
`tests.rs`, `*_tests.rs` and `#[cfg(test)] mod` blocks. A name expression is `name`, `x.name`, a
name ending `_name`, or a variable bound in the same function from one by `to_lowercase()`,
`as_str()` and the like. One finding (rule `name-test`) per function, naming the forms met:

  contains      `.contains(` `.starts_with(` `.ends_with(` on a name, or on the parameter of a closure the name is
                handed to (`n.is_some_and(|x| x.contains("cat"))`; a word list with `any` ends here)
  eq            `== "text"`, `== CONST` (a constant), `!= "text"`, `.eq_ignore_ascii_case(` on a name, also in such a closure
  member        `LIST.contains(&<name>)`, a set or list of names asked for one name
  match         `match <name> {`, `match (<name>, ..) {`, `matches!(<name>, ..)`

Not seen: a name passed to a function that tests it (`is_acid(&item.name)`). Such calls are mostly lookups
of a table keyed by the name (`role_stats(&w.role_name)`), and the tester itself is found by its own text test.

Not findings: text a player or a client typed (the wish, search, commands: the folders and files in
TYPED), and a line (or the one above it) that carries `// typed:` with its reason.
An entry of scripts/name-tests-allowed.txt (`name-test <file> <function>  # <reason>`; the reason
is required) silences one finding. --check exits 1 for any finding not allowed, for an allowed
entry without a reason, and for an allowed entry that matches nothing.
Standard library only.
"""
import argparse
import importlib.util
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
ALLOWED = HERE / "name-tests-allowed.txt"

_spec = importlib.util.spec_from_file_location("fdc", HERE / "find-data-copies.py")
fdc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fdc)

# Crates that decide game rules; the others (i18n, kernel, tui, wasm, py) carry text and wiring.
CRATES = ("nethacked-core", "nethacked-data", "nethacked-arena", "nethacked-sim", "nethacked-agent", "nethacked-dungeon")
# Paths (substrings of the relative path) whose names are what a player or a client typed.
TYPED = ("/wish/", "nethacked-agent/src/commands")
# Identifiers that end in `_name` but name something else than an object, a monster, an artifact or a role.
NOT_NAMES = {"action_name", "hero_name", "file_name", "path_name", "fn_name", "field_name", "flag_name",
             "key_name", "var_name", "user_name", "tool_name", "method_name", "type_name", "crate_name",
             "bin_name", "event_name", "locale_name", "param_name"}
SUFFIX = r"(?:\s*\.\s*(?:to_lowercase|to_ascii_lowercase|as_str|trim|as_ref|as_deref)\s*\(\s*\))*"
CHAIN = r"(?:&\s*)?(?:[A-Za-z_]\w*(?:\s*\(\s*\))?\s*\.\s*)*"
FN_RE = re.compile(r"\bfn\s+([A-Za-z_]\w*)")
LET_RE = re.compile(r"\blet\s+(?:mut\s+)?([a-z_]\w*)\s*(?::[^=;]+)?=\s*", re.M)
MARK_RE = re.compile(r"//\s*typed:")


def name_re(aliases):
    """Regex for a name expression with its suffix: `name`, `x.name`, `*_name`, or a bound alias."""
    ident = r"(?:name|[a-z_]*_name|" + "|".join(sorted(map(re.escape, aliases))) + r")" if aliases else r"(?:name|[a-z_]*_name)"
    return re.compile(r"(?<![\w.])" + CHAIN + r"(" + ident + r")\b" + SUFFIX)


def is_name_ident(ident):
    return ident not in NOT_NAMES


def fn_spans(code):
    """[(start, name)] of every `fn` in `code`, in order."""
    return [(m.start(), m.group(1)) for m in FN_RE.finditer(code)]


def enclosing(spans, pos):
    cur = "<module>"
    for start, name in spans:
        if start > pos:
            break
        cur = name
    return cur


def typed_lines(text):
    """Lines (1-based) that a `// typed:` marker covers: its own and the next."""
    out = set()
    for n, line in enumerate(text.split("\n"), 1):
        if MARK_RE.search(line):
            out |= {n, n + 1}
    return out


CLOSURE_RE = re.compile(r"\s*(?:\(\s*\)\s*)?\.\s*(?:is_some_and|is_ok_and|map_or|map|filter|any|all|find|position)\s*\(\s*(?:[^|(),]*,\s*)?\|\s*&?\s*([a-z_]\w*)\s*\|")


def closure_form(after):
    """A name handed to a closure that tests its parameter: `n.is_some_and(|x| x == "cat")`."""
    m = CLOSURE_RE.match(after)
    if not m:
        return None
    v = re.escape(m.group(1))
    body = after[m.end():m.end() + 200]
    if re.search(r"(?<![\w.])" + v + r"\s*\.\s*(?:contains|starts_with|ends_with|eq_ignore_ascii_case)\s*\(", body):
        return "contains"
    if re.search(r'(?<![\w.])&?\s*\*?' + v + r'\s*[!=]=\s*"|"\s*[!=]=\s*&?\*?' + v + r"\b", body):
        return "eq"
    return None


def scan(code, rel, text):
    """[(file, line, function, forms)] of one blanked, test-free source text."""
    spans = fn_spans(code)
    marked = typed_lines(text)
    by_fn = {}
    ends = [s for s, _ in spans[1:]] + [len(code) + 1]
    for (start, fname), end in zip(spans, ends):
        body = code[start:end]
        aliases = set()
        sig = body.split("{", 1)[0]
        params = set(re.findall(r"\b([a-z_]\w*)\s*:\s*&(?:'\w+\s+)?str\b", sig))
        for m in LET_RE.finditer(body):
            rhs = body[m.end():m.end() + 160].split(";")[0]
            nm = name_re(aliases).match(rhs.lstrip())
            hit = name_re(aliases).search(rhs)
            lowered = re.match(r"\s*([a-z_]\w*)\s*\.\s*to_(?:ascii_)?lowercase\s*\(\s*\)\s*$", rhs)
            if lowered and lowered.group(1) in params:
                aliases.add(m.group(1))  # a lower-cased &str parameter: the text of some name
            elif hit and "format!" not in rhs and re.search(r"to_lowercase|as_str|to_ascii_lowercase|map_or", rhs):
                aliases.add(m.group(1))
        rx = name_re(aliases)
        for m in rx.finditer(body):
            ident = m.group(1)
            if not is_name_ident(ident):
                continue
            after = body[m.end():]
            before = body[:m.start()]
            form = None
            if re.match(r"\s*\.\s*(contains|starts_with|ends_with)\s*\(", after):
                form = "contains"
            elif re.match(r"\s*\.\s*eq_ignore_ascii_case\s*\(", after) or re.match(r'\s*[!=]=\s*"', after):
                form = "eq"
            elif re.search(r"\bmatch\s+$", before) and re.match(r"\s*\{", after):
                form = "match"
            elif re.search(r'"\s*[!=]=\s*&?\s*$', before) or re.match(r"\s*[!=]=\s*&?\s*[A-Z][A-Z0-9_]+\b(?!\s*[(:])", after) \
                    or re.search(r"(?<![\w:])[A-Z][A-Z0-9_]+\s*[!=]=\s*&?\s*$", before):
                form = "eq"  # text, or a string constant, on the other side
            elif re.search(r"\.\s*contains(?:_key)?\s*\(\s*&?\s*$", before) and re.match(r"\s*\)", after):
                form = "member"  # a set or a list of names asked for this one
            elif re.search(r"(?:\bmatch\s*\(|\bmatches!\s*\()[^{};]*$", before) and re.match(r"\s*[,)]", after):
                form = "match"
            if not form:
                form = closure_form(after)
            if not form:
                continue
            line = fdc.line_of(code, start + m.start())
            if line in marked:
                continue
            by_fn.setdefault(fname, []).append((line, form))
    return [(rel, min(l for l, _ in hits), fname, sorted({f for _, f in hits}), len(hits))
            for fname, hits in by_fn.items()]


def source_files(root):
    out = []
    for p in sorted((root / "crates").glob("*/src/**/*.rs")):
        rel = p.relative_to(root).as_posix()
        if p.relative_to(root / "crates").parts[0] not in CRATES:
            continue
        if "/generated/" in rel or "/tests/" in rel or "/owner_persistence/" in rel:
            continue
        if p.name == "tests.rs" or p.name.endswith("_tests.rs"):
            continue
        if any(t in rel for t in TYPED):
            continue
        out.append((rel, p.read_text(errors="replace")))
    return out


def find(root):
    found = []
    for rel, text in source_files(root):
        code, _ = fdc.blank(text)
        code = fdc.strip_test_blocks(code)
        for rel_, line, fname, forms, n in scan(code, rel, text):
            found.append(("name-test", rel_, line, fname, f"{n} place(s), {'/'.join(forms)}"))
    return sorted(found, key=lambda f: (f[1], f[2], f[3]))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--allowed", default=str(ALLOWED))
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args(argv)
    found = find(Path(a.root))
    allowed, problems = fdc.read_allowed(a.allowed)
    used = {(r, f, n) for r, f, _, n, _ in found} & allowed
    found = [f for f in found if (f[0], f[1], f[3]) not in allowed]
    problems += [f"{a.allowed}: {' '.join(e)} matches no finding" for e in sorted(allowed - used)]
    print("\n".join(fdc.fmt(f) for f in found))
    print(f"findings: {len(found) or 'none'}")
    print("\n".join(problems), file=sys.stderr)
    return 1 if a.check and (found or problems) else 0


if __name__ == "__main__":
    sys.exit(main())
