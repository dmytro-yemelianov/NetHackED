#!/usr/bin/env python3
"""Check a lane: the CI steps for the crates a lane changed and the crates that depend on them.

  scripts/check-lane.sh [--trunk BRANCH] [--list]

The owner's rule (2026-12-13): a lane's agent checks what it changed; the full
`scripts/check-all.sh` runs on the merged tree at a gate.

  base     `git merge-base HEAD <trunk>`; trunk is --trunk, else the branch checked out in the
           main checkout (first entry of `git worktree list`)
  changed  diff base..HEAD, plus staged, unstaged and untracked files
  affected the workspace packages that own a changed file, and every package that depends
           on one of them, directly or not, normal, build or dev dependency (`cargo metadata`).
           A file outside every package is mapped to the packages whose sources name its path
           (include_str!, CARGO_MANIFEST_DIR joins). Root Cargo.toml, Cargo.lock,
           rust-toolchain.toml and .cargo/ take every package (the CI workflow does not: the steps are read from it), and say so;
           so does a file outside the crates that nothing explains and no known folder owns.
  steps    the `run:` steps of the CI workflow (parsed by scripts/ci_steps.py, as check-all.sh
           does). `--workspace` cargo commands are narrowed to `-p <affected>`. Steps that
           build one package (the example pack, the wasm build) run when it is affected.
           Script tests run when scripts/ changed. Page tests (`node --test`) run when web/
           changed and the tests need no wasm build. Every other step runs.

--list prints the plan and why, and runs nothing. It keeps going after a failure, prints one
PASS/FAIL line per step and the steps of check-all that were left out, and exits non-zero on
any failure. Standard library only.
"""
import argparse
import fnmatch
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import ci_steps  # noqa: E402
import milestones  # noqa: E402
import nhversion as nhv  # noqa: E402  (the one place that names the C version)

WORKFLOW = ".github/workflows/lean_action_ci.yml"
ALL_FILES = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "rust-toolchain")
ALL_PREFIXES = (".cargo/",)
# Folders that no crate reads unless a crate's sources name a path inside them.
NO_CRATE_TOP = {"docs", "scripts", "web", ".github", "deploy", nhv.DEFAULT_TREE, "upstream", "tools", "schemas"}
PAGE_TESTS = "node --test web/play/*.test.mjs web/js/*.test.mjs web/handbook/*.test.mjs"
PAGE_CRATE = "nethacked-wasm"   # the crate web/pkg is built from (scripts/build-web.sh)


def git(*args, check=True):
    p = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    if check and p.returncode != 0:
        sys.exit(f"check-lane: git {' '.join(args)}: {p.stderr.strip()}")
    return p.stdout


def changed_files(trunk):
    base = git("merge-base", "HEAD", trunk, check=False).strip()
    if not base:
        sys.exit(f"check-lane: no merge base of HEAD and {trunk}; pass --trunk BRANCH")
    names = set()
    for args in (("diff", "--name-only", "--no-renames", f"{base}..HEAD"),
                 ("diff", "--name-only", "--no-renames", "--cached"),
                 ("diff", "--name-only", "--no-renames"),
                 ("ls-files", "--others", "--exclude-standard")):
        names.update(n for n in git(*args).split("\n") if n)
    return base, sorted(names)


def workspace():
    """-> {name: {"dir": relpath, "deps": set of workspace names (all kinds)}}"""
    p = subprocess.run(["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"],
                       cwd=ROOT, capture_output=True, text=True)
    if p.returncode != 0:
        sys.exit(f"check-lane: cargo metadata failed: {p.stderr.strip()}")
    pk = json.loads(p.stdout)["packages"]
    names = {x["name"] for x in pk}
    out = {}
    for x in pk:
        d = os.path.relpath(os.path.dirname(x["manifest_path"]), ROOT)
        out[x["name"]] = {"dir": d, "deps": {dep["name"] for dep in x["dependencies"] if dep["name"] in names}}
    return out


def dependents(ws):
    rev = {n: set() for n in ws}
    for n, w in ws.items():
        for d in w["deps"]:
            rev[d].add(n)
    return rev


def owner(ws, f):
    best = None
    for n, w in ws.items():
        d = w["dir"]
        if f == d or f.startswith(d + "/"):
            if best is None or len(w["dir"]) > len(ws[best]["dir"]):
                best = n
    return best


