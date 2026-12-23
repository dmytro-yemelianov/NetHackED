#!/usr/bin/env python3
"""API map: how commands, prompts, answers and actions flow through the agent crate and the frontends.

  api_map.py                          every variant of Command, PromptKind, Answer, ActionAst
  api_map.py --variant Wield[,Name]   just these variants (any of the four enums)
  api_map.py --grep term              the variants whose name or doc comment matches (case-insensitive)
  api_map.py --flow Wield[,Name]      for a Command, the whole chain: key -> Command -> plan arm ->
                                      PromptKinds raised -> Answers accepted -> ActionAst sent -> sim handler
  api_map.py ... --root DIR           read the tree at DIR (default: this repo)
  api_map.py ... --all                no cap on the lines per group (default 12)
  api_map.py ... --tests              include tests (tests/ dirs and `#[cfg(test)]` tails)

For each variant: its definition file:line, fields and the first line of its doc comment; then every
place `crates/` and `web/` construct or match it (`Enum::Variant`, the keymap's `"name" => Variant`,
and, for a Command, its lowercase name as a string in wasm, web and the agent's mcp/graphql/session),
with the enclosing fn, grouped by: agent (keymap, command arms, session, graphql, mcp, other), sim,
tui, wasm, web, other crates.

The chain of --flow follows names through the matches; a link that cannot be found prints "?"
(never a guess). Regex over the source, no rustc. Deterministic and sorted. Standard library only.
"""
import argparse
import os
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]

ENUMS = {
    "Command": "crates/nethacked-agent/src/command.rs",
    "PromptKind": "crates/nethacked-agent/src/command/prompt.rs",
    "Answer": "crates/nethacked-agent/src/command/prompt.rs",
    "ActionAst": "crates/nethacked-core/src/ast.rs",
}
ENUM_ORDER = ["Command", "PromptKind", "Answer", "ActionAst"]
SKIP_DIRS = {"target", "node_modules", ".git", "__pycache__"}
SRC_SUFFIXES = {".rs", ".js", ".mjs", ".html", ".inc"}
FRONTEND_CRATES = ("nethacked-agent", "nethacked-tui", "nethacked-wasm", "nethacked-py")
STRING_FILES = ("nethacked-wasm/src/", "nethacked-agent/src/mcp.rs", "nethacked-agent/src/graphql.rs",
                "nethacked-agent/src/session.rs", "nethacked-agent/src/rpc.rs", "nethacked-agent/src/jsonrpc.rs")
GROUP_CAP = 12
FN_RE = re.compile(r"^(\s*)(?:(?:pub(?:\([^)]*\))?|const|async|unsafe|extern\s+\"[^\"]*\")\s+)*fn\s+(\w+)")
JS_FN_RE = re.compile(r"^(\s*)(?:(?:async\s+)?function\s+(\w+)|(?:const|let|var)\s+(\w+)\s*=\s*(?:async\s*)?(?:function|\([^)]*\)\s*=>)"
                      r"|(?:async\s+)?(\w+)\s*\([^)]*\)\s*\{\s*$)")
USE_RE = re.compile(r"\b(Command|PromptKind|Answer|ActionAst)::(\w+)")
KEYMAP_ROW_RE = re.compile(r'^\s*"(\w+)"\s*=>\s*(\w+)\s*,')
QUOTED_RE = re.compile(r"""["'](\w+)["']""")
CALL_RE = re.compile(r"(?:(?<![\w.:])|(?<=self\.))(\w+)\s*(?:::<[^>]*>)?\(")
EXT_ROW_RE = re.compile(r'ExtCommand \{ key: (?:Some\((b\'(.)\'|0x[0-9a-f]+)\)|None), name: "([^"]*)"')
NOT_FNS = {"Some", "Ok", "Err", "Box", "Vec", "String", "if", "match", "while", "for", "format", "matches", "vec",
           "Plan", "Reply", "Prompt", "Answers", "None", "Command", "ActionAst", "PromptKind", "Answer", "act"}


