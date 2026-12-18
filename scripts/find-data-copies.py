#!/usr/bin/env python3
"""Find hand-written copies of C data in crates/*/src.

  find-data-copies.py [--root DIR] [--c-root DIR] [--by-lane --trunk BRANCH] [--check]

The rule is that tables come from C through the generators (the generated files of
crates/nethacked-data/src/generated/), never from a hand copy. Looked at: .rs files of
crates/*/src outside the generated files, `tests/` folders, `tests.rs`, `*_tests.rs` and
`#[cfg(test)] mod` blocks. Four rules, one line per finding:

  table-copy     a const, static, `let` array or `match` of four or more entries whose
                 entries are those of a generated table, or a run of them
  dup-const      two constants with one name (also against a generated constant)
  macro-value    a constant with the name of a C `#define` whose value is not C's
  macro-comment  a bare number beside a comment that names the C macro it stands for

Each line names the copy, the original and the place. An entry of scripts/data-copies-allowed.txt
(`<rule> <file> <name>  # <reason>`; the reason is required) silences one finding.
--check exits 1 for any finding not allowed, for an allowed entry without a reason, and for
an allowed entry that matches nothing. --by-lane groups the list by the lane whose branch
changed the file since its merge base with --trunk (default: the branch of the main checkout), "free" if none did.
Standard library only; the C tree is read for its `#define`s when it is there.
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import milestones  # noqa: E402

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)
GENERATED = "crates/nethacked-data/src/generated/"
ALLOWED = HERE / "data-copies-allowed.txt"
MIN_ENTRIES = 4
CONST_RE = re.compile(r"^[ \t]*(?:pub(?:\([^)]*\))?[ \t]+)?(?:const|static)[ \t]+(?:mut[ \t]+)?"
                      r"([A-Z][A-Z0-9_]*)[ \t]*:[ \t]*([^=]+?)[ \t]*=[ \t]*", re.M)
LET_RE = re.compile(r"^[ \t]*let[ \t]+(?:mut[ \t]+)?([a-z_][a-z0-9_]*)[ \t]*(?::[^=;]+)?=[ \t]*(?=&?\[)", re.M)
MATCH_RE = re.compile(r"\bmatch\b")
INT_TYPES = ("u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize")


def blank(text):
    """(code, comments): `text` with comments blanked (same offsets) and {line: comment text}."""
    out, comments, i, n, line = list(text), {}, 0, len(text), 1

    def note(a, b):
        comments[line] = comments.get(line, "") + text[a:b]

    while i < n:
        c = text[i]
        if c == "\n":
            line += 1
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            note(i, j)
            out[i:j] = " " * (j - i)
            i = j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            for k in range(i, j):
                if text[k] == "\n":
                    line += 1
                else:
                    out[k] = " "
            i = j
        elif c == '"' or (c == "r" and re.match(r'r#*"', text[i:i + 8])):
            i, line = skip_string(text, i, line)
        elif c == "'":
            m = re.match(r"'(?:\\u\{[0-9a-fA-F]+\}|\\x[0-9a-fA-F]{2}|\\.|[^'\\])'", text[i:i + 12])
            i += m.end() if m else 1
        else:
            i += 1
    return "".join(out), comments


def skip_string(text, i, line):
    """Index after the string literal starting at i, and the line number there."""
    m = re.match(r'r(#*)"', text[i:i + 8])
    if m:
        end = text.find('"' + m.group(1), i + m.end())
        end = len(text) if end < 0 else end + 1 + len(m.group(1))
    else:
        end = i + 1
        while end < len(text) and text[end] != '"':
            end += 2 if text[end] == "\\" else 1
        end += 1
    return end, line + text.count("\n", i, end)


def match_close(code, i):
    """Index of the bracket closing the one at i (strings skipped), or -1."""
    depth, n = 0, len(code)
    while i < n:
        c = code[i]
        if c == '"' or (c == "r" and re.match(r'r#*"', code[i:i + 8])):
            i = skip_string(code, i, 0)[0]
            continue
        if c == "'":
            m = re.match(r"'(?:\\.|[^'\\])'", code[i:i + 6])
            if m:
                i += m.end()
                continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


def split_top(body):
    """Top-level comma-separated parts of `body`."""
    parts, depth, start, i = [], 0, 0, 0
    while i < len(body):
        c = body[i]
        if c == '"' or (c == "r" and re.match(r'r#*"', body[i:i + 8])):
            i = skip_string(body, i, 0)[0]
            continue
        if c == "'":
            m = re.match(r"'(?:\\.|[^'\\])'", body[i:i + 6])
            if m:
                i += m.end()
                continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == "," and depth == 0:
            parts.append(body[start:i])
            start = i + 1
        i += 1
    parts.append(body[start:])
    return [p for p in parts if p.strip()]


def norm(entry):
    """An entry without whitespace, paths, numeric suffixes or `as` casts."""
    e = re.sub(r"\s+", "", entry)
    e = re.sub(r"\bas[A-Za-z0-9_]+$", "", e)
    e = re.sub(r"\b(?:[A-Za-z_]\w*::)+(\w+)", r"\1", e)
    e = re.sub(r"(?<=\d)_(?=\d)", "", e)
    e = re.sub(r"\b(\d+|0x[0-9a-fA-F]+)(?:u8|u16|u32|u64|usize|i8|i16|i32|i64|isize)\b", r"\1", e)
    return e.rstrip("&")


def is_number(e):
    return bool(re.fullmatch(r"-?(?:0x[0-9a-fA-F]+|\d+)", e))


def line_of(text, pos):
    return text.count("\n", 0, pos) + 1


def strip_test_blocks(code):
    """`code` with every `#[cfg(test)] mod x { ... }` blanked (newlines kept)."""
    for m in list(re.finditer(r"#\[cfg\(test\)\]\s*(?:pub\s+)?mod\s+\w+\s*\{", code)):
        end = match_close(code, m.end() - 1)
        if end > 0:
            code = code[:m.start()] + re.sub(r"[^\n]", " ", code[m.start():end + 1]) + code[end + 1:]
    return code


class Table:
    def __init__(self, name, file, line, entries, kind):
        self.name, self.file, self.line, self.entries, self.kind = name, file, line, entries, kind


class Const:
    def __init__(self, name, file, line, ty, init, c_note=False):
        self.name, self.file, self.line, self.ty, self.init = name, file, line, ty, init
        self.c_note = c_note  # a comment on or above it speaks of C


def array_entries(init):
    """Entries of an array literal initializer (`[..]`, `&[..]`), or None."""
    s = init.strip()
    s = re.sub(r"^&\s*(?:mut\s+)?", "", s)
    if not s.startswith("[") or match_close(s, 0) != len(s) - 1:
        return None
    body = s[1:-1]
    parts = split_top(body)
    if any(";" in re.sub(r'"(?:\\.|[^"\\])*"', "", p) and "{" not in p for p in parts[:1]):
        return None  # [x; n]
    return [norm(p) for p in parts]


C_NOTE = re.compile(r"\bC\b|\.[ch]\b|NetHack|#define")


def scan_items(code, file, comments=None):
    """(tables, consts) of one blanked source text; `comments` is {line: text} for the C note."""
    comments = comments or {}
    tables, consts = [], []
    for m in CONST_RE.finditer(code):
        start = m.end()
        end = start
        while end < len(code):
            if code[end] in "([{":
                end = match_close(code, end)
                if end < 0:
                    break
            elif code[end] == '"':
                end = skip_string(code, end, 0)[0] - 1
            elif code[end] == ";":
                break
            end += 1
        if end < 0 or end >= len(code):
            continue
        init, line = code[start:end], line_of(code, m.start())
        note = any(C_NOTE.search(comments.get(k, "")) for k in (line - 2, line - 1, line))
        consts.append(Const(m.group(1), file, line, m.group(2).strip(), init, note))
        entries = array_entries(init)
        if entries is not None:
            tables.append(Table(m.group(1), file, line, entries, "const"))
    for m in LET_RE.finditer(code):
        close = match_close(code, code.index("[", m.end()))
        entries = array_entries(code[m.end():close + 1]) if close > 0 else None
        if entries is not None:
            tables.append(Table(m.group(1), file, line_of(code, m.start()), entries, "let"))
    tables += match_tables(code, file)
    return tables, consts


def match_tables(code, file):
    """Each `match` whose arms are literals or paths, as pair, pattern and value tables."""
    found = []
    for m in MATCH_RE.finditer(code):
        brace = code.find("{", m.end())
        if brace < 0 or ";" in code[m.end():brace]:
            continue
        end = match_close(code, brace)
        if end < 0:
            continue
        pats, vals, pairs = [], [], []
        for arm in split_top(code[brace + 1:end]):
            if "=>" not in arm:
                continue
            pat, val = arm.split("=>", 1)
            pat, val = norm(pat), norm(val)
            if pat == "_" or "{" in val or "(" in val.replace("Some(", "") or "if" in re.split(r"\W", pat):
                continue
            pats += [p for p in pat.split("|") if p]
            vals.append(val)
            pairs += [f"({p},{val})" for p in pat.split("|") if p]
        line = line_of(code, m.start())
        for kind, entries in (("match pairs", pairs), ("match values", vals)):  # patterns alone are dispatch
            found.append(Table(f"match@{line}", file, line, entries, kind))
    return found


def source_files(root):
    """[(relative path, text)] of the hand-written .rs files of crates/*/src."""
    out = []
    for p in sorted((root / "crates").glob("*/src/**/*.rs")):
        rel = p.relative_to(root).as_posix()
        if rel.startswith(GENERATED) or "/generated/" in rel or "/tests/" in rel:
            continue
        if p.name == "tests.rs" or p.name.endswith("_tests.rs"):
            continue
        out.append((rel, p.read_text(errors="replace")))
    return out


