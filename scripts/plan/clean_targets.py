#!/usr/bin/env python3
"""Delete the build directories (`target/`) of merged lanes, and nothing else.

  clean_targets.py                       list every lane with its state
  clean_targets.py <lane>... [--yes]     the lanes' `.worktrees/<lane>/target`
  options: --into BRANCH (default: the branch checked out in the main checkout)
           --idle MINUTES (default 30)
           --root DIR    (the main checkout; default: found from this script)

A lane is cleaned only when all of these hold; otherwise it is refused, with every reason:
  - its HEAD is an ancestor of --into (everything it did is merged);
  - its worktree is clean (`git status --porcelain` is empty);
  - no process works in it: none has its cwd inside it (`lsof -d cwd`), none has its path in
    its command line (a build started from elsewhere);
  - `.worktrees/<lane>` and its `target` are real directories under the root's `.worktrees/`,
    not links;
  - nothing wrote to it lately: the newest of the worktree's git index, HEAD and reflog and
    of `target`, `target/debug`, `target/tmp` is older than --idle minutes (default 30; an agent
    that is thinking holds no process, but its last git command or build was a moment ago).
    --idle 0 turns that off: for a gate, where the orchestrator knows no lane runs.
Without --yes it prints what it would delete and how much that frees. It never removes a
worktree, a branch or any other file. Exit 1 if a named lane was refused. Standard library only.
"""
import argparse
import functools
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def run(*cmd, cwd=None):
    # no optional locks: asking must not touch the index, or the idle check would see itself
    p = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, env={**os.environ, "GIT_OPTIONAL_LOCKS": "0"})
    return p.returncode, p.stdout


def main_root(start):
    """The main checkout: the parent of the common git dir."""
    code, out = run("git", "-C", str(start), "rev-parse", "--path-format=absolute", "--git-common-dir")
    return Path(out.strip()).parent if code == 0 and out.strip() else Path(start)


def human(kib):
    size = float(kib)
    for unit in ("KiB", "MiB", "GiB", "TiB"):
        if size < 1024 or unit == "TiB":
            return f"{size:.1f} {unit}"
        size /= 1024


def tree_kib(path):
    code, out = run("du", "-sk", str(path))
    return int(out.split()[0]) if code == 0 and out.split() else 0


@functools.lru_cache(maxsize=1)
def process_tables():
    """(lsof cwd lines, ps lines) once per run; None for lsof when it fails."""
    code, out = run("lsof", "-d", "cwd", "-Fpn")
    cwds = out if code in (0, 1) and out else None
    code, ps = run("ps", "-axo", "pid=,command=")
    return cwds, ps if code == 0 else ""


def busy_processes(wt):
    """[(pid, why)] of processes that work in the worktree, or None if they cannot be listed."""
    out, ps = process_tables()
    if out is None:
        return None
    found, pid = [], None
    prefix = str(wt) + os.sep
    for line in out.splitlines():
        if line.startswith("p"):
            pid = int(line[1:])
        elif line.startswith("n") and pid != os.getpid():
            where = line[1:]
            if where == str(wt) or where.startswith(prefix):
                found.append((pid, f"cwd {where}"))
    here = re.compile(re.escape(str(wt)) + r"(?:/|\s|$)")
    for line in ps.splitlines():
        m = re.match(r"\s*(\d+)\s+(.*)", line)
        if m and int(m.group(1)) != os.getpid() and here.search(m.group(2)):
            found.append((int(m.group(1)), "its path is in the command line"))
    return sorted(set(found))


def last_write(wt):
    """(age in minutes, what) of the newest write among the worktree's git files and build dirs."""
    code, out = run("git", "-C", str(wt), "rev-parse", "--absolute-git-dir")
    gitdir = Path(out.strip()) if code == 0 and out.strip() else None
    paths = [wt / "target", wt / "target/debug", wt / "target/tmp", wt / "target/debug/.cargo-lock"]
    if gitdir:
        paths += [gitdir / "index", gitdir / "HEAD", gitdir / "logs/HEAD"]
    stamps = []
    for p in paths:
        try:
            stamps.append((os.stat(p).st_mtime, p.name if p.name != "HEAD" or p.parent == gitdir else "reflog"))
        except OSError:
            pass
    if not stamps:
        return None
    newest, what = max(stamps)
    return (time.time() - newest) / 60, what