def references(ws, f):
    """Packages whose sources name the path of `f` or of a folder above it at least three
    components deep ("packs/examples/hard-mode"); for data/ the path or the file name."""
    parts = f.split("/")
    needles = {"/".join(parts[:k]) for k in range(3, len(parts) + 1)} or {f}
    if parts[0] == "data":
        needles = {f, parts[-1]}
    found = set()
    for n, w in ws.items():
        for dirpath, _, files in os.walk(ROOT / w["dir"]):
            if "/target" in dirpath:
                continue
            for fn in files:
                if not fn.endswith((".rs", ".toml")):
                    continue
                try:
                    text = (Path(dirpath) / fn).read_text(errors="ignore")
                except OSError:
                    continue
                if any(nd in text for nd in needles):
                    found.add(n)
                    break
            if n in found:
                break
    return found


def plan_packages(ws, files):
    """-> (affected set, [(file, why)], all_reason or None)"""
    direct, why = {}, []
    rev = dependents(ws)
    for f in files:
        if f in ALL_FILES or f.startswith(ALL_PREFIXES):
            return set(ws), why, f"{f} changed: it can change any package, so all of them are taken"
        o = owner(ws, f)
        if o:
            direct.setdefault(o, []).append(f)
            continue
        top = f.split("/")[0]
        refs = references(ws, f) if "/" in f else set()
        if refs:
            for r in refs:
                direct.setdefault(r, []).append(f)
        elif top in NO_CRATE_TOP | {"data", "packs", "tests"}:
            why.append((f, "no crate names this path"))
        elif "/" not in f and re.search(r"\.(md|txt|json|ya?ml)$", f) or top.startswith("."):
            why.append((f, "a root file no crate reads"))
        else:
            return set(ws), why, f"{f} is outside every package and nothing names it: cannot be decided, so all packages are taken"
    aff = set(direct)
    stack = list(direct)
    while stack:
        for d in rev[stack.pop()]:
            if d not in aff:
                aff.add(d)
                stack.append(d)
    return aff, [(f, f"{n}") for n, fs in direct.items() for f in fs] + why, None


def narrow(cmd, pkgs, everything):
    """Narrow the `--workspace` cargo lines of a step to `-p <pkgs>`; None if nothing is left."""
    lines, kept = cmd.split("\n"), []
    for line in lines:
        if "--workspace" not in line:
            kept.append(line)
            continue
        excl = set(re.findall(r"--exclude\s+(\S+)", line))
        sel = sorted(p for p in pkgs if p not in excl)
        if everything:
            kept.append(line)
            continue
        if not sel:
            return None
        line = re.sub(r"\s*--exclude\s+\S+", "", line)
        kept.append(line.replace("--workspace", " ".join(f"-p {p}" for p in sel)))
    return "\n".join(kept)


def page_tests_runnable(rebuild=False):
    """-> (ok, reason). `rebuild`: web/pkg has to be built first, so wasm-pack is needed, not a built pkg."""
    if not shutil.which("node"):
        return False, "node is not installed"
    if rebuild:
        if not shutil.which("wasm-pack"):
            return False, "wasm-pack is not installed"
        return True, ""
    for t in sorted(t for d in ("play", "js", "handbook") for t in (ROOT / "web" / d).glob("*.test.mjs")):
        if re.search(r"""['"][^'"]*pkg/""", t.read_text()) and not (ROOT / "web" / "pkg").is_dir():
            return False, f"{t.name} needs web/pkg (a wasm build)"
    return True, ""


def page_step(web_changed, aff):
    """The page tests: they run when web/ changed (over the built web/pkg) and when the crate
    the page is built from, or one it depends on, changed (after scripts/build-web.sh)."""
    item = {"name": "page tests (node --test)", "cmd": PAGE_TESTS}
    engine = PAGE_CRATE in aff
    if not (web_changed or engine):
        return dict(item, action="skip", why="neither web/ nor a crate of the page changed")
    what = "web/ and " + PAGE_CRATE if web_changed and engine else "web/" if web_changed else PAGE_CRATE
    ok, reason = page_tests_runnable(rebuild=engine)
    if engine:
        item["cmd"] = "bash scripts/build-web.sh\n" + PAGE_TESTS
    return dict(item, action="run" if ok else "skip",
                why=f"{what} changed" if ok else f"{what} changed, but {reason}")