def generated_files(root):
    d = root / GENERATED
    return [(p.relative_to(root).as_posix(), p.read_text(errors="replace")) for p in sorted(d.glob("*.rs"))]


def run_of(small, big):
    """Index in `big` where the list `small` occurs as a contiguous run, or -1."""
    n = len(small)
    for i in range(len(big) - n + 1):
        if big[i:i + n] == small:
            return i
    return -1


def usable(entries):
    """Entries of a table worth comparing: enough of them, enough different ones."""
    distinct = set(entries)
    if len(entries) < MIN_ENTRIES or len(distinct) < 3:
        return False
    if all(is_number(e) for e in entries):
        return len(entries) >= 6 and len(distinct) >= 4
    return True


def table_findings(tables, generated):
    out = []
    # an enum's generated `ALL` lists its variants: any list of them is a subset, which says nothing
    gens = [g for g in generated if len(set(g.entries)) >= 3 and g.name != "ALL"]
    for t in tables:
        if not usable(t.entries):
            continue
        for g in gens:
            at = run_of(t.entries, g.entries)
            if at >= 0:
                how = f"a run of {len(t.entries)} entries from entry {at}"
            elif not all(is_number(e) for e in t.entries) and set(t.entries) <= set(g.entries):
                how = f"{len(set(t.entries))} entries, all of its"
            else:
                continue
            out.append(("table-copy", t.file, t.line, t.name,
                        f"{t.kind} of {len(t.entries)} entries is {how} of {g.name} ({g.file}:{g.line})"))
            break
    return out