def inspect(root, lane, into, idle=30.0, sized=True):
    """{branch, size, reasons} for the lane; reasons is empty when it may be cleaned."""
    base = root / ".worktrees"
    wt, reasons, info = base / lane, [], {"branch": "?", "size": 0, "target": None}
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", lane):
        return {**info, "reasons": [f"not a lane name: {lane!r}"]}
    if wt.is_symlink():
        reasons.append("the worktree path is a link")
    if not wt.is_dir():
        return {**info, "reasons": reasons + ["no worktree .worktrees/" + lane]}
    if not wt.resolve().parent == base.resolve():
        reasons.append("the worktree is not a real directory under .worktrees/")
    if not (wt / ".git").exists():
        reasons.append("not a git worktree")
        return {**info, "reasons": reasons}
    code, out = run("git", "-C", str(wt), "rev-parse", "--abbrev-ref", "HEAD")
    info["branch"] = out.strip() if code == 0 else "?"
    if run("git", "-C", str(wt), "rev-parse", "--verify", "-q", into + "^{commit}")[0] != 0:
        reasons.append(f"no such branch to merge into: {into}")
    elif run("git", "-C", str(wt), "merge-base", "--is-ancestor", "HEAD", into)[0] != 0:
        reasons.append(f"not merged: HEAD is not an ancestor of {into}")
    code, out = run("git", "-C", str(wt), "status", "--porcelain")
    if code != 0:
        reasons.append("git status failed")
    elif out.strip():
        reasons.append(f"not clean: {len(out.splitlines())} changed or untracked paths")
    procs = busy_processes(wt.resolve())
    if procs is None:
        reasons.append("cannot list processes (lsof failed)")
    elif procs:
        reasons.append("in use by " + ", ".join(f"pid {p} ({why})" for p, why in procs[:3]))
    quiet = last_write(wt)
    if quiet and quiet[0] < idle:
        reasons.append(f"written {quiet[0]:.0f} min ago ({quiet[1]}); --idle {idle:g} min")
    target = wt / "target"
    if target.is_symlink():
        reasons.append("target is a link")
    elif target.is_dir() and target.resolve().parent != wt.resolve():
        reasons.append("target is not a real directory of the worktree")
    elif target.is_dir():
        info["target"] = target
        info["size"] = tree_kib(target) if sized else 0
    return {**info, "reasons": reasons}


def lanes_of(root):
    base = root / ".worktrees"
    return sorted(p.name for p in base.iterdir() if p.is_dir() or p.is_symlink()) if base.is_dir() else []


def default_into(root):
    code, out = run("git", "-C", str(root), "rev-parse", "--abbrev-ref", "HEAD")
    return out.strip() if code == 0 else "HEAD"


def listing(root, into, idle):
    print(f"lanes under {root}/.worktrees, merged into {into}")
    for lane in lanes_of(root):
        s = inspect(root, lane, into, idle)
        size = human(s["size"]) if s["target"] else "no target"
        verdict = "can be cleaned" if not s["reasons"] and s["target"] else \
            "nothing to delete" if not s["reasons"] else "refused: " + "; ".join(s["reasons"])
        print(f"  {lane:<16} {s['branch']:<22} {size:>10}  {verdict}")
    return 0


def clean(root, lanes, into, yes, idle):
    refused, freed = 0, 0
    for lane in lanes:
        lane = lane[len("lane/"):] if lane.startswith("lane/") else lane
        s = inspect(root, lane, into, idle, sized=False)
        if not s["reasons"] and s["target"]:
            s["size"] = tree_kib(s["target"])
        if s["reasons"]:
            refused += 1
            print(f"refused {lane}: " + "; ".join(s["reasons"]))
        elif not s["target"]:
            print(f"{lane}: no target/ to delete")
        elif not yes:
            print(f"would delete {s['target']} ({human(s['size'])})")
            freed += s["size"]
        else:
            shutil.rmtree(s["target"])
            print(f"deleted {s['target']} ({human(s['size'])})")
            freed += s["size"]
    print(f"{'freed' if yes else 'would free'} {human(freed)}" + (f"; {refused} lane(s) refused" if refused else "")
          + ("" if yes else " (dry run: add --yes to delete)"))
    return 1 if refused else 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("lane", nargs="*")
    ap.add_argument("--into", default=None)
    ap.add_argument("--root", default=None)
    ap.add_argument("--idle", type=float, default=30.0, help="minutes without a write (default 30)")
    ap.add_argument("--yes", action="store_true")
    a = ap.parse_args(argv)
    root = Path(a.root) if a.root else main_root(ROOT)
    into = a.into or default_into(root)
    return clean(root, a.lane, into, a.yes, a.idle) if a.lane else listing(root, into, a.idle)


if __name__ == "__main__":
    sys.exit(main())