def reads_crates(cmd):
    """Does a script test of this step look at the engine's own source? It says so in a line of its own."""
    return any("# reads: crates/\n" in (ROOT / t).read_text()
               for t in re.findall(r"scripts/tests/test_\w+\.py", cmd) if (ROOT / t).is_file())


def build_plan(files, ws, trunk_steps):
    aff, why, all_reason = plan_packages(ws, files)
    everything = len(aff) == len(ws)
    scripts_changed = any(f.startswith("scripts/") for f in files)
    crates_changed = any(f.startswith("crates/") for f in files)
    web_changed = any(f.startswith("web/") for f in files)
    plan = []
    for s in trunk_steps:
        cmd, name = s["cmd"], s["name"]
        item = {"name": name, "cmd": cmd, "action": "run", "why": "cheap step of CI, always"}
        if "--workspace" in cmd:
            new = narrow(cmd, aff, everything)
            if new is None:
                item.update(action="skip", why="no affected package to run it on")
            else:
                item.update(cmd=new, why="all packages" if everything else "affected packages only")
        elif re.search(r"cargo (run|build) .*-p \S+", cmd):
            named = set(re.findall(r"-p\s+(\S+)", cmd))
            hit = named & aff
            under = [f for f in files if f.startswith("packs/") and "packs/" in cmd]
            if hit or under:
                item.update(why=f"{', '.join(sorted(hit or named))} is affected" if hit else "packs/ changed")
            else:
                item.update(action="skip", why=f"{', '.join(sorted(named))} not affected")
        elif re.search(r"scripts/tests/test_\w+\.py", cmd):
            if scripts_changed:
                item["why"] = "scripts/ changed"
            elif crates_changed and reads_crates(cmd):
                item["why"] = "it reads the source of the crates, and crates/ changed"
            else:
                item.update(action="skip", why="scripts/ did not change")
        plan.append(item)
    plan.append(page_step(web_changed, aff))
    return aff, why, all_reason, plan


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--trunk", help="the branch the lane was cut from (default: the branch of the main checkout)")
    ap.add_argument("--list", action="store_true", help="print what would run and why; run nothing")
    a = ap.parse_args(argv)
    trunk = a.trunk or milestones.trunk(ROOT)
    base, files = changed_files(trunk)
    ws = workspace()
    aff, why, all_reason, plan = build_plan(files, ws, ci_steps.steps(ROOT / WORKFLOW))

    print(f"check-lane: trunk {trunk}, base {base[:8]}, {len(files)} changed file(s)")
    for f in files:
        print(f"  changed {f}")
    if all_reason:
        print(f"affected: ALL {len(ws)} packages. {all_reason}")
    else:
        print(f"affected: {len(aff)} of {len(ws)} packages: {' '.join(sorted(aff)) or '(none)'}")
        for f, w in why:
            print(f"  {f} -> {w}")
    for k, p in enumerate(plan, 1):
        print(f"[{k}] {p['action'].upper():4} {p['name']}  ({p['why']})")
        if p["action"] == "run" and p["cmd"].split("\n")[0].startswith("cargo") and "-p " in p["cmd"]:
            print("      " + " ".join(p["cmd"].split("\n")[0].split()))
    if a.list:
        return 0

    results = []
    for k, p in enumerate(plan, 1):
        if p["action"] != "run":
            continue
        print(f"== [{k}/{len(plan)}] {p['name']}", flush=True)
        t = time.time()
        r = subprocess.run(["bash", "-c", "set -e\n" + p["cmd"]], cwd=ROOT, env={**os.environ, "CHECK_BASE": base})
        results.append((k, p["name"], r.returncode == 0, time.time() - t))
        if r.returncode:
            print(f"== FAILED: {p['name']}", file=sys.stderr, flush=True)
    print()
    for k, name, ok, secs in results:
        print(f"{'PASS' if ok else 'FAIL'} [{k}] {name} ({secs:.0f}s)")
    left = [f"[{k}] {p['name']} ({p['why']})" for k, p in enumerate(plan, 1) if p["action"] != "run"]
    narrowed = [p["name"] for p in plan if p["action"] == "run" and "--workspace" not in p["cmd"] and p["why"] == "affected packages only"]
    print("left out of check-all: " + ("; ".join(left) if left else "nothing"))
    if narrowed:
        print("narrowed to the affected packages: " + "; ".join(narrowed))
    failed = [r for r in results if not r[2]]
    print(f"check-lane: {len(failed)} step(s) failed" if failed else "check-lane: all steps passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