class Tree:
    """The files of crates/ and web/, read once."""

    def __init__(self, root, with_tests):
        self.root = Path(root)
        self.with_tests = with_tests
        self.files = {}
        for top in ("crates", "web"):
            base = self.root / top
            for dirpath, dirs, names in os.walk(base):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                for n in sorted(names):
                    p = Path(dirpath) / n
                    if p.suffix not in SRC_SUFFIXES:
                        continue
                    rel = p.relative_to(self.root).as_posix()
                    if not with_tests and ("/tests/" in rel or rel.endswith(".test.mjs")):
                        continue
                    try:
                        self.files[rel] = p.read_text(encoding="utf-8", errors="replace").split("\n")
                    except OSError:
                        pass
        self._fns = {}

    def live_lines(self, rel):
        """Line numbers (1-based) that count: all, or without the `#[cfg(test)]` tail."""
        lines = self.files[rel]
        if self.with_tests or not rel.endswith(".rs"):
            return range(1, len(lines) + 1)
        for i, l in enumerate(lines):
            if l.strip() == "#[cfg(test)]":
                return range(1, i + 1)
        return range(1, len(lines) + 1)

    def fn_starts(self, rel):
        if rel not in self._fns:
            out = []
            rx = FN_RE if rel.endswith(".rs") else JS_FN_RE
            for i, l in enumerate(self.files[rel], 1):
                m = rx.match(l)
                if m:
                    name = next((g for g in m.groups()[1:] if g), None)
                    if name and name not in ("if", "for", "while", "switch", "catch", "function"):
                        out.append((i, len(m.group(1)), name))
            self._fns[rel] = out
        return self._fns[rel]

    def enclosing_fn(self, rel, line):
        lines = self.files[rel]
        indent = len(lines[line - 1]) - len(lines[line - 1].lstrip())
        best = None
        for i, ind, name in self.fn_starts(rel):
            if i > line:
                break
            if i == line:
                best = name
                break
            if ind < indent:
                best = name
        return best or "-"


def group_of(rel):
    if rel.startswith("web/"):
        return "web"
    parts = rel.split("/")
    crate = parts[1] if len(parts) > 1 else ""
    if crate == "nethacked-agent":
        base = parts[-1]
        if base == "keymap.rs":
            return "agent: keymap"
        if base in ("arms.rs", "commands.rs", "command.rs", "prompt.rs", "getobj.rs", "filters.rs", "count.rs") or "/arms/" in rel \
                or "/commands/" in rel:
            return "agent: command arms"
        for g in ("session", "graphql", "mcp"):
            if base == g + ".rs":
                return "agent: " + g
        return "agent: other"
    if crate == "nethacked-sim":
        return "sim"
    if crate == "nethacked-tui":
        return "tui"
    if crate == "nethacked-wasm":
        return "wasm"
    return "other: " + crate


GROUP_ORDER = ["agent: keymap", "agent: command arms", "agent: session", "agent: graphql", "agent: mcp",
               "agent: other", "sim", "tui", "wasm", "web"]


def relevant(enum, rel):
    """Files that can use this enum (Command, PromptKind and Answer are the agent's)."""
    if enum == "ActionAst":
        return rel.startswith("crates/")
    return rel.startswith("web/") or any("/%s/" % c in rel for c in FRONTEND_CRATES)


class Variant:
    def __init__(self, enum, name, line, fields, doc):
        self.enum, self.name, self.line, self.fields, self.doc = enum, name, line, fields, doc
        self.refs = []   # (rel, line, kind, text) kind: "use" | "name" | "keymap" | "string"

    @property
    def lower(self):
        return self.name.lower()


