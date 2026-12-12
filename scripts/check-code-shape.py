#!/usr/bin/env python3
"""Code-shape check: functions at most 60 lines, product files at most 500.

  check-code-shape.py --base origin/main [--worktree [--staged]]

Looks at the .rs and .js files in `git diff --name-only <base> HEAD` that exist at
HEAD and are not exempt (scripts/code-shape-exempt.txt). Two trees are compared, so
a shallow fetch of the base is enough. With --worktree the working tree is
compared instead of HEAD (for a check before committing; new files count). With
--staged only the files of `git diff --cached` are looked at (what the commit hook
does, so a stale base does not make it slow). Exit 0 ok, 1 a problem found, 2 an error
of the script itself (a missing base ref, no git).

A file over 500 lines fails when it is longer than at the base (new file: 0).
A function over 60 lines fails when it is longer than its own earlier version (same
file and name, longest if several) at the base. With none, it is compared with the
longest same-named function of the same crate (.js: directory) at the base that no
longer exists in its file at HEAD (a split moved it); otherwise it counts as 0. Standard library only.
"""
import argparse
import fnmatch
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
MAX_FILE, MAX_FN = 500, 60
START = {
    ".rs": re.compile(r'(?:pub(?:\([^)]*\))?\s+)?(?:(?:const|async|unsafe|extern\s+"C")\s+)*fn\s+(\w+)'),
    ".js": re.compile(r"(?:export\s+)?(?:async\s+)?function\s*\*?\s*(\w+)"),
}
STRING = r"\"(?:\\.|[^\"\\])*\""
LITERAL = {  # strings and characters; Rust lifetimes are not literals
    ".rs": re.compile(STRING + r"|'(?:\\u\{[0-9a-fA-F]+\}|\\.|[^'\\])'"),
    ".js": re.compile(STRING + r"|'(?:\\.|[^'\\])*'"),
}
COMMENT = ("//", "/*", "*")


class GitError(SystemExit):
    """A git command failed: exit 2, the message printed by main()."""

    def __init__(self, msg):
        super().__init__(2)
        self.msg = msg


def git(repo, *args):
    p = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)
    if p.returncode != 0:
        raise GitError(f"check-code-shape: git {' '.join(args)}: {p.stderr.strip()}")
    return p.stdout


def exempt_rules(path):
    rules = []
    for line in Path(path).read_text().splitlines():
        line = line.split("#", 1)[0].strip()
        if line:
            rules.append(line)
    return rules


def is_exempt(path, rules):
    return any(fnmatch.fnmatchcase(path, r) if "*" in r else path.startswith(r) for r in rules)


def functions(text, ext):
    """[(name, first line, last line)] of the functions in `text`."""
    lines = text.split("\n")
    found = []
    for i, raw in enumerate(lines):
        code = raw.lstrip()
        m = START[ext].match(code)
        if not m or code.startswith(COMMENT):
            continue
        end = body_end(lines, i, ext)
        if end is not None:
            found.append((m.group(1), i + 1, end + 1))
    return found


def body_end(lines, i, ext):
    """Index of the line that closes the function starting at line i, or None for a declaration."""
    depth, parens, opened = 0, 0, False
    for j in range(i, len(lines)):
        if lines[j].lstrip().startswith(COMMENT):
            continue
        for ch in LITERAL[ext].sub('""', lines[j]).split("//", 1)[0]:
            if ch in "([":
                parens += 1
            elif ch in ")]":
                parens -= 1
            elif ch == ";" and parens <= 0 and not opened:
                return None
            elif ch == "{":
                depth, opened = depth + 1, True
            elif ch == "}":
                depth -= 1
        if opened and depth <= 0:
            return j
    return None


def group(path):
    """The crate of a .rs file, the directory of a .js file."""
    parts = path.split("/")
    if path.endswith(".rs") and parts[0] == "crates" and len(parts) > 2:
        return "/".join(parts[:2])
    return "/".join(parts[:-1])


