#!/usr/bin/env python3
"""What a gate did to the tests, and what its cards cost: Markdown on stdout.

Usage:
  gate_metrics.py PREVIOUS_GATE_TAG HEAD [--test-log FILE] [--plan PLAN] [--subagents DIR] [--root DIR]

- Tests at both refs: the count of `#[test]` and `#[ignore` in the `*.rs` files.
- Tests removed and tests ignored between the two refs, by name, with the commit that did it. A test that
  one commit removes from a file and adds to another is moved, not removed.
- With --test-log (the output of `cargo test`): the failing tests grouped by test binary, the ten slowest
  binaries with their time and test count, the total time, and the agreement lines that trace tests print
  (`<name>: N calls, M agreed`).
- The runs of `scripts/check-all.sh`: the stamps in `<git common dir>/nethacked-checked/<sha>` (written by
  a run in which every step passed; the first line is the date, the others the steps, a step with `NNs`
  carries its time). Nothing is printed when there are none.
- With --plan: the C lines of each card (`engine_map.py --size --card`) and the stubs left per card
  (`stubs.py`); with --subagents too, the output tokens and the dollars (list prices of pipeline_metrics.py) of each agent per C line of the cards in its name.
"""

import argparse
import collections
import datetime as dt
import importlib.util
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TEST_ATTR = re.compile(r"#\[test\]|#\[tokio::test|#\[rstest")
IGNORE_ATTR = re.compile(r"#\[ignore")
FN = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)")


def git(root, *args):
    return subprocess.run(["git", "-C", root, *args], capture_output=True, text=True, check=True).stdout


def count_at(root, ref):
    """(#[test] count, #[ignore count) over the `*.rs` files at `ref`."""
    out = {}
    for key, pat in (("test", r"#\[test\]"), ("ignore", r"#\[ignore")):
        r = subprocess.run(["git", "-C", root, "grep", "-h", "-c", "-E", pat, ref, "--", "*.rs"],
                           capture_output=True, text=True)
        out[key] = sum(int(x.rsplit(":", 1)[-1]) for x in r.stdout.split() if x.rsplit(":", 1)[-1].isdigit())
    return out["test"], out["ignore"]


def tests_in(text):
    """(test names, ignored test names) of one `.rs` file: a `fn` after a `#[test]` attribute."""
    tests, ignored = set(), set()
    is_test = is_ign = False
    for line in text.splitlines():
        st = line.strip()
        if TEST_ATTR.search(st):
            is_test = True
        if IGNORE_ATTR.search(st):
            is_ign = True
        m = FN.search(st)
        if m and not st.startswith("//"):
            if is_test:
                tests.add(m.group(1))
                if is_ign:
                    ignored.add(m.group(1))
            is_test = is_ign = False
        elif st and not st.startswith(("#[", "//", "///")):
            is_test = is_ign = False
    return tests, ignored