def parse_enum(tree, enum):
    rel = ENUMS[enum]
    lines = tree.files.get(rel)
    if lines is None:
        return rel, []
    start = next((i for i, l in enumerate(lines) if re.match(r"\s*pub enum %s\b" % enum, l)), None)
    if start is None:
        return rel, []
    out = []
    depth = 0
    doc = []
    cur = None
    for i in range(start, len(lines)):
        l = lines[i]
        s = l.strip()
        opened = depth
        if i == start:
            depth += l.count("{") - l.count("}")
            continue
        if opened == 1:
            if s.startswith("///"):
                doc.append(s[3:].strip())
            elif s.startswith("#[") or not s or s.startswith("//"):
                pass
            else:
                m = re.match(r"([A-Z]\w*)", s)
                if m:
                    cur = Variant(enum, m.group(1), i + 1, s[m.end():], doc[0] if doc else "")
                    out.append(cur)
                    doc = []
        elif cur is not None and opened > 1:
            cur.fields += " " + s
        depth += l.count("{") - l.count("}")
        if depth <= 0:
            break
    for v in out:
        f = re.sub(r"\s+", " ", v.fields).strip().rstrip(",").strip()
        f = re.sub(r"\s*,\s*([)}])", r" \1", f)
        f = re.sub(r"\{\s+", "{ ", f)
        f = re.sub(r"\s+\}", " }", f)
        v.fields = f
    return rel, out


def collect(tree, variants):
    """Fill every variant's refs from one pass over the tree."""
    by = {(v.enum, v.name): v for vs in variants.values() for v in vs}
    by_lower = {v.lower: v for v in variants["Command"]}
    for rel in sorted(tree.files):
        lines = tree.files[rel]
        live = tree.live_lines(rel)
        is_src = rel.endswith((".rs", ".js", ".mjs", ".html", ".inc"))
        for n in live:
            text = lines[n - 1]
            if not is_src or not text.strip():
                continue
            if rel.endswith(".rs") and text.lstrip().startswith("//"):
                continue
            if "::" in text:
                for m in USE_RE.finditer(text):
                    v = by.get((m.group(1), m.group(2)))
                    if v and relevant(v.enum, rel) and not (rel == ENUMS[v.enum] and n == v.line):
                        v.refs.append((rel, n, "use", text.strip()))
            if rel.endswith("nethacked-agent/src/keymap.rs"):
                m = KEYMAP_ROW_RE.match(text)
                if m and m.group(2) in {v.name for v in variants["Command"]}:
                    by[("Command", m.group(2))].refs.append((rel, n, "keymap", text.strip()))
            if rel.startswith("web/") or any(s in rel for s in STRING_FILES):
                for m in QUOTED_RE.finditer(text):
                    q = m.group(1)
                    v = by_lower.get(q) if q == q.lower() else None
                    if v and (rel.startswith("web/") or "wasm" in rel or True):
                        v.refs.append((rel, n, "string", text.strip()))
                    for enum in ("PromptKind", "Answer"):
                        w = by.get((enum, q))
                        if w and (rel.startswith("web/") or "wasm" in rel):
                            w.refs.append((rel, n, "string", text.strip()))
    for v in by.values():
        seen = set()
        uniq = []
        for r in sorted(v.refs, key=lambda r: (r[0], r[1], r[2])):
            if (r[0], r[1]) not in seen:
                seen.add((r[0], r[1]))
                uniq.append(r)
        v.refs = uniq


def load_keys(tree):
    """name -> [key shown] from the generated EXT_COMMANDS, with the file:line of the row."""
    rel = "crates/nethacked-data/src/generated/commands.rs"
    out = {}
    for i, l in enumerate(tree.files.get(rel, []), 1):
        m = EXT_ROW_RE.search(l)
        if m and m.group(1):
            raw = m.group(1)
            if raw.startswith("b'"):
                key = m.group(2)
            else:
                code = int(raw, 16)
                key = "M-" + chr(code & 0x7F) if code & 0x80 else "^" + chr(code + 64)
            out.setdefault(m.group(3), []).append((key, "%s:%d" % (rel, i)))
    return out