class Base:
    """Function lengths per file and name in a crate or directory at the base ref."""

    def __init__(self, repo, ref):
        self.repo, self.ref, self.cache = repo, ref, {}

    def files(self, path):
        """{file: {name: [lengths]}} of the crate (.js: directory) of `path` at the base."""
        key = group(path)
        if key not in self.cache:
            ext = Path(path).suffix
            names = git(self.repo, "ls-tree", "-r", "--name-only", self.ref, key or ".").split("\n")
            found = {}
            for n in names:
                if n.endswith(ext) and (ext == ".rs" or "/".join(n.split("/")[:-1]) == key):
                    per = found.setdefault(n, {})
                    for name, a, b in functions(git(self.repo, "show", f"{self.ref}:{n}"), ext):
                        per.setdefault(name, []).append(b - a + 1)
            self.cache[key] = found
        return self.cache[key]

    def allowed(self, path, name, read):
        """Length a function may keep: its own earlier version (same file and name), else
        the longest same-named function of the crate that no longer exists in its file
        (a split moved it here). Same-named functions that stay where they were do not count."""
        files = self.files(path)
        if name in files.get(path, {}):
            return max(files[path][name])
        best, ext = 0, Path(path).suffix
        for other, per in files.items():
            if other == path or name not in per:
                continue
            try:
                now = sum(1 for n, _, _ in functions(read(other), ext) if n == name)
            except (SystemExit, OSError):
                now = 0
            if now < len(per[name]):
                best = max(best, *per[name])
        return best

    def length(self, path):
        p = subprocess.run(["git", "-C", str(self.repo), "show", f"{self.ref}:{path}"],
                           capture_output=True, text=True)
        return len(p.stdout.splitlines()) if p.returncode == 0 else 0


def changed(repo, base, worktree, staged=False):
    if staged:
        names = git(repo, "diff", "--cached", "--name-only", "--diff-filter=ACMR").split("\n")
        return [n for n in names if n and (Path(repo) / n).is_file()], \
            lambda n: (Path(repo) / n).read_text(errors="replace")
    if not worktree:
        names = git(repo, "diff", "--name-only", base, "HEAD").split("\n")
        return [n for n in names if n and git(repo, "ls-tree", "--name-only", "HEAD", n).strip()], \
            lambda n: git(repo, "show", f"HEAD:{n}")
    names = git(repo, "diff", "--name-only", base).split("\n")
    names += git(repo, "ls-files", "--others", "--exclude-standard").split("\n")
    return [n for n in dict.fromkeys(names) if n and (Path(repo) / n).is_file()], \
        lambda n: (Path(repo) / n).read_text(errors="replace")


def check(base, repo=".", exempt=HERE / "code-shape-exempt.txt", worktree=False, staged=False):
    rules = exempt_rules(exempt) if Path(exempt).exists() else []
    names, read = changed(repo, base, worktree, staged)
    ref, problems = Base(repo, base), []
    for path in names:
        ext = Path(path).suffix
        if ext not in START or is_exempt(path, rules):
            continue
        text = read(path)
        size = len(text.splitlines())
        if size > MAX_FILE and size > ref.length(path):
            problems.append(f"{path}: {size} lines (over {MAX_FILE} and longer than at {base})")
        for name, a, b in functions(text, ext):
            if b - a + 1 > MAX_FN:
                allowed = ref.allowed(path, name, read)
                if b - a + 1 > allowed:
                    problems.append(f"{path}:{a}: fn {name} is {b - a + 1} lines (over {MAX_FN} and "
                                    f"longer than {allowed} at {base})")
    return problems


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--base", required=True)
    ap.add_argument("--repo", default=".")
    ap.add_argument("--exempt", default=str(HERE / "code-shape-exempt.txt"))
    ap.add_argument("--worktree", action="store_true", help="compare the working tree, not HEAD")
    ap.add_argument("--staged", action="store_true", help="only the staged files (with --worktree)")
    a = ap.parse_args(argv)
    try:
        problems = check(a.base, a.repo, a.exempt, a.worktree, a.staged)
    except GitError as e:
        print(e.msg, file=sys.stderr)
        return 2
    print("\n".join(problems) if problems else "code shape ok")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
