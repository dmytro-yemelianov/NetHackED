#!/usr/bin/env python3
"""Find work that two lanes did twice, before the merge.

  lane_collisions.py <base> <branch> <branch>... [--repo DIR]

For each pair of branches it takes what each added since their merge base
(`git diff <merge-base> <branch> -- crates`, product code only: no `tests/`
directories, no `tests.rs`, `*_tests.rs`, `test_*.rs`, nothing inside a
`#[cfg(test)]` module). Commits the two branches share are therefore not
counted. `<base>` is the common ancestor the lanes started from; it is used for
branches whose merge base with another cannot be told, and printed in the header.

Prints, in this order:
  (a) a `// C: <file>.c <function>` marker added on two branches;
  (b) an inherent method or a free function of the same name added on two
      branches in the same crate (names such as `new`, `fmt`, `default` are
      ignored);
  (c) the same marker or function name added twice on ONE branch since the base
      (the second copy came in with a commit the other lane shared, so (a) and (b)
      do not see it: `mshot_xname`, `wand_is_nodir` at gate 1);
  trial merges: `git merge-tree --write-tree` of each pair and the files that
      conflict (nothing is checked out or changed; only unreferenced objects are
      written).

Exit codes: 0 nothing in (a), (b) or (c); 1 something there; 2 usage or git error.
Output is deterministic. Standard library only.
"""
import argparse
import itertools
import re
import subprocess
import sys

MARKER_RE = re.compile(r"//[/!]?\s*C:\s*([\w./-]+\.c)\s+([A-Za-z_]\w*)")
FN_RE = re.compile(r"^(\s*)(?:pub(?:\([^)]*\))?\s+)?(?:const\s+|async\s+|unsafe\s+)*fn\s+([A-Za-z_]\w*)")
IMPL_RE = re.compile(r"^\s*(?:unsafe\s+)?impl\b(?:<[^{]*?>)?\s*([^{]*?)\s*(?:where\b.*)?\{?\s*$")
IGNORED = {
    "new", "default", "fmt", "from", "into", "eq", "ne", "cmp", "partial_cmp", "hash", "clone", "drop",
    "len", "is_empty", "get", "set", "main", "next", "deref", "as_ref", "try_from", "from_str", "serialize",
    "deserialize", "build", "run", "init", "iter", "reset", "name", "kind", "add", "sub", "index", "write", "read",
}
SKIP_START = ("}", ")", "]", "where", "#", "//", "->", "|")


def fail(msg):
    print(f"lane_collisions.py: {msg}", file=sys.stderr)
    sys.exit(2)


class Repo:
    def __init__(self, path):
        self.path = path
        self.blobs = {}

    def git(self, *args, ok=(0,)):
        r = subprocess.run(["git", "-C", self.path, *args], capture_output=True, text=True)
        if r.returncode not in ok:
            fail(f"git {' '.join(args)}: {r.stderr.strip()}")
        return r

    def rev(self, name):
        return self.git("rev-parse", "--verify", "--quiet", name + "^{commit}").stdout.strip()

    def file(self, rev, path):
        key = (rev, path)
        if key not in self.blobs:
            r = subprocess.run(["git", "-C", self.path, "show", f"{rev}:{path}"], capture_output=True, text=True)
            self.blobs[key] = r.stdout.splitlines() if r.returncode == 0 else []
        return self.blobs[key]


def is_test_path(path):
    name = path.rsplit("/", 1)[-1]
    return ("/tests/" in path or "/benches/" in path or name == "tests.rs"
            or name.endswith("_tests.rs") or name.startswith("test_"))


def indent_of(line):
    return len(line) - len(line.lstrip(" "))


def context(lines, idx):
    """Where the fn at lines[idx] lives: ('test'|'nested'|'trait'|'free'|'impl:<Type>')."""
    n = indent_of(lines[idx])
    if n == 0:
        return "free"
    kind = None
    j = idx - 1
    while j >= 0 and n > 0:
        line = lines[j]
        s = line.strip()
        if not s or s.startswith(SKIP_START) or indent_of(line) >= n:
            j -= 1
            continue
        n = indent_of(line)
        m = re.match(r"mod\s+\w+", s) or re.match(r"pub(?:\([^)]*\))?\s+mod\s+\w+", s)
        if m:
            prev = lines[j - 1].strip() if j > 0 else ""
            if "cfg(test)" in prev or re.match(r"(pub\s+)?mod\s+tests?\b", s):
                return "test"
        elif re.match(r"(pub(\([^)]*\))?\s+)?(const\s+|async\s+|unsafe\s+)*fn\b", s):
            return "nested"
        elif re.match(r"(pub(\([^)]*\))?\s+)?(unsafe\s+)?trait\b", s):
            return "trait"
        else:
            im = IMPL_RE.match(line)
            if im and s.startswith(("impl", "unsafe impl")):
                body = im.group(1)
                if re.search(r"\bfor\b", body):
                    return "trait"
                kind = "impl:" + body.strip()
        j -= 1
    return kind or "free"