def fmt_ref(tree, r):
    rel, n, kind, text = r
    fn = tree.enclosing_fn(rel, n)
    short = text if len(text) <= 100 else text[:97] + "..."
    return "%s:%d  %s  %s" % (rel, n, "fn " + fn if fn != "-" else "(top level)", short)


def print_variant(tree, v, keys, keymap_name, cap, out):
    rel = ENUMS[v.enum]
    out.append("## %s::%s" % (v.enum, v.name))
    out.append("  def:    %s:%d" % (rel, v.line))
    out.append("  fields: %s" % (v.fields or "(none)"))
    out.append("  doc:    %s" % (v.doc or "(none)"))
    if v.enum == "Command":
        out.append("  keys:   %s" % keys_text(v, keys, keymap_name))
    groups = {}
    for r in v.refs:
        groups.setdefault(group_of(r[0]), []).append(r)
    order = GROUP_ORDER + sorted(g for g in groups if g not in GROUP_ORDER)
    if not v.refs:
        out.append("  refs:   none")
    for g in order:
        if g not in groups:
            continue
        rs = groups[g]
        out.append("  [%s] %d" % (g, len(rs)))
        for r in (rs if cap is None else rs[:cap]):
            out.append("    " + fmt_ref(tree, r))
        if cap is not None and len(rs) > cap:
            out.append("    (+%d more; --all)" % (len(rs) - cap))
    out.append("")


def keymap_names(variants):
    return {v.name: [r for r in v.refs if r[2] == "keymap"] for v in variants["Command"]}


def keys_text(v, keys, keymap_name):
    if v.name == "Move":
        return "walk keys DIRECTION_KEYS (hjklyubn), move<dir> names"
    if v.name == "Count":
        return "digits 0-9 (count prefix)"
    names = sorted({m.group(1) for r in keymap_name.get(v.name, []) for m in [KEYMAP_ROW_RE.match(r[3])] if m})
    rows = []
    for n in names:
        for key, loc in keys.get(n, []):
            rows.append("%s (name %s, %s)" % (key, n, loc))
        if n not in keys:
            rows.append("? (name %s has no EXT_COMMANDS row)" % n)
    if not names:
        return "none (no `\"name\" => %s` row in keymap.rs)" % v.name
    return "; ".join(sorted(rows))


# ---------------------------------------------------------------- flow

def agent_fn_defs(tree):
    """fn name -> [(rel, line)] for the agent crate's plan code."""
    skip = ("keymap.rs", "session.rs", "graphql.rs", "mcp.rs", "rpc.rs", "jsonrpc.rs", "stdio.rs")
    out = {}
    for rel in sorted(tree.files):
        if not rel.startswith("crates/nethacked-agent/src/") or "/bin/" in rel or rel.endswith(skip):
            continue
        for i, _, name in tree.fn_starts(rel):
            out.setdefault(name, []).append((rel, i))
    return out


def fn_body(tree, rel, start):
    lines = tree.files[rel]
    depth = 0
    began = False
    out = []
    for i in range(start - 1, len(lines)):
        l = lines[i]
        out.append((i + 1, l))
        depth += l.count("{") - l.count("}")
        if "{" in l:
            began = True
        if began and depth <= 0:
            break
        if not began and l.rstrip().endswith(";"):
            break
    return out


