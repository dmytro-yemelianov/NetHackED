#!/usr/bin/env python3
"""Which hunks of rnglog.patch do not apply to a C tree, and in which C function?

usage: patch_report.py <tree> <patch> [--index logic-index.json]

build.sh runs it on the copy of a new NetHack tree before it applies the patch, so a new release
that moved a line the kit patches is reported hunk by hunk instead of as one failed `patch`.
Each hunk is tried alone with `patch --dry-run` (the tree is not changed); a hunk that applies alone
but not in sequence, and a file the tree no longer has, are named too. The function of a hunk is the
one of the logic index (the tree the patch was made for) that holds its first changed line, else
the C function of the `@@` line of the patch. Exit 0 when the whole patch applies, 1 when not.
Standard library only.
"""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)

HUNK = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@ ?(.*)$")


def split_patch(text):
    """-> [(path, header lines, [(old_start, old_len, heading, [lines])])] for a -p1 unified patch."""
    files, cur, hunk = [], None, None
    for ln in text.split("\n"):
        if ln.startswith("--- ") and not (hunk and _in_hunk(hunk)):
            hunk = None
            cur = {"head": [ln], "hunks": []}
            files.append(cur)
        elif cur is not None and ln.startswith("+++ ") and len(cur["head"]) == 1:
            cur["head"].append(ln)
            cur["path"] = ln[4:].split("\t")[0].split("/", 1)[-1]
        elif cur is not None and (m := HUNK.match(ln)):
            hunk = [int(m.group(1)), int(m.group(2) or 1), m.group(5).strip(), [ln]]
            cur["hunks"].append(hunk)
        elif hunk is not None:
            hunk[3].append(ln)
    return [(f["path"], f["head"], [tuple(h) for h in f["hunks"]]) for f in files if "path" in f]


def _in_hunk(hunk):
    """True while the hunk still wants lines: its old and new counts are not yet used up."""
    m = HUNK.match(hunk[3][0])
    old, new = int(m.group(2) or 1), int(m.group(4) or 1)
    for ln in hunk[3][1:]:
        if ln.startswith("\\"):
            continue
        if ln.startswith("-"):
            old -= 1
        elif ln.startswith("+"):
            new -= 1
        else:
            old -= 1
            new -= 1
    return old > 0 or new > 0


def function_of(index, path, line, length, heading, lines=()):
    """The mechanics function (logic index) whose first line the hunk shows, else the one that holds the hunk's lines
    in the old tree (off by what the taken fixes moved), else the `@@` heading."""
    name = path.split("/", 1)[-1] if path.startswith("src/") else None
    if index and name:
        known = {f["name"] for f in index["functions"] if f["file"] == name}
        for ln in lines:
            m = re.match(r"[ -](\w+)\(", ln)
            if m and m.group(1) in known:
                return m.group(1)
        for f in index["functions"]:
            if f["file"] == name and f["line"] <= line + max(length - 1, 0) and line <= f["end"]:
                return f["name"]
    m = re.search(r"(\w+)\s*\(", heading)
    return m.group(1) if m else None


def dry_run(tree, patch_text):
    with tempfile.NamedTemporaryFile("w", suffix=".patch") as f:
        f.write(patch_text)
        f.flush()
        p = subprocess.run(["patch", "--dry-run", "-s", "-p1", "-d", str(tree), "-i", f.name],
                           capture_output=True, text=True)
    return p.returncode == 0, (p.stdout + p.stderr).strip()


def report(tree, patch_path, index=None):
    """-> [message] of the hunks that do not apply (empty: the patch applies)."""
    tree = Path(tree)
    text = Path(patch_path).read_text()
    out = []
    for path, head, hunks in split_patch(text):
        if head[0][4:].split("\t")[0].endswith("/dev/null") or (hunks and hunks[0][:2] == (0, 0)):
            continue  # a new file: nothing to apply to
        if not (tree / path).is_file():
            out.append(f"{path}: the file is not in the new tree ({len(hunks)} hunks)")
            continue
        for n, (start, length, heading, lines) in enumerate(hunks, 1):
            ok, msg = dry_run(tree, "\n".join(head + lines) + "\n")
            if not ok:
                fn = function_of(index, path, start, length, heading, lines)
                where = f" in {fn}" if fn else ""
                out.append(f"{path}: hunk {n} (old line {start}){where} does not apply: "
                           + (msg.splitlines()[0] if msg else "patch failed"))
    if not out:
        ok, msg = dry_run(tree, text)
        if not ok:
            out.append("every hunk applies alone, but the patch does not apply in sequence: "
                       + (msg.splitlines()[0] if msg else "patch failed"))
    return out


def main(argv):
    idx = nhv.data_dir(ROOT) / "logic-index.json"
    args = list(argv)
    if "--index" in args:
        i = args.index("--index")
        idx = Path(args[i + 1])
        del args[i:i + 2]
    if len(args) != 2:
        sys.exit("usage: patch_report.py <tree> <patch> [--index FILE]")
    index = json.loads(idx.read_text()) if idx.is_file() else None
    bad = report(args[0], args[1], index)
    for b in bad:
        print(f"rnglog.patch: {b}", file=sys.stderr)
    if bad:
        print(f"patch_report: {len(bad)} problem(s); fix each hunk (scripts/oracle/mkpatch.sh) and run build.sh again",
              file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
