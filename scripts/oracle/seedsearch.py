#!/usr/bin/env python3
"""Choose the seeds of scenarios by the coverage of the monster cards (O6).

usage: seedsearch.py [--tries K] [--rounds N] [--table OLD.tsv] [scenario...]

A re-recorded trace is a new game: the same scenario with another seed reaches other lines of C. This tool
runs each scenario with its seeds default, default+1, ... default+K-1 in the coverage kit
($NETHACKED_ORACLE/cov, built by coverage.sh), keeps the runs that show their subject (`@want`) and,
round by round, picks for each scenario the seed whose lines make the most of the union over all scenarios,
counting for each card at most the lines OLD.tsv says it reached (the table to keep up with). It prints
the `@seed` each scenario needs (nothing when the default is best) and the union per card. A local tool.
"""
import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

KIT = Path(__file__).resolve().parent
BASE = Path(os.environ.get("NETHACKED_ORACLE", Path.home() / ".cache" / "nethacked-oracle"))
COV = BASE / "cov"
os.environ["NETHACKED_ORACLE"] = str(COV)
os.environ["NETHACKED_OUT"] = tempfile.mkdtemp(prefix="seedsearch-")
sys.path.insert(0, str(KIT))
import coverage  # noqa: E402
import record  # noqa: E402

TOOLS = Path(subprocess.run(["xcrun", "-f", "llvm-cov"], capture_output=True, text=True).stdout.strip()).parent


def reached(name, seed, cs, work):
    """The set of (card, file, function, line) the recording reaches; None when it fails or lacks its subject."""
    path = record.SCENARIOS / f"{name}.script"
    meta, items = record.expand(name, path)
    if meta["table"] or int(meta["runs"]) > 1:
        return None
    prof = work / "p.profraw"
    prof.unlink(missing_ok=True)
    os.environ["LLVM_PROFILE_FILE"] = str(prof)
    try:
        text = record.build_trace(name, name, meta, record.run_driver(name, name, meta, items, seed), seed)
    except (record.RecordError, subprocess.TimeoutExpired):
        return None
    import re
    if meta["want"] and not re.search(meta["want"], text, re.M | re.S):
        return None
    if not prof.exists():
        return None
    data = work / "p.profdata"
    lcov = work / "p.lcov"
    subprocess.run([str(TOOLS / "llvm-profdata"), "merge", "-sparse", str(prof), "-o", str(data)], check=True)
    out = subprocess.run([str(TOOLS / "llvm-cov"), "export", "-format=lcov", f"-instr-profile={data}",
                          str(COV / "driver")], capture_output=True, text=True, check=True).stdout
    lcov.write_text(out)
    rc = coverage.real_counts_of(lcov)
    got = set()
    for card, recs in cs:
        for f in recs:
            for n, c in rc.get(f["file"], {}).items():
                if c > 0 and f["line"] <= n <= f["end"]:
                    got.add((card, f["file"], f["name"], n))
    return got


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tries", type=int, default=6)
    ap.add_argument("--rounds", type=int, default=2)
    ap.add_argument("--table")
    ap.add_argument("names", nargs="*")
    args = ap.parse_args()
    cs = coverage.cards()
    old = {}
    if args.table:
        for ln in Path(args.table).read_text().splitlines()[1:]:
            c, fn, fl, _, r, _ = ln.split("\t")
            old[(c, fl, fn)] = int(r)
    names = args.names or sorted(
        p.stem for p in record.SCENARIOS.glob("*.script")
        if any(p.stem.startswith(x) for x in ("walk-", "makemon-", "items-", "sleep-", "flee-", "shape-", "death-", "pet-")))
    work = Path(tempfile.mkdtemp(prefix="seedsearch-w-"))
    runs = {}   # name -> [(seed, set)]
    for name in names:
        meta, _ = record.expand(name, record.SCENARIOS / f"{name}.script")
        base = record.seed_of(meta, name, 1, 0)
        got = []
        for k in range(args.tries):
            r = reached(name, base + k, cs, work)
            if r is not None:
                got.append((base + k, r))
        if not got:
            print(f"{name}: no recording shows its subject", file=sys.stderr)
            continue
        runs[name] = got
        print(f"{name}: {len(got)} of {args.tries} seeds usable", file=sys.stderr)
    chosen = {n: 0 for n in runs}

    def score(pick):
        union = set()
        for n, k in pick.items():
            union |= runs[n][k][1]
        per = {}
        for card, fl, fn, ln in union:
            per[(card, fl, fn)] = per.get((card, fl, fn), 0) + 1
        capped = sum(min(v, old.get(k, v)) for k, v in per.items())
        return (capped, len(union)), per

    best, _ = score(chosen)
    for _ in range(args.rounds):
        for n in runs:
            for k in range(len(runs[n])):
                trial = dict(chosen, **{n: k})
                sc, _ = score(trial)
                if sc > best:
                    best, chosen = sc, trial
    _, per = score(chosen)
    for n in sorted(runs):
        base = record.seed_of(record.expand(n, record.SCENARIOS / f"{n}.script")[0], n, 1, 0)
        print(f"{n}\t{runs[n][chosen[n]][0]}\t{'default' if runs[n][chosen[n]][0] == base else 'SEED'}")
    cards = {}
    for (card, fl, fn), v in per.items():
        c = cards.setdefault(card, [0, 0])
        c[0] += v
        c[1] += old.get((card, fl, fn), 0)
    for card, (v, o) in sorted(cards.items()):
        print(f"card {card}: {v} reached, table {o}", "FALLS" if v < o else "")
    print("score", best, file=sys.stderr)


if __name__ == "__main__":
    main()