def one_line(text, n=40):
    t = re.sub(r"\s+", " ", text).strip()
    return t if len(t) <= n else t[:n] + "..."


def dup_findings(consts, gen_consts, macros):
    """Same name twice in different files. Only constants that speak of C count: the name is a
    C macro or a generated constant, or a comment on or above the constant names C."""
    by_name = {}
    for c in consts:
        by_name.setdefault(c.name, []).append(c)
    gen = {c.name: c for c in gen_consts}
    out = []
    for name, cs in sorted(by_name.items()):
        if name in gen:
            g = gen[name]
            for c in cs:
                if c.ty.replace(" ", "") == g.ty.replace(" ", ""):
                    out.append(("dup-const", c.file, c.line, name, f"also generated: {name} ({g.file}:{g.line})"))
        related = [c for c in cs if name in macros or c.c_note]
        first = related[0] if related else None
        for c in related[1:]:
            if c.file == first.file:
                continue
            a, b = (rust_int(x.init) if rust_int(x.init) is not None else re.sub(r"[\s_]", "", x.init)
                    for x in (first, c))
            if a != b and name not in macros:
                continue  # one name for two things in two modules
            same = "same value" if a == b else f"value {one_line(c.init)} against {one_line(first.init)}"
            out.append(("dup-const", c.file, c.line, name,
                        f"second constant of that name, {same}; the first is {first.file}:{first.line}"))
    return out