def find_arm(tree, name):
    """[(rel, line, [(n, text)] arm body lines)] of the `Command::name` match arms."""
    found = []
    for rel in sorted(tree.files):
        if not rel.startswith("crates/nethacked-agent/src/") or not rel.endswith(".rs") or rel.endswith("keymap.rs"):
            continue
        lines = tree.files[rel]
        for n in tree.live_lines(rel):
            if not re.search(r"\bCommand::%s\b" % name, lines[n - 1]):
                continue
            window = "\n".join(lines[n - 1:n + 14])
            window = re.sub(r"//[^\n]*", "", window)
            k = window.find("=>")
            if k < 0:
                continue
            pat = window[:k]
            m = re.search(r"\bCommand::%s\b" % name, pat)
            if not m or not re.fullmatch(r"[\w:()|,\s_]*", pat[m.start():]) or re.search(r"\bif\b", pat):
                continue
            if lines[n - 1].lstrip().startswith(("let ", "if ", "match ", "return ", "assert")):
                continue
            body, depth = [], 0
            text = window[k + 2:]
            for ch_i, ch in enumerate(text):
                if ch in "([{":
                    depth += 1
                elif ch in ")]}":
                    depth -= 1
                    if depth < 0:
                        break
                elif ch == "," and depth == 0:
                    break
                body.append(ch)
            found.append((rel, n, "".join(body).strip()))
    return found


def flow(tree, variants, keys, name, out):
    cmd = next((v for v in variants["Command"] if v.name == name), None)
    if cmd is None:
        out.append("# flow %s\n  ? no such Command variant" % name)
        out.append("")
        return
    out.append("# flow Command::%s" % name)
    keymap = keymap_names(variants)
    # 1 key
    out.append("1. key      %s" % keys_text(cmd, keys, keymap))
    for g in ("tui", "wasm"):
        hits = []
        for rel in sorted(tree.files):
            if group_of(rel) != g or not rel.endswith(".rs"):
                continue
            for n in tree.live_lines(rel):
                if re.search(r"\b(command_for_key|command_for_name|default_keymap)\b", tree.files[rel][n - 1]) \
                        and not tree.files[rel][n - 1].lstrip().startswith(("use ", "//")):
                    if tree.enclosing_fn(rel, n) != "-":
                        hits.append((rel, n))
        out.append("           %s: %s" % (g, "; ".join("%s:%d fn %s" % (r, n, tree.enclosing_fn(r, n)) for r, n in hits[:3])
                                           if hits else "?"))
    web = [r for r in cmd.refs if r[2] == "string" and r[0].startswith("web/")]
    out.append("           web: %s" % ("; ".join("%s:%d fn %s" % (r[0], r[1], tree.enclosing_fn(r[0], r[1])) for r in web[:4])
                                       if web else "?"))
    # 2 command
    out.append("2. Command  %s:%d  %s" % (ENUMS["Command"], cmd.line, cmd.fields or "unit"))
    # 3 arm
    arms = find_arm(tree, name)
    reached = []
    prompts, answers, acts = {}, {}, {}
    if not arms:
        out.append("3. plan arm ?")
    for rel, n, body in arms[:2]:
        out.append("3. plan arm %s:%d fn %s  =>  %s" % (rel, n, tree.enclosing_fn(rel, n),
                                                       re.sub(r"\s+", " ", body)[:100]))
        scan_text(tree, rel, n, body, prompts, answers, acts)
        defs = agent_fn_defs(tree)
        queue = [(c, 0) for c in sorted(set(CALL_RE.findall(body)) - NOT_FNS)]
        seen = set()
        while queue:
            fname, depth = queue.pop(0)
            if fname in seen or fname not in defs or depth > 3:
                continue
            seen.add(fname)
            for drel, dline in defs[fname]:
                reached.append((fname, drel, dline))
                text = "\n".join(t for _, t in fn_body(tree, drel, dline))
                scan_text(tree, drel, dline, text, prompts, answers, acts, lines=fn_body(tree, drel, dline))
                for c in sorted(set(CALL_RE.findall(text)) - NOT_FNS):
                    queue.append((c, depth + 1))
    if reached:
        out.append("           via: %s" % ", ".join("%s (%s:%d)" % x for x in sorted(set(reached))[:8]))
    # 4 prompts
    if arms:
        out.append("4. PromptKinds raised   %s" % fmt_hits(prompts, tree, "none (the arm asks nothing)"))
        out.append("5. Answers accepted     %s" % fmt_hits(answers, tree, "none"))
        out.append("6. ActionAst sent       %s" % fmt_hits(acts, tree, "?"))
    else:
        out.append("4. PromptKinds raised   ?")
        out.append("5. Answers accepted     ?")
        out.append("6. ActionAst sent       ?")
    # 7 sim handlers
    act_variants = {v.name: v for v in variants["ActionAst"]}
    if not acts:
        out.append("7. sim handler          ?")
    for a in sorted(acts):
        v = act_variants.get(a)
        hs = []
        if v:
            for r in v.refs:
                if r[0].startswith("crates/nethacked-sim/src/") and "=>" in r[3] and \
                        re.search(r"ActionAst::%s\b[^=]*=>" % a, r[3]):
                    hs.append(r)
        if not hs:
            out.append("7. sim handler  %-16s ?" % a)
        for r in hs[:2]:
            call = re.search(r"=>\s*(.*)", r[3]).group(1)
            fm = re.search(r"self\.(\w+)\(", call)
            where = ""
            if fm:
                ds = [(rr, ln) for rr in sorted(tree.files) if rr.startswith("crates/nethacked-sim/src/")
                      for ln, _, nm in tree.fn_starts(rr) if nm == fm.group(1)]
                where = "  -> fn %s %s" % (fm.group(1), ", ".join("%s:%d" % d for d in ds[:2]) if ds else "?")
            out.append("7. sim handler  %-16s %s:%d fn %s  %s%s" % (a, r[0], r[1], tree.enclosing_fn(r[0], r[1]),
                                                                       call.strip().rstrip(",")[:60], where))
    out.append("")


