#!/usr/bin/env python3
"""The whole call graph of the C source, from clang's AST: every function with a body, not only those with mechanics.

  --build   parse every C file -> data/<version>/call-graph.json
  --check   the graph is up to date with the C tree (exit 1 otherwise)

Edges of a function:
  calls     direct calls (`foo(...)`)
  refs      a function named without being called: a callback passed on (`bhit(..., bhitm, bhito)`),
            a pointer stored (`fn = foo`); the callee will be called through a pointer
  indirect  calls through a pointer, by the pointer's name (`(*fhitm)(...)`, `->fn(...)`)
Tables: file-scope variables whose initializer names functions (dispatch tables: `ext_func_tab`, ...).

logic-index.json keeps only the functions with mechanics, so a path A -> B -> C where B has none is cut
there; this graph keeps B. Mechanics are counted the same way as there (c_logic.py RNG, MSG, PROMPTS).
"""
import argparse
import hashlib
import json
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import c_logic as cl  # noqa: E402

GRAPH = cl.nhv.data_dir(cl.ROOT) / "call-graph.json"
CACHE = cl.ROOT / "target" / "c-calls-cache"
FORMAT = 3  # bump to invalidate the per-file cache

PEEL = ("ImplicitCastExpr", "ParenExpr", "UnaryOperator", "CStyleCastExpr")


def peel(n):
    while n and n.get("kind") in PEEL:
        n = (n.get("inner") or [None])[0]
    return n


def callee(call):
    """-> ("direct", name, decl_ref_id) | ("indirect", label, None)."""
    c = peel((call.get("inner") or [None])[0])
    if not c:
        return "indirect", "?", None
    if c.get("kind") == "DeclRefExpr":
        d = c.get("referencedDecl", {})
        if d.get("kind") == "FunctionDecl":
            return "direct", d.get("name"), c.get("id")
        return "indirect", d.get("name") or "?", c.get("id")
    if c.get("kind") == "MemberExpr":
        return "indirect", "->" + (c.get("name") or "?"), None
    if c.get("kind") == "ArraySubscriptExpr":
        base = peel((c.get("inner") or [None])[0])
        name = (base or {}).get("referencedDecl", {}).get("name") or (base or {}).get("name") or "?"
        return "indirect", name + "[]", None
    return "indirect", "?", None


def body_edges(nodes, st):
    """Walk the nodes of one function body (or one initializer): -> calls, refs, indirect, rng, msg, prompts, sites
    (callee -> the lines it is called or named on)."""
    calls, refs, ind, skip = set(), set(), set(), set()
    sites = {}
    rng = msg = 0
    prompts = []
    stack = list(reversed(nodes))
    while stack:
        n = stack.pop()
        st.feed(n.get("loc"))
        r = n.get("range")
        at = st.line
        if r:
            st.feed(r.get("begin"))
            at = st.line
            st.feed(r.get("end"))
        k = n.get("kind")
        if k == "CallExpr":
            how, name, rid = callee(n)
            if rid:
                skip.add(rid)
            if how == "direct" and name:
                if name in cl.RNG:
                    rng += 1
                elif name in cl.MSG:
                    msg += 1
                elif name in cl.PROMPTS and cl.PROMPTS[name] not in prompts:
                    prompts.append(cl.PROMPTS[name])
                calls.add(name)
                sites.setdefault(name, set()).add(at)
            elif name:
                ind.add(name)
        elif k == "DeclRefExpr" and n.get("id") not in skip:
            d = n.get("referencedDecl", {})
            if d.get("kind") == "FunctionDecl" and d.get("name"):
                refs.add(d["name"])
                sites.setdefault(d["name"], set()).add(at)
        if n.get("inner"):
            stack.extend(reversed(n["inner"]))
    return calls, refs, ind, rng, msg, prompts, sites