def c_macros(c_root):
    """{name: [(value, 'file:line')]} of the integer object-like `#define`s of include/*.h and src/*.c."""
    raw = {}
    for sub, pat in (("include", "*.h"), ("src", "*.c")):
        for p in sorted((c_root / sub).glob(pat)):
            lines = p.read_text(errors="replace").split("\n")
            i = 0
            while i < len(lines):
                m = re.match(r"\s*#\s*define\s+([A-Za-z_]\w*)(?!\()\s+(.*)", lines[i])
                at = i + 1
                text = m.group(2) if m else ""
                while m and text.rstrip().endswith("\\") and i + 1 < len(lines):
                    i += 1
                    text = text.rstrip()[:-1] + " " + lines[i]
                if m:
                    raw.setdefault(m.group(1), []).append((text, f"{sub}/{p.name}:{at}"))
                i += 1
    return raw


def c_value(text, raw, depth=0):
    """Integer value of a C macro body, or None when it is not a plain integer expression."""
    text = re.sub(r"/\*.*?\*/|//.*", "", text).strip()
    if not text or depth > 6:
        return None

    def sub(m):
        word = m.group(0)
        if word in raw and len(raw[word]) == 1:
            v = c_value(raw[word][0][0], raw, depth + 1)
            return f"({v})" if v is not None else "None"
        return "None"
    text = re.sub(r"\b(0[xX][0-9a-fA-F]+|\d+)[uUlL]+\b", r"\1", text)
    text = re.sub(r"\b[A-Za-z_]\w*\b", lambda m: m.group(0) if re.fullmatch(r"0[xX][0-9a-fA-F]+", m.group(0)) else sub(m), text)
    if "None" in text or not re.fullmatch(r"[0-9a-fA-FxX+\-*/%()<>&|^~ ]+", text):
        return None
    try:
        v = eval(text.replace("/", "//"), {"__builtins__": {}})
    except Exception:
        return None
    return v if isinstance(v, int) else None


def macro_values(c_root):
    raw = c_macros(c_root)
    out = {}
    for name, defs in raw.items():
        vals = [(c_value(t, raw), where) for t, where in defs]
        vals = [(v, w) for v, w in vals if v is not None]
        if vals:
            out[name] = vals
    return out


def rust_int(init):
    """Integer value of a Rust constant initializer of plain integers, or None."""
    t = re.sub(r"\s+", "", init)
    t = re.sub(r"as(?:u8|u16|u32|u64|usize|i8|i16|i32|i64|isize)", "", t)
    t = re.sub(r"(?<=[0-9a-fA-F])(?:u8|u16|u32|u64|usize|i8|i16|i32|i64|isize)\b", "", t)
    t = t.replace("_", "")
    if not t or not re.fullmatch(r"[0-9a-fA-FxX+\-*/%()<>&|^!]+", t) or re.search(r"[a-wyzA-WYZ]", re.sub(r"0[xX][0-9a-fA-F]+", "", t)):
        return None
    try:
        v = eval(t.replace("/", "//").replace("!", "~"), {"__builtins__": {}})
    except Exception:
        return None
    return v if isinstance(v, int) else None


def macro_findings(consts, macros):
    out = []
    for c in consts:
        if c.name not in macros or not c.ty.startswith(INT_TYPES):
            continue
        v = rust_int(c.init)
        if v is None:
            continue
        theirs = [x for x in macros[c.name] if x[1].startswith("include/")]  # src/*.c macros are local
        if not theirs:
            continue
        if v not in {x for x, _ in theirs}:
            where = ", ".join(f"{x} at {w}" for x, w in theirs[:2])
            out.append(("macro-value", c.file, c.line, c.name, f"value {v}; C {c.name} is {where}"))
    return out


def comment_findings(files, macros, const_lines):
    out = []
    for rel, code, comments in files:
        lines = code.split("\n")
        for line, comment in comments.items():
            body = lines[line - 1] if line <= len(lines) else ""
            if not body.strip() or (rel, line) in const_lines:
                continue
            nums = {int(n) for n in re.findall(r"(?<![\w.])(\d+)(?![\w.])", re.sub(r'"(?:\\.|[^"\\])*"', "", body))}
            for name in dict.fromkeys(re.findall(r"\b[A-Z][A-Z0-9_]{3,}\b", comment)):
                vals = {v for v, _ in macros.get(name, [])}
                hit = sorted((nums & vals) - {0, 1, 2})
                if hit:
                    out.append(("macro-comment", rel, line, name,
                                f"bare {hit[0]} beside a comment naming {name} (C {macros[name][0][1]})"))
    return out