def scan_text(tree, rel, line, text, prompts, answers, acts, lines=None):
    base = line
    rows = lines if lines is not None else [(line + i, t) for i, t in enumerate(text.split("\n"))]
    for n, t in rows:
        if t.lstrip().startswith("//"):
            continue
        for m in USE_RE.finditer(t):
            tgt = {"PromptKind": prompts, "Answer": answers, "ActionAst": acts}.get(m.group(1))
            if tgt is not None:
                tgt.setdefault(m.group(2), (rel, n))
    del base


def fmt_hits(d, tree, empty):
    if not d:
        return empty
    return "; ".join("%s (%s:%d)" % (k, d[k][0], d[k][1]) for k in sorted(d))


# ---------------------------------------------------------------- main

def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--variant")
    ap.add_argument("--grep")
    ap.add_argument("--flow")
    ap.add_argument("--root", default=str(REPO))
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--tests", action="store_true")
    args = ap.parse_args(argv)
    tree = Tree(args.root, args.tests)
    variants = {}
    for enum in ENUM_ORDER:
        rel, vs = parse_enum(tree, enum)
        if not vs:
            print("error: cannot find enum %s in %s under %s" % (enum, rel, args.root), file=sys.stderr)
            return 2
        variants[enum] = vs
    collect(tree, variants)
    keys = load_keys(tree)
    keymap = keymap_names(variants)
    cap = None if args.all else GROUP_CAP
    out = []
    if args.flow:
        for name in args.flow.split(","):
            flow(tree, variants, keys, name.strip(), out)
    else:
        allv = [v for e in ENUM_ORDER for v in variants[e]]
        if args.variant:
            want = [w.strip() for w in args.variant.split(",") if w.strip()]
            missing = [w for w in want if not any(v.name == w for v in allv)]
            chosen = [v for w in want for v in allv if v.name == w]
            for w in missing:
                out.append("? no variant named %s" % w)
        elif args.grep:
            g = args.grep.lower()
            chosen = [v for v in allv if g in v.name.lower() or g in v.doc.lower()]
            if not chosen:
                out.append("? no variant matches %s" % args.grep)
        else:
            chosen = allv
        for v in chosen:
            print_variant(tree, v, keys, keymap, cap, out)
    sys.stdout.write("\n".join(out).rstrip("\n") + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
