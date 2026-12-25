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
- A section "Merges": for each merge commit between the two refs, the files both of its sides changed since
  their merge base, and the files that recur in more than half of the merges.
- With --plan: the C lines of each card (`engine_map.py --size --card`) and the stubs left per card
  (`stubs.py`); with --subagents too, the output tokens and the dollars (list prices of pipeline_metrics.py) of each agent per C line of the cards in its name.
  An agent counts only in the plan's milestone (`m7a` of the plan's file name): its description starts with
  that name (`M7A batch ...`), or has none and it started between the two refs' commits. A repair or meet
  card (its title says repair, meet, review or findings; or it ports no C and a finding says it fixed it)
  is priced per closed finding, a finding counting when the commit its status names lies between the refs.
- The share of the recorded scenes of tests/oracle/magic/*.tsv that replay whole, per table, at both refs.
- With --plan: per review of the milestone (the GR sections of docs/findings.md at HEAD), its findings by
  severity and, with --subagents, its dollars and dollars per finding (gate_reviews.py).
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
QUIET_FAIL = re.compile(r"^(\S+) --- FAILED\s*$")
RUNNING_N = re.compile(r"^running \d+ tests?\s*$")
AGREE = re.compile(r"^\s*(\S[^:]*?): (\d+) calls, (\d+) agreed")


def parse_log(text):
    """Per binary: {name, tests, failed [names], ignored, secs}; and the agreement lines.

    A `cargo test -q -p nethacked-sim --test all` log has no `Running` line: the one binary is named
    "tests" and its failures come from the `<name> --- FAILED` lines of the quiet output.
    """
    bins, cur, agree = [], None, []

    def fresh(name, label=""):
        b = {"name": name, "label": label, "tests": 0, "failed": [], "ignored": 0, "secs": 0.0, "done": False}
        bins.append(b)
        return b

    for line in text.splitlines():
        m = RUNNING.match(line)
        d = DOC.match(line)
        if m or d:
            cur = fresh(m.group(2) if m else "doc-tests " + d.group(1), m.group(1) if m else "")
            continue
        if RUNNING_N.match(line) and (cur is None or cur["done"]):
            cur = fresh("tests")
        if cur is None and (TEST_LINE.match(line) or QUIET_FAIL.match(line) or RESULT.search(line)):
            cur = fresh("tests")
        if cur is not None:
            t = TEST_LINE.match(line) or QUIET_FAIL.match(line)
            if t and t.group(1) not in cur["failed"]:
                cur["failed"].append(t.group(1))
            r = RESULT.search(line)
            if r:
                cur["tests"] = int(r.group(2)) + int(r.group(3)) + int(r.group(4))
                cur["ignored"] = int(r.group(4))
                cur["secs"] = float(r.group(5))
                cur["done"] = True
        a = AGREE.match(line)
        if a:
            agree.append((a.group(1), int(a.group(2)), int(a.group(3))))
    return bins, agree


def log_section(text):
    bins, agree = parse_log(text)
    out = []
    total = sum(b["secs"] for b in bins)
    ntests = sum(b["tests"] for b in bins)
    nfailed = sum(len(b["failed"]) for b in bins)
    nignored = sum(b["ignored"] for b in bins)
    failing = [b for b in bins if b["failed"]]
    out.append("## The test log\n")
    out.append(f"{len(bins)} test binaries, {ntests} tests ({ntests - nfailed - nignored} passed, {nfailed} failed, "
               f"{nignored} ignored), {total:.0f} s in all (the sum of the binaries' own times).\n")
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


def stamp_steps(lines):
    """(steps, seconds or None) of a stamp's lines after the date.

    check-all.sh writes the table as one line, `k label PASS 12s | k label SKIP | ...` (the time is
    missing in older stamps and in a SKIP); an older stamp may also hold one step per line.
    """
    steps = [x.strip() for line in lines for x in line.split(" | ") if x.strip()]
    secs = [float(m.group(1)) for x in steps for m in [re.search(r"\b(\d+(?:\.\d+)?)\s*s$", x)] if m]
    return len(steps), (sum(secs) if secs else None)


def stamps(root):
    """The check-all.sh runs of K1's stamps: [(sha, when, steps, seconds or None)] by date."""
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
        n, secs = stamp_steps(lines)
        rows.append((sha[:8], when, n, secs))
    return sorted(rows, key=lambda r: r[1])


def stamps_section(root):
    rows = stamps(root)
    if not rows:
        return ""
    out = ["## Runs of check-all.sh (the stamps)\n", "| commit | when | steps | seconds |", "|---|---|---:|---:|"]
    out += [f"| {s} | {w} | {n} | {'%.0f' % t if t is not None else 'n/a'} |" for s, w, n, t in rows]
    if any(t is None for *_, t in rows):
        out += ["", "n/a: the stamp carries no time for its steps (stamps written before check-all.sh timed them)."]
    return "\n".join(out) + "\n"


def changed_files(root, base, tip):
    return set(git(root, "diff", "--name-only", f"{base}..{tip}").split("\n")) - {""}


def merges(root, prev, head):
    """[(sha, subject, [files both sides changed since their merge base])] of the merge commits of prev..head."""
    out = []
    for line in git(root, "log", "--merges", "--format=%H %P\t%s", f"{prev}..{head}").splitlines():
        left, subject = line.split("\t", 1)
        sha, *parents = left.split()
        if len(parents) < 2:
            continue
        base = git(root, "merge-base", parents[0], parents[1]).strip()
        both = changed_files(root, base, parents[0]) & changed_files(root, base, parents[1])
        out.append((sha[:8], subject, sorted(both)))
    return out


def merges_section(root, prev, head):
    ms = merges(root, prev, head)
    out = ["## Merges\n"]
    if not ms:
        return "\n".join(out + ["none\n"])
    out += ["| merge | files both sides changed |", "|---|---:|"]
    out += [f"| {sha} {subject} | {len(files)} |" for sha, subject, files in ms]
    count = collections.Counter(f for _, _, files in ms for f in files)
    recur = [(f, n) for f, n in count.most_common() if 2 * n > len(ms)]
    out += ["", f"Files in more than half of the {len(ms)} merges:" if recur
            else f"No file recurs in more than half of the {len(ms)} merges."]
    out += [f"- `{f}`: {n} of {len(ms)}" for f, n in recur]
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


REPAIR_TITLE = re.compile(r"repair|\bmeets?\b|review|findings", re.I)
CARD_ID = r"\b[A-Z][A-Za-z0-9]*\d[a-z]?\b"


def card_titles(plan_text):
    return dict(re.findall(r"^### Task ([A-Za-z0-9-]+):(.*)$", plan_text, re.M))


def milestone_of(plan):
    """`m7a` of `2026-12-24-m7a-magic.md`; "" for a plan whose name tells none."""
    m = re.search(r"(?<![A-Za-z0-9])(m\d+[a-z]?)(?![A-Za-z0-9])", os.path.basename(plan), re.I)
    return m.group(1).lower() if m else ""


def window(root, prev, head):
    """(commit time of prev, commit time of head), or None without them."""
    if not (prev and head):
        return None
    return tuple(dt.datetime.fromisoformat(git(root, "log", "-1", "--format=%cI", r).strip()) for r in (prev, head))


def in_milestone(row, milestone, span):
    """Is this agent of the milestone? By its `M7A ...` prefix; without one (or with a bare `M5`), by a start
    between the two refs."""
    if not milestone:
        return True
    m = re.match(r"\s*(M\d+[a-z]?)\b", row["desc"], re.I)
    name = m.group(1).lower() if m else ""
    if name == milestone:
        return True
    if name and not milestone.startswith(name):
        return False
    return span is None or span[0] <= dt.datetime.fromisoformat(row["start"]) <= span[1]


def outside(root, prev, head):
    """A test of a commit's short sha: is it a commit of the repository that is not one of prev..head?"""
    if not (prev and head):
        return lambda sha: False
    mine = git(root, "rev-list", f"{prev}..{head}").split()
    known = git(root, "rev-list", "--all").split()
    return lambda sha: any(c.startswith(sha) for c in known) and not any(c.startswith(sha) for c in mine)


def closed_findings(root, prev=None, head=None):
    """{card: [finding ids]} from the `fixed (<card>, ...)` statuses of docs/findings.md:
    the F rows, and the GR and T rows a repair closes too."""
    path = os.path.join(root, "docs", "findings.md")
    out = collections.defaultdict(list)
    try:
        with open(path) as f:
            text = f.read()
    except OSError:
        return out
    other = outside(root, prev, head)
    named = collections.defaultdict(set)  # {card: F ids that a GR row it closed names}
    for line in text.splitlines():
        m = re.match(r"\|\s*(F\d+|GR\d+(?:-\d+)?|T\d+)\s*\|", line)
        if not m:
            continue
        for grp in re.findall(r"fixed \(([^)]*)\)", line):
            if any(other(sha) for sha in re.findall(r"\b[0-9a-f]{7,40}\b", grp)):
                continue
            for card in dict.fromkeys(re.findall(CARD_ID, grp)):
                out[card].append(m.group(1))
                if m.group(1).startswith("GR"):
                    named[card].update(re.findall(r"\((F\d+)\)", line))
    for card, same in named.items():  # one defect with two rows is counted once
        out[card] = [f for f in out[card] if f not in same]
    return out


def agent_tables(rows, lines, titles, closed):
    """The two tables of the agents: port cards per C line, repair and meet cards per closed finding."""
    out = ["### Tokens per C line, by agent\n", "| agent | cards | C lines | output k | tokens per C line | $ | $ per 1,000 C lines |",
           "|---|---|---:|---:|---:|---:|---:|"]

    def repair(c):
        return bool(REPAIR_TITLE.search(titles[c]) or (not lines[c] and closed.get(c)))

    repairs, ported, spent = [], set(), 0.0
    for r in sorted(rows, key=lambda r: r["start"]):
        ids = list(dict.fromkeys(c for c in re.findall(CARD_ID, r["desc"]) if c in titles))
        rep = [c for c in ids if repair(c)]
        if rep:  # a repair or a meet card is priced per closed finding, below
            repairs.append((r, rep))
            continue
        n = sum(lines[c] for c in ids)
        if not n:
            continue
        ported.update(ids)
        spent += r["dollars"]
        out.append(f"| {r['desc']} | {','.join(ids)} | {n} | {r['output_tokens'] / 1e3:.0f} | "
                   f"{r['output_tokens'] / n:.0f} | {r['dollars']:.1f} | {1000 * r['dollars'] / n:.1f} |")
    total = sum(lines[c] for c in ported)
    if total:
        out.append(f"| total | | {total} | | | {spent:.1f} | {1000 * spent / total:.1f} |")
    out.append("")
    if repairs:
        out += ["### Repair and meet cards, per closed finding\n",
                "| agent | cards | findings closed | $ | $ per finding |", "|---|---|---:|---:|---:|"]
        found, cost = set(), 0.0
        for r, rep in repairs:
            mine = [f for c in rep for f in closed.get(c, [])]
            found.update(mine)
            cost += r["dollars"]
            per = f"{r['dollars'] / len(mine):.2f}" if mine else "n/a"
            out.append(f"| {r['desc']} | {','.join(rep)} | {len(mine)} | {r['dollars']:.1f} | {per} |")
        per = f"{cost / len(found):.2f}" if found else "n/a"
        out += [f"| total | | {len(found)} | {cost:.1f} | {per} |", ""]
    return out


def outcome_section(root, plan, subdir, prev=None, head=None, rows=None):
    path = plan if os.path.isabs(plan) else os.path.join(root, plan)
    with open(path) as f:
        titles = card_titles(f.read())
    lines = {c: card_lines(root, plan, c) for c in titles}
    stubs = stubs_left(root, plan)
    out = ["## Outcome per card\n", "| card | C lines | stubs left |", "|---|---:|---:|"]
    out += [f"| {c} | {lines[c]} | {stubs.get(c, 0)} |" for c in titles if lines[c] or stubs.get(c)]
    out.append("")
    if subdir:
        span = window(root, prev, head)
        rows = sibling("pipeline_metrics").collect(subdir, main=False) if rows is None else rows
        rows = [r for r in rows if in_milestone(r, milestone_of(plan), span)]
        out += agent_tables(rows, lines, titles, closed_findings(root, prev, head))
    return "\n".join(out)


def sibling(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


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
    print(merges_section(root, a.prev, a.head))
    st = stamps_section(root)
    if st:
        print(st)
    gr = sibling("gate_reviews")
    replays = gr.replay_section(root, a.prev, a.head)
    if replays:
        print(replays)
    if a.plan:
        rows = sibling("pipeline_metrics").collect(a.subagents, main=False) if a.subagents else None
        findings = show(root, a.head, "docs/findings.md")
        print(gr.reviews_section(findings, milestone_of(a.plan), rows))
        print(outcome_section(root, a.plan, a.subagents, a.prev, a.head, rows))


if __name__ == "__main__":
    main()