def find(root, c_root):
    files = source_files(root)
    tables, consts, stripped = [], [], []
    for rel, text in files:
        code, comments = blank(text)
        code = strip_test_blocks(code)
        stripped.append((rel, code, comments))
        t, c = scan_items(code, rel, comments)
        tables += t
        consts += c
    gtables, gconsts = [], []
    for rel, text in generated_files(root):
        t, c = scan_items(blank(text)[0], rel)
        gtables += [x for x in t if x.kind == "const"]
        gconsts += c
    macros = macro_values(c_root) if (c_root / "include").is_dir() else {}
    const_lines = {(c.file, c.line) for c in consts}
    found = table_findings(tables, gtables) + dup_findings(consts, gconsts, macros) + macro_findings(consts, macros)
    found += comment_findings(stripped, macros, const_lines)
    return sorted(set(found), key=lambda f: (f[0], f[1], f[2], f[3]))


def read_allowed(path):
    """({(rule, file, name)}, [problems]) of the allowed file."""
    allowed, problems = set(), []
    if not Path(path).exists():
        return allowed, problems
    for n, raw in enumerate(Path(path).read_text().splitlines(), 1):
        if not raw.strip() or raw.lstrip().startswith("#"):
            continue
        body, _, reason = raw.partition("#")
        parts = body.split()
        if len(parts) != 3:
            problems.append(f"{path}:{n}: want `<rule> <file> <name>  # <reason>`")
        elif not reason.strip():
            problems.append(f"{path}:{n}: {' '.join(parts)} has no reason")
        else:
            allowed.add(tuple(parts))
    return allowed, problems


def lane_owners(root, trunk):
    """{file: [lane]} from the worktrees under .worktrees/ whose branch is lane/<name>."""
    def git(*a, cwd=root):
        p = subprocess.run(["git", "-C", str(cwd), *a], capture_output=True, text=True)
        return p.stdout if p.returncode == 0 else ""
    owners = {}
    blocks = git("worktree", "list", "--porcelain").split("\n\n")
    for b in blocks:
        path = re.search(r"^worktree (.*)$", b, re.M)
        br = re.search(r"^branch refs/heads/lane/(.*)$", b, re.M)
        if not path or not br or "/.worktrees/" not in path.group(1) or f"lane/{br.group(1)}" == trunk:
            continue
        base = git("merge-base", trunk, f"lane/{br.group(1)}").strip()
        if not base:
            continue
        cwd = Path(path.group(1))
        names = git("diff", "--name-only", base, cwd=cwd).split("\n") + \
            git("ls-files", "--others", "--exclude-standard", cwd=cwd).split("\n")
        for n in filter(None, names):
            owners.setdefault(n, []).append(br.group(1))
    return owners


def fmt(f):
    rule, file, line, name, why = f
    return f"{rule}: {file}:{line} {name}: {why}"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--c-root", default=None, help="the C tree (default: $NETHACK_SRC, else <root>/NetHack-5.0.0)")
    ap.add_argument("--allowed", default=str(ALLOWED))
    ap.add_argument("--by-lane", action="store_true")
    ap.add_argument("--trunk", default=None, help="default: the branch of the main checkout")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args(argv)
    root = Path(a.root)
    found = find(root, Path(a.c_root) if a.c_root else nhv.tree(root))
    allowed, problems = read_allowed(a.allowed)
    used = {(r, f, n) for r, f, _, n, _ in found} & allowed
    found = [f for f in found if (f[0], f[1], f[3]) not in allowed]
    problems += [f"{a.allowed}: {' '.join(e)} matches no finding" for e in sorted(allowed - used)]
    if a.by_lane:
        owners = lane_owners(root, a.trunk or milestones.trunk(root))
        groups = {}
        for f in found:
            groups.setdefault("+".join(sorted(owners.get(f[1], []))) or "free", []).append(f)
        for lane in sorted(groups):
            print(f"## {lane} ({len(groups[lane])})")
            print("\n".join(fmt(f) for f in groups[lane]) + "\n")
    else:
        print("\n".join(fmt(f) for f in found))
    counts = {}
    for f in found:
        counts[f[0]] = counts.get(f[0], 0) + 1
    print("findings: " + (", ".join(f"{r} {n}" for r, n in sorted(counts.items())) or "none"))
    print("\n".join(problems), file=sys.stderr)
    return 1 if a.check and (found or problems) else 0


if __name__ == "__main__":
    sys.exit(main())
