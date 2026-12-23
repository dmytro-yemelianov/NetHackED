#!/usr/bin/env python3
"""The one place that names the C NetHack version the port follows.

Every script that reads the C tree or the data folder takes the path from here:

  tree(root)      the C tree: $NETHACK_SRC, else <root>/NetHack-5.0.0 (the link in the repo root); when
                  <root>/upstream/patches/ holds upstream fixes (scripts/upstream.py), a read-only copy
                  of that tree with them applied, made once in ~/.cache/nethacked-upstream/trees
  version(tree)   (major, minor, patch) from the tree's include/patchlevel.h, or None
  data_name(tree) `nethack-<major>.<minor>` from that version; the default when the tree is absent
  data_dir(root)  <root>/data/<data_name>
  tag(tree)       the GitHub tag of the release: NetHack-<major>.<minor>.<patch>_Released

Shell scripts ask the command line: `python3 scripts/nhversion.py tree|data|data-name|tag [--root R]`.
To move the port to another release, set NETHACK_SRC to its tree (scripts/plan/upstream_diff.py lists
the work); the default below changes only with the owner's decision to move (docs/workflow.md).
"""
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_TREE = "NetHack-5.0.0"  # the link in the repository root to the C tree the port follows
DEFAULT_DATA = "nethack-5.0"  # data/<this>: the tables read from the default tree


def cache():
    """The folder of upstream's mirror and of the patched trees."""
    return Path(os.environ.get("NETHACKED_UPSTREAM") or Path.home() / ".cache" / "nethacked-upstream")


def series(root=None):
    """The upstream fixes the branch at `root` follows, in the order they apply."""
    return sorted((Path(root or ROOT) / "upstream" / "patches").glob("*.patch"))


def patched(base, patches):
    """A read-only copy of the tree `base` with `patches` applied; made once for each series."""
    base = Path(base).resolve()
    key = hashlib.sha256(str(base).encode())
    for p in patches:
        key.update(Path(p).read_bytes())
    name = f"{base.name}+{len(patches)}-{key.hexdigest()[:12]}"
    out = cache() / "trees" / name
    if out.is_dir():
        return out
    out.parent.mkdir(parents=True, exist_ok=True)
    tmp = Path(tempfile.mkdtemp(prefix=".tmp-", dir=out.parent))
    try:
        new = tmp / name
        shutil.copytree(base, new, symlinks=True, ignore=shutil.ignore_patterns(".git", DEFAULT_TREE))
        for p in [new, *new.rglob("*")]:
            if not p.is_symlink():
                p.chmod(p.stat().st_mode | 0o200)
        for p in patches:
            r = subprocess.run(["patch", "-s", "-f", "-p1", "-F0", "-i", str(Path(p).resolve())], cwd=new,
                               capture_output=True, text=True)
            if r.returncode:
                raise SystemExit(f"nhversion: {Path(p).name} does not apply to {base.name}:\n{r.stdout}{r.stderr}")
        (new / ".nethacked-tree").write_text(name + "\n")  # scripts/oracle/build.sh stamps its copy with it
        for p in new.rglob("*"):
            if not p.is_symlink():
                p.chmod(p.stat().st_mode & ~0o222)
        try:
            new.rename(out)
        except OSError:
            if not out.is_dir():  # another process made it first: the same tree
                raise
    finally:
        for p in [tmp, *tmp.rglob("*")]:
            if p.is_dir() and not p.is_symlink():
                p.chmod(p.stat().st_mode | 0o700)
        shutil.rmtree(tmp)
    return out


def tree(root=None):
    """The C tree: $NETHACK_SRC, else the default link under `root` with the branch's upstream fixes."""
    if os.environ.get("NETHACK_SRC"):
        return Path(os.environ["NETHACK_SRC"])
    base = Path(root or ROOT) / DEFAULT_TREE
    fixes = series(root)
    return patched(base, fixes) if fixes and base.is_dir() else base


def version(src):
    """(major, minor, patch) from `include/patchlevel.h` of the tree at `src`, or None."""
    try:
        text = (Path(src) / "include" / "patchlevel.h").read_text(errors="replace")
    except OSError:
        return None
    got = []
    for name in ("VERSION_MAJOR", "VERSION_MINOR", "PATCHLEVEL"):
        m = re.search(rf"^\s*#\s*define\s+{name}\s+(\d+)", text, re.M)
        if not m:
            return None
        got.append(int(m.group(1)))
    return tuple(got)


def data_name(src=None, root=None):
    """The data folder's name for the tree: `nethack-<major>.<minor>`; the default without a tree."""
    v = version(src if src is not None else tree(root))
    return f"nethack-{v[0]}.{v[1]}" if v else DEFAULT_DATA


def data_dir(root=None, src=None):
    return Path(root or ROOT) / "data" / data_name(src, root)


def tag(src=None, root=None):
    v = version(src if src is not None else tree(root))
    return "NetHack-%d.%d.%d_Released" % v if v else DEFAULT_TREE + "_Released"


def main(argv):
    root = None
    args = list(argv)
    if "--root" in args:
        i = args.index("--root")
        root = args[i + 1]
        del args[i:i + 2]
    what = args[0] if args else ""
    out = {"tree": lambda: tree(root), "data": lambda: data_dir(root), "data-name": lambda: data_name(root=root),
           "tag": lambda: tag(root=root)}.get(what)
    if out is None:
        sys.exit("usage: nhversion.py [--root R] tree|data|data-name|tag")
    print(out())


if __name__ == "__main__":
    main(sys.argv[1:])
