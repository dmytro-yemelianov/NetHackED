#!/usr/bin/env python3
"""Which milestone is current, and which branch is the trunk, read from the repository.

The plans and specs name their milestone in the file name: `2026-12-11-m4-identification.md`,
`2026-12-13-m5a-monsters-design.md` (a milestone shipped in parts has a letter after the number).
The current milestone is the newest number among the plan and spec files, so a new milestone needs
no edit in any tool. The trunk is the branch checked out in the main checkout (the first entry of
`git worktree list`).

  milestones.py --current       the current milestone number, `m5`
  milestones.py --files         the plans and specs of the current milestone, one path per line
  milestones.py --plans         every plan of milestone 2 and later, oldest first (what call_clusters reads)
  milestones.py --trunk         the trunk branch

Standard library only.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLAN_DIR = Path("docs/superpowers/plans")
SPEC_DIR = Path("docs/superpowers/specs")
MILESTONE_RE = re.compile(r"-m(\d+)([a-z]?)-")
FIRST_PLAN_MILESTONE = 2   # M1 is older than the logic map; the call clusters start at M2


def parse(name):
    """`2026-12-13-m5a-monsters.md` -> (5, "a"); None when the name has no milestone."""
    m = MILESTONE_RE.search(Path(name).name)
    return (int(m.group(1)), m.group(2)) if m else None


def _files(root, folder):
    return sorted((p for p in (Path(root) / folder).glob("*.md") if parse(p.name)),
                  key=lambda p: (parse(p.name), p.name))


def plans(root=ROOT, first=FIRST_PLAN_MILESTONE):
    return [p for p in _files(root, PLAN_DIR) if parse(p.name)[0] >= first]


def current(root=ROOT):
    """The newest milestone number among the plan and spec files, or None."""
    nums = [parse(p.name)[0] for d in (PLAN_DIR, SPEC_DIR) for p in _files(root, d)]
    return max(nums) if nums else None


def current_files(root=ROOT):
    """The plans and specs of the current milestone, all its parts; a spec without a plan is fine."""
    n = current(root)
    return [p for d in (PLAN_DIR, SPEC_DIR) for p in _files(root, d) if parse(p.name)[0] == n]


def trunk(root=ROOT):
    """The branch of the main checkout. Exits with a message when it has none (detached HEAD)."""
    p = subprocess.run(["git", "-C", str(root), "worktree", "list", "--porcelain"], capture_output=True, text=True)
    m = re.search(r"^branch refs/heads/(.*)$", p.stdout.split("\n\n")[0], re.M)
    if not m:
        sys.exit("the main checkout has no branch (detached HEAD, or not a git repository): pass --trunk BRANCH")
    return m.group(1)


def main(argv):
    root = ROOT
    if "--current" in argv:
        n = current(root)
        print(f"m{n}" if n is not None else "")
    elif "--files" in argv:
        print("\n".join(str(p.relative_to(root)) for p in current_files(root)))
    elif "--plans" in argv:
        print("\n".join(str(p.relative_to(root)) for p in plans(root)))
    elif "--trunk" in argv:
        print(trunk(root))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
