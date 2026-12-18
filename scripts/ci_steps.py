#!/usr/bin/env python3
"""The `run:` steps of the CI workflow, as data. One parser for check-all.sh and check-lane.sh,
so neither drifts from .github/workflows/lean_action_ci.yml.

  ci_steps.py WORKFLOW OUTDIR      write step-NN.sh (the command), step-NN.name and step-NN.slow
                                   for each step (what check-all.sh reads)

As a module: `steps(path)` -> [{"n", "job", "name", "cmd", "slow"}]. The Lean job and the
`git fetch` step are CI-only and left out. Standard library only.
"""
import re
import sys
from pathlib import Path


def steps(path):
    text = Path(path).read_text().split("\n")
    out, job, name, i = [], None, None, 0
    while i < len(text):
        line = text[i]
        i += 1
        m = re.match(r"^  ([A-Za-z0-9_-]+):\s*$", line)
        if m:
            job = m.group(1)
        m = re.match(r"^\s*- name:\s*(.*)$", line)
        if m:
            name = m.group(1).strip()
        elif re.match(r"^\s*- uses:", line):
            name = None
        m = re.match(r"^(\s*)(?:- )?run:\s*(.*)$", line)
        if not m:
            continue
        indent, rest = len(m.group(1)), m.group(2).strip()
        if rest in ("|", ">", "|-"):
            block = []
            while i < len(text) and (not text[i].strip() or len(text[i]) - len(text[i].lstrip()) > indent):
                block.append(text[i])
                i += 1
            cmd = "\n".join(l[indent + 2:] if l.strip() else "" for l in block).strip("\n")
        else:
            cmd = rest
        if job == "verify-lean" or cmd.startswith("git fetch"):
            name = None
            continue
        words = [w for w in cmd.split("\n")[0].split() if not re.match(r"^[A-Z_]+=", w)]
        label = (name or " ".join(words[:4])).replace("|", "/")
        slow = bool(re.search(r"cargo test --workspace|--target wasm32", cmd))
        out.append({"n": len(out) + 1, "job": job, "name": label, "cmd": cmd, "slow": slow})
        name = None
    return out


def main(argv):
    path, out = argv
    for s in steps(path):
        base = f"{out}/step-{s['n']:02d}"
        open(base + ".sh", "w").write("set -e\n" + s["cmd"] + "\n")
        open(base + ".name", "w").write(s["name"])
        open(base + ".slow", "w").write("1" if s["slow"] else "0")


if __name__ == "__main__":
    main(sys.argv[1:])