def show(root, rev, path):
    r = subprocess.run(["git", "-C", root, "show", f"{rev}:{path}"], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else ""


def between(root, prev, head):
    """[(sha, subject, removed [(file, name)], ignored [(file, name)])] for each commit of prev..head that
    removes or ignores a test. A test that a commit removes from one file and has in another is moved."""
    out = []
    revs = git(root, "rev-list", "--reverse", "--no-merges", "--format=%h%x02%s", f"{prev}..{head}")
    commits = [ln.split("\x02", 1) for ln in revs.splitlines() if "\x02" in ln]
    full = git(root, "rev-list", "--reverse", "--no-merges", f"{prev}..{head}").split()
    for (sha, subject), fh in zip(commits, full):
        files = git(root, "diff-tree", "--root", "-r", "--no-renames", "--no-commit-id", "--name-only", fh,
                    "--", "*.rs").split()
        removed, ignored, now = [], [], set()
        for f in files:
            old_t, old_i = tests_in(show(root, fh + "^", f))
            new_t, new_i = tests_in(show(root, fh, f))
            removed += [(f, n) for n in sorted(old_t - new_t)]
            ignored += [(f, n) for n in sorted(new_i - old_i)]
            now |= new_t
        removed = [(f, n) for f, n in removed if n not in now]
        if removed or ignored:
            out.append((sha, subject, removed, ignored))
    return out


RUNNING = re.compile(r"^\s*Running (.+?) \((?:[^)]*/)?([^/)]+?)(?:-[0-9a-f]{8,})?\)\s*$")
DOC = re.compile(r"^\s*Doc-tests (\S+)")
RESULT = re.compile(r"test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored;.*?finished in ([\d.]+)s")
TEST_LINE = re.compile(r"^test (\S+) \.\.\. (FAILED)")
AGREE = re.compile(r"^\s*(\S[^:]*?): (\d+) calls, (\d+) agreed")


def parse_log(text):
    """Per binary: {name, tests, failed [names], secs}; and the agreement lines."""
    bins, cur, agree = [], None, []
    for line in text.splitlines():
        m = RUNNING.match(line)
        d = DOC.match(line)
        if m or d:
            cur = {"name": (m.group(2) if m else "doc-tests " + d.group(1)), "label": m.group(1) if m else "",
                   "tests": 0, "failed": [], "secs": 0.0}
            bins.append(cur)
            continue
        if cur is not None:
            t = TEST_LINE.match(line)
            if t:
                cur["failed"].append(t.group(1))
            r = RESULT.search(line)
            if r:
                cur["tests"] = int(r.group(2)) + int(r.group(3)) + int(r.group(4))
                cur["secs"] = float(r.group(5))
        a = AGREE.match(line)
        if a:
            agree.append((a.group(1), int(a.group(2)), int(a.group(3))))
    return bins, agree


def log_section(text):
    bins, agree = parse_log(text)
    out = []
    total = sum(b["secs"] for b in bins)
    ntests = sum(b["tests"] for b in bins)
    failing = [b for b in bins if b["failed"]]
    out.append("## The test log\n")
    out.append(f"{len(bins)} test binaries, {ntests} tests, {total:.0f} s in all "
               f"(the sum of the binaries' own times).\n")
    out.append("### Failing tests by binary\n")
    if not failing:
        out.append("none\n")
    for b in failing:
        out.append(f"- `{b['name']}` ({len(b['failed'])}): " + ", ".join(f"`{n}`" for n in b["failed"]))
    out.append("")
    out.append("### The ten slowest binaries\n")
    out.append("| binary | seconds | tests | share of the total |")
    out.append("|---|---:|---:|---:|")
    for b in sorted(bins, key=lambda b: -b["secs"])[:10]:
        out.append(f"| `{b['name']}` | {b['secs']:.1f} | {b['tests']} | {b['secs'] / total:.0%} |"
                   if total else f"| `{b['name']}` | {b['secs']:.1f} | {b['tests']} | |")
    out.append("")
    if agree:
        out.append("### Agreement of the trace tests\n")
        out.append("| trace | calls | agreed | share |")
        out.append("|---|---:|---:|---:|")
        for name, calls, ag in agree:
            out.append(f"| {name} | {calls} | {ag} | {ag / calls:.0%} |" if calls else f"| {name} | 0 | {ag} | |")
        out.append("")
    return "\n".join(out), bins, agree


def stamps(root):
    """The check-all.sh runs of K1's stamps: [(sha, when, steps, seconds)] by date."""
    common = git(root, "rev-parse", "--git-common-dir").strip()
    d = os.path.join(root if not os.path.isabs(common) else "", common, "nethacked-checked")
    if not os.path.isdir(d):
        return []
    rows = []
    for sha in os.listdir(d):
        p = os.path.join(d, sha)
        try:
            with open(p) as f:
                lines = [x.strip() for x in f.read().splitlines() if x.strip()]
        except OSError:
            continue
        when = dt.datetime.fromtimestamp(os.path.getmtime(p)).isoformat(timespec="minutes")
        if lines and re.match(r"\d{4}-\d\d-\d\d", lines[0]):
            when, lines = lines[0], lines[1:]
        secs = sum(float(m.group(1)) for x in lines for m in [re.search(r"\b(\d+(?:\.\d+)?)\s*s\b", x)] if m)
        rows.append((sha[:8], when, len(lines), secs))
    return sorted(rows, key=lambda r: r[1])


def stamps_section(root):
    rows = stamps(root)
    if not rows:
        return ""
    out = ["## Runs of check-all.sh (the stamps)\n", "| commit | when | steps | seconds |", "|---|---|---:|---:|"]
    out += [f"| {s} | {w} | {n} | {t:.0f} |" for s, w, n, t in rows]
    return "\n".join(out) + "\n"


def run_tool(root, *args):
    r = subprocess.run([sys.executable, os.path.join(root, "scripts", "plan", *args[:1]), *args[1:]],
                       capture_output=True, text=True, cwd=root)
    return r.stdout


def card_ids(plan_text):
    return re.findall(r"^### Task ([A-Za-z0-9-]+):", plan_text, re.M)


def card_lines(root, plan, card):
    """C lines of one card by engine_map.py --size; 0 when the card ports no C function."""
    out = run_tool(root, "engine_map.py", "--size", "--card", card, "--plan", plan)
    m = re.search(rf"^\|\s*{re.escape(card)}\s*\|\s*(\d+)\s*\|\s*(\d+)\s*\|", out, re.M)
    return int(m.group(2)) if m else 0


def stubs_left(root, plan):
    left = collections.Counter()
    for line in run_tool(root, "stubs.py", "--plan", plan).splitlines():
        p = line.split()
        if len(p) >= 2 and p[1] in ("stub", "MISSING", "UNLISTED"):
            left[p[0]] += 1
    return left


def outcome_section(root, plan, subdir):
    path = plan if os.path.isabs(plan) else os.path.join(root, plan)
    with open(path) as f:
        cards = card_ids(f.read())
    lines = {c: card_lines(root, plan, c) for c in cards}
    stubs = stubs_left(root, plan)
    out = ["## Outcome per card\n", "| card | C lines | stubs left |", "|---|---:|---:|"]
    out += [f"| {c} | {lines[c]} | {stubs.get(c, 0)} |" for c in cards if lines[c] or stubs.get(c)]
    out.append("")
    if subdir:
        spec = importlib.util.spec_from_file_location("pipeline_metrics", os.path.join(HERE, "pipeline_metrics.py"))
        pm = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(pm)
        out += ["### Tokens per C line, by agent\n", "| agent | cards | C lines | output k | tokens per C line | $ | $ per 1,000 C lines |",
                "|---|---|---:|---:|---:|---:|---:|"]
        known = set(cards)
        for r in sorted(pm.collect(subdir, main=False), key=lambda r: r["start"]):
            ids = [c for c in re.findall(r"\b[A-Z][A-Za-z0-9]*\d[a-z]?\b", r["desc"]) if c in known]
            n = sum(lines[c] for c in dict.fromkeys(ids))
            if not ids or not n:
                continue
            out.append(f"| {r['desc']} | {','.join(dict.fromkeys(ids))} | {n} | {r['output_tokens'] / 1e3:.0f} | "
                       f"{r['output_tokens'] / n:.0f} | {r['dollars']:.1f} | {1000 * r['dollars'] / n:.1f} |")
        out.append("")
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("prev")
    ap.add_argument("head")
    ap.add_argument("--test-log")
    ap.add_argument("--plan")
    ap.add_argument("--subagents")
    ap.add_argument("--root", default=os.path.dirname(os.path.dirname(HERE)))
    a = ap.parse_args()
    root = a.root
    print(f"# Gate metrics: {a.prev}..{a.head}\n")
    t0, i0 = count_at(root, a.prev)
    t1, i1 = count_at(root, a.head)
    print("## Tests at both refs\n")
    print("| ref | `#[test]` | `#[ignore` |")
    print("|---|---:|---:|")
    print(f"| {a.prev} | {t0} | {i0} |")
    print(f"| {a.head} | {t1} | {i1} |")
    print(f"| change | {t1 - t0:+d} | {i1 - i0:+d} |\n")
    ch = between(root, a.prev, a.head)
    print("## Tests removed and ignored in between\n")
    removed = [(s, sub, f, n) for s, sub, rm, _ in ch for f, n in rm]
    ignored = [(s, sub, f, n) for s, sub, _, ig in ch for f, n in ig]
    print("Removed:" if removed else "Removed: none")
    for s, sub, f, n in removed:
        print(f"- `{n}` in `{f}`: {s} {sub}")
    print()
    print("Ignored:" if ignored else "Ignored: none")
    for s, sub, f, n in ignored:
        print(f"- `{n}` in `{f}`: {s} {sub}")
    print()
    agree = []
    if a.test_log:
        with open(a.test_log, errors="replace") as f:
            text, _, agree = log_section(f.read())
        print(text)
    st = stamps_section(root)
    if st:
        print(st)
    if a.plan:
        print(outcome_section(root, a.plan, a.subagents))


if __name__ == "__main__":
    main()