def added(repo, mb, branch):
    """[(path, line_no, text)] of product-code lines `branch` added since `mb`."""
    out = repo.git("diff", "--no-color", "-U0", "--no-renames", mb, branch, "--", "crates").stdout
    path, ln, res = None, 0, []
    for line in out.splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("@@"):
            m = re.match(r"@@ -\S+ \+(\d+)", line)
            ln = int(m.group(1)) if m else 0
        elif line.startswith("+") and not line.startswith("+++") and path:
            if path.endswith(".rs") and not is_test_path(path):
                res.append((path, ln, line[1:]))
            ln += 1
    return res


def scan(repo, branch, rows):
    """(markers, fns): markers {(cfile, func): (path, ln)}; fns {(crate, name): (path, ln, where)}."""
    markers, fns, twice = {}, {}, []
    for path, ln, text in rows:
        lines = repo.file(branch, path)
        if ln - 1 >= len(lines) or lines[ln - 1] != text:
            continue
        m = MARKER_RE.search(text)
        if m and (m.group(1), m.group(2)) not in markers:
            if context_ok(lines, ln - 1):
                markers[(m.group(1), m.group(2))] = (path, ln)
        f = FN_RE.match(text)
        if f and f.group(2) not in IGNORED:
            where = context(lines, ln - 1)
            if where in ("test", "nested", "trait"):
                continue
            crate = path.split("/")[1] if path.startswith("crates/") else path
            if (crate, f.group(2)) in fns:
                old = fns[(crate, f.group(2))]
                if old[0] != path:
                    twice.append((f"{crate} {f.group(2)}", old[:2], (path, ln)))
            else:
                fns[(crate, f.group(2))] = (path, ln, where)
    return markers, fns, twice


def context_ok(lines, idx):
    """A marker comment line is product code unless it sits inside a test module."""
    n = indent_of(lines[idx])
    for j in range(idx - 1, -1, -1):
        s = lines[j].strip()
        if not s or indent_of(lines[j]) >= n and n > 0:
            continue
        if re.match(r"(pub\s+)?mod\s+tests?\b", s):
            return False
        if n == 0:
            break
        n = indent_of(lines[j])
    return True


def trial_merge(repo, a, b):
    r = repo.git("merge-tree", "--write-tree", "--name-only", "--no-messages", a, b, ok=(0, 1))
    if r.returncode == 0:
        return []
    names = []
    for line in r.stdout.splitlines()[1:]:
        if not line.strip():
            break
        names.append(line.strip())
    return sorted(set(names))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("base")
    ap.add_argument("branches", nargs="+")
    ap.add_argument("--repo", default=".")
    a = ap.parse_args()
    if len(a.branches) < 2:
        fail("need at least two branches")
    repo = Repo(a.repo)
    base = repo.rev(a.base) or fail(f"unknown base {a.base}")
    revs = {}
    for b in a.branches:
        revs[b] = repo.rev(b) or fail(f"unknown branch {b}")

    dup_markers, dup_fns, merges, own = [], [], [], []
    for b in a.branches:
        own += [(b, *t) for t in scan(repo, revs[b], added(repo, base, revs[b]))[2]]
    print(f"base {a.base} ({base[:7]}); branches: " + ", ".join(f"{b} ({revs[b][:7]})" for b in a.branches))
    for x, y in itertools.combinations(a.branches, 2):
        mb = repo.git("merge-base", revs[x], revs[y]).stdout.strip() or base
        mx, fx, _ = scan(repo, revs[x], added(repo, mb, revs[x]))
        my, fy, _ = scan(repo, revs[y], added(repo, mb, revs[y]))
        for k in sorted(set(mx) & set(my)):
            dup_markers.append((k, x, mx[k], y, my[k]))
        for k in sorted(set(fx) & set(fy)):
            dup_fns.append((k, x, fx[k], y, fy[k]))
        merges.append((x, y, trial_merge(repo, revs[x], revs[y])))

    print("\n(a) the same `// C:` marker added on two branches")
    for (cf, fn), x, px, y, py in dup_markers:
        print(f"  {cf} {fn}: {x} {px[0]}:{px[1]} | {y} {py[0]}:{py[1]}")
    if not dup_markers:
        print("  none")
    print("\n(b) a method or free function of the same name added on two branches in one crate")
    for (crate, name), x, fx, y, fy in dup_fns:
        print(f"  {crate} {name}: {x} {fx[0]}:{fx[1]} ({fx[2]}) | {y} {fy[0]}:{fy[1]} ({fy[2]})")
    if not dup_fns:
        print("  none")
    print("\n(c) added twice on one branch since the base (second copy shared with another lane)")
    seen = set()
    for b, key, p1, p2 in own:
        if (b, key, p1, p2) not in seen:
            seen.add((b, key, p1, p2))
            print(f"  {key}: {b} {p1[0]}:{p1[1]} | {p2[0]}:{p2[1]}")
    if not own:
        print("  none")
    print("\ntrial merges (git merge-tree --write-tree)")
    for x, y, files in merges:
        print(f"  {x} + {y}: " + ("clean" if not files else f"{len(files)} conflicting file(s)"))
        for f in files:
            print(f"    {f}")
    sys.exit(1 if dup_markers or dup_fns or own else 0)


if __name__ == "__main__":
    main()