def walk(tu, fname):
    st, funcs, tables = cl.Loc(), [], []
    for n in tu.get("inner", []):
        k = n.get("kind")
        st.feed(n.get("loc"))
        main, line = not st.inc, st.line
        st.feed(n.get("range", {}).get("begin"))
        st.feed(n.get("range", {}).get("end"))
        end = st.line
        inner = n.get("inner", [])
        if k == "FunctionDecl" and any(c.get("kind") == "CompoundStmt" for c in inner):
            calls, refs, ind, rng, msg, prompts, sites = body_edges(inner, st)
            if main:
                funcs.append({
                    "name": n.get("name"), "file": fname, "line": line, "end": end,
                    "static": n.get("storageClass") == "static",
                    "ret": n.get("type", {}).get("qualType", "").split("(")[0].strip(),
                    "rng": rng, "msg": msg, "prompts": prompts,
                    "calls": sorted(calls - {n.get("name")}), "refs": sorted(refs - calls),
                    "indirect": sorted(ind),
                    "sites": {k: sorted(v) for k, v in sorted(sites.items())
                              if k != n.get("name") and k not in cl.RNG | cl.MSG},
                })
        elif k == "VarDecl" and inner:
            calls, refs, ind, *_ = body_edges(inner, st)
            if main and (refs or calls):
                tables.append({"var": n.get("name"), "file": fname, "line": line,
                               "funcs": sorted(refs | calls)})
        else:
            cl.scan(st, n)
    return funcs, tables


def parse(path, src):
    p = subprocess.run(cl.clang_cmd(path, src), capture_output=True, timeout=900)
    if not p.stdout:
        raise SystemExit(f"clang gave no AST for {path}: {p.stderr[:400]!r}")
    errors = p.stderr.decode(errors="replace").count("error:")
    funcs, tables = walk(json.loads(p.stdout), Path(path).name)
    return {"errors": errors, "functions": funcs, "tables": tables}


def key(path):
    h = hashlib.sha256(Path(path).read_bytes())
    for s in sorted((HERE / "stubs").glob("*.h")):
        h.update(s.read_bytes())
    h.update(f"{FORMAT}".encode())
    return h.hexdigest()


def one(args):
    path, src = args
    cf = CACHE / (Path(path).name + ".json")
    k = key(path)
    if cf.exists():
        d = json.loads(cf.read_text())
        if d.get("key") == k:
            return d["data"]
    data = parse(path, src)
    CACHE.mkdir(parents=True, exist_ok=True)
    cf.write_text(json.dumps({"key": k, "data": data}))
    return data


def build(src, jobs=4):
    files = sorted(Path(src, "src").glob("*.c"))
    funcs, tables, errs = [], [], {}
    with ProcessPoolExecutor(jobs) as ex:
        for f, d in zip(files, ex.map(one, [(str(f), str(src)) for f in files])):
            funcs += d["functions"]
            tables += d["tables"]
            if d["errors"]:
                errs[f.name] = d["errors"]
    funcs.sort(key=lambda f: (f["file"], f["line"]))
    tables.sort(key=lambda t: (t["file"], t["line"]))
    return {"version": FORMAT, "files": len(files), "clang_errors": errs,
            "functions": funcs, "tables": tables}


def dump(g):
    lines = ['{"version": %d, "files": %d, "clang_errors": %s,' % (g["version"], g["files"], json.dumps(g["clang_errors"])),
             ' "functions": [']
    lines += [("  " + json.dumps(f, separators=(",", ":")) + ",") for f in g["functions"]]
    lines[-1] = lines[-1].rstrip(",")
    lines += [' ],', ' "tables": [']
    lines += [("  " + json.dumps(t, separators=(",", ":")) + ",") for t in g["tables"]]
    if g["tables"]:
        lines[-1] = lines[-1].rstrip(",")
    lines += [' ]}', '']
    return "\n".join(lines)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--build", action="store_true")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--src", default=None, help="the C tree (default: scripts/nhversion.py)")
    ap.add_argument("--jobs", type=int, default=4)
    a = ap.parse_args(argv)
    src = Path(a.src) if a.src else Path(cl.nhv.tree(cl.ROOT))
    if not (a.build or a.check):
        ap.error("--build or --check")
    text = dump(build(src, a.jobs))
    if a.check:
        old = GRAPH.read_text() if GRAPH.exists() else ""
        if old != text:
            print(f"{GRAPH.relative_to(cl.ROOT)} is stale: run scripts/extract/c_calls.py --build")
            return 1
        print("call graph up to date")
        return 0
    GRAPH.write_text(text)
    g = json.loads(text)
    n = len(g["functions"])
    e = sum(len(f["calls"]) + len(f["refs"]) for f in g["functions"])
    print(f"{GRAPH.relative_to(cl.ROOT)}: {n} functions, {e} edges, {len(g['tables'])} tables, "
          f"clang errors in {len(g['clang_errors'])} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
