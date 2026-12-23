#!/usr/bin/env python3
"""The exit rows of a milestone against the C call tree: what each row's C functions still lack.

For each row a design's `## Exit` table names, the C functions the row cites (its C reference
column and the backticked names of its Behavior column, `file.c:N` resolved to the function
around line N) are looked up in the call tree (scripts/plan/call_tree.py):

- unported functions among them, with their owners;
- calls their Rust does not make, observable in a trace, that no marker excuses (those of a port
  no card of the plan has on its **Ports** line are an earlier milestone's debt, listed apart: the
  next plan's wave 0 takes them, as it takes the unowned functions reached only through such ports);
- the unported functions they reach, grouped by owner.

A row is `ok` when none of these is left; `later` when what is left all belongs to later
milestones (the row may move on by the owner's word); `gap` when something left is the
milestone's own or has no owner. Markdown on stdout; exit 1 when a row is a `gap`.
"""
import argparse
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "plan"))
import call_tree as ct  # noqa: E402

PARITY = ROOT / "docs" / "parity"
LATER = ct.LATER_OWNERS  # every owner after M5b; a plan narrows it to its own (`t.later`)


def cell_keys(page, rest):
    """The rows a first cell names after its page: a quoted title as it stands, else numbers, else a title."""
    if t := re.fullmatch(r'\s*"(.+)"\s*', rest):
        return [(page, t.group(1))]
    rest = re.sub(r"\([^)]*\)", "", rest)  # "(`mhitu.c`)" and the like
    rest = re.sub(r"\bM\d+[a-z]?\b", "", rest)  # "M5b's items of rows ..."
    nums = re.findall(r"(\d+)\s*[–-]\s*(\d+)|(\d+)", rest)
    out = []
    for a, b, c in nums:
        out.extend((page, n) for n in ([int(c)] if c else range(int(a), int(b) + 1)))
    if not nums and (t := re.search(r'"([^"]+)"', rest)):
        out.append((page, t.group(1)))
    return out


def spec_table(spec):
    """The design's Exit table: -> {(page, row number or title): planned state, "" without that column}."""
    text = Path(spec).read_text()
    m = re.search(r"^## Exit\n(.*?)(?=^## )", text, re.S | re.M)
    out, column = {}, None
    for line in (m.group(1) if m else "").splitlines():
        if not line.startswith("| ") or line.startswith("|---"):
            continue
        cells = [x.strip() for x in line.strip().strip("|").split("|")]
        if cells[0].startswith("Row"):
            column = cells.index("Planned") if "Planned" in cells else None
            continue
        page = cells[0].split()[0]
        if (PARITY / f"{page}.md").exists():
            for key in cell_keys(page, cells[0][len(page):]):
                out.setdefault(key, cells[column] if column is not None else "")
    return out


def spec_rows(spec):
    """The design's Exit table: -> [(page, row number or title)]."""
    return list(spec_table(spec))


def page_rows(page):
    """A parity page's rows: -> {number or behavior: cells}."""
    rows = {}
    for line in (PARITY / f"{page}.md").read_text().splitlines():
        if not line.startswith("| "):
            continue
        c = [x.strip() for x in line.strip().strip("|").split("|")]
        if len(c) < 4:
            continue
        if c[0].isdigit():
            rows[int(c[0])] = c
        else:
            rows.setdefault(c[0], c)
    return rows


def find_row(rows, key):
    if key in rows:
        return rows[key]
    if isinstance(key, str):
        for k, c in rows.items():
            if isinstance(k, str) and key.lower() in k.lower():
                return c
    return None


def row_functions(c, cells):
    """The C functions a row cites: -> set of keys. Its C reference column gives `file.c`, `file.c:N`
    (the function around line N), names (bare or backticked, `mhitm_ad_fire/cold` for two), and its
    Behavior column backticked names and `AD_X` damage types (C's `mhitm_ad_x`)."""
    cref, behav = (cells[2], cells[1]) if cells[0].isdigit() else (cells[1], cells[0])
    keys = set()

    def add(name, file):
        for f in c.resolve(name, file):
            keys.add((f["file"], f["name"]))
        return bool(c.by_name.get(name))

    cur = None
    for m in re.finditer(r"([a-z_0-9]+\.c)\b(?::(\d+))?|(?<=,)\s*(\d+)\b|([A-Za-z_][A-Za-z_0-9]*(?:/[A-Za-z_0-9]+)*)", cref):
        fname, line, more, word = m.groups()
        if fname:
            cur = fname
            if line and (f := c.at_line(cur, int(line))):
                keys.add((f["file"], f["name"]))
        elif more and cur:
            if f := c.at_line(cur, int(more)):
                keys.add((f["file"], f["name"]))
        elif word:
            parts = word.split("/")
            if not add(parts[0], cur):
                continue
            stem = parts[0].rsplit("_", 1)[0] + "_" if "_" in parts[0] else ""
            for p in parts[1:]:
                add(p, cur) or add(stem + p, cur)
    for name in re.findall(r"`([A-Za-z_][A-Za-z_0-9]*)`", behav):
        add(name, None)
    for ad in re.findall(r"\bAD_([A-Z]+)\b", behav):
        add(f"mhitm_ad_{ad.lower()}", "uhitm.c")
    return keys


def group(owner, later=LATER):
    if owner is None:
        return "no owner"
    for m in later:
        if owner.startswith(m):
            return m
    return owner


def judge(t, keys, plan_ports):
    """-> verdict, unported, missing calls of the plan's ports, missing calls of earlier ports, owners of the
    reached, the milestone's reached, the milestone's unported roots. The missing calls of a port no card of
    the plan has on its **Ports** line are an earlier milestone's debt: they go to the next plan's wave 0."""
    unported = sorted(k for k in keys if t.status(k) != "ported")
    missing, earlier = [], []
    for k in sorted(keys):
        if t.status(k) == "ported":
            mc = [(k, g, "call") for g, _, excused, obs in t.missing_calls(k) if obs and not excused]
            (missing if k in plan_ports else earlier).extend(mc)
    clo = t.closure(set(keys))
    by = Counter(group(t.owner(g), t.later) for g in clo)
    mine = lambda k: k in plan_ports or (t.owner(k) or "").startswith(t.plan_label)  # noqa: E731
    unowned = [g for g in clo if group(t.owner(g), t.later) not in t.later]
    own = sorted(g for g in unowned if mine(clo[g][1]) or mine(g))
    earlier_reached = sorted(g for g in unowned if g not in own)
    own_roots = [k for k in unported if group(t.owner(k), t.later) not in t.later]
    if own_roots or missing or own:
        verdict = "gap"
    elif unported or clo:
        verdict = "later"
    else:
        verdict = "ok"
    return verdict, unported, missing, earlier + [(clo[g][1], g, "reached") for g in earlier_reached], by, own, own_roots


def plan_findings(findings, label):
    """findings.md rows still open on a card of the closing plan: the owner is the status's own text
    before any parenthesis (`open; M5c (moved out of M5b card Z1)` belongs to M5c)."""
    out = []
    for line in Path(findings).read_text().splitlines():
        m = re.match(r"\| ((?:F|T)\d+|GR\d+-\d+) \|", line)
        if not m:
            continue
        st = line.rstrip().rstrip("|").rsplit("|", 1)[-1].strip()
        if re.match(rf"(open|later)\b[^(]*\b{re.escape(label)} card [A-Z]+\d+", st):
            out.append((m.group(1), st))
    return out


OPEN_RE = re.compile(r"\b(open|not yet|until|waits?)\b", re.I)  # where a row's note starts its open items
CARD_WORDS = re.compile(r"\b(another card|other cards?)\b", re.I)


def plan_cards(plan):
    """The card ids of a plan (`### Task H1: ...`)."""
    return set(re.findall(r"^### Task ([A-Z]+\d+):", Path(plan).read_text(), re.M))


def plan_rows(parity, label, cards=()):
    """Parity rows whose text still names the closing milestone as an owner (`(M5b)`, `M5b card X`), or whose
    note's open part names one of its cards (`until H2's mattackm sets it`, `another card's`): when the
    milestone closes every card is merged, so such an item is done or belongs to a later owner (2026-12-20:
    thirty rows of M5b said "H1", "F1" or "X5's stubs" and the label alone missed them)."""
    card_re = re.compile(r"\b(" + "|".join(map(re.escape, sorted(cards))) + r")\b(?!-)") if cards else None
    out = []
    for page in sorted(Path(parity).glob("*.md")):
        if page.name in ("README.md", "call-tree.md", "logic-coverage.md"):
            continue
        for line in page.read_text().splitlines():
            if not line.startswith("|"):
                continue
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            key = cells[1] if cells[0].isdigit() else cells[0]
            if re.search(rf"\b{re.escape(label)}\b", line):
                out.append((page.name, key))
                continue
            m = OPEN_RE.search(cells[-1])
            rest = cells[-1][m.start():] if m else ""
            if rest and ((card_re and card_re.search(rest)) or CARD_WORDS.search(rest)):
                out.append((page.name, key))
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--spec", required=True, help="a design with an `## Exit` table")
    ap.add_argument("--plan", help="the milestone's plan (default: the latest)")
    a = ap.parse_args(argv)
    plan = Path(a.plan) if a.plan else max((ROOT / "docs" / "superpowers" / "plans").glob("*.md"))
    t = ct.build(plan)
    pages = {}
    plan_ports = set().union(*t.plan_tree().values()) if t.card_ports else set()
    out = [f"# Exit rows of `{Path(a.spec).name}` against the call tree", "",
           "| Row | Planned | Present | C functions (ported) | Left | Verdict |", "|---|---|---|---|---|---|"]
    gaps = 0
    for (page, key), planned in spec_table(a.spec).items():
        rows = pages.setdefault(page, page_rows(page))
        cells = find_row(rows, key)
        label = f"{page} {key} | {planned or '-'}"
        if not cells:
            out.append(f"| {label} | not found | | | gap |")
            gaps += 1
            continue
        status = next((x[:2] for x in cells if x[:1] in "✅🟡❌"), "?")
        keys = row_functions(t.c, cells)
        if not keys:
            out.append(f"| {label} | {status} | none resolved | | check by hand |")
            continue
        verdict, unported, missing, earlier, by, own, own_roots = judge(t, keys, plan_ports)
        n_ported = len(keys) - len(unported)
        left = []
        if own_roots:
            left.append("unported, the milestone's or no owner: " + ", ".join(f"`{k[1]}`" for k in own_roots))
        if missing:
            left.append("observable calls not made: " + ", ".join(f"`{k[1]}`→`{g[1]}`" for k, g, _ in missing[:8]))
        if earlier:
            calls = [(k, g) for k, g, how in earlier if how == "call"]
            reached = [(k, g) for k, g, how in earlier if how == "reached"]
            if calls:
                left.append("earlier ports' observable calls not made (next plan's wave 0): "
                            + ", ".join(f"`{k[1]}`→`{g[1]}`" for k, g in calls[:8])
                            + (f" and {len(calls) - 8} more" if len(calls) > 8 else ""))
            if reached:
                left.append("reached through earlier ports, no owner (next plan's wave 0): "
                            + ", ".join(f"`{g[1]}`" for _, g in reached[:8])
                            + (f" and {len(reached) - 8} more" if len(reached) > 8 else ""))
        if own:
            left.append("reached, the milestone's or no owner: " + ", ".join(f"`{g[1]}`" for g in own[:8])
                        + (f" and {len(own) - 8} more" if len(own) > 8 else ""))
        later = {m: n for m, n in by.items() if m in t.later}
        if later:
            left.append("later: " + ", ".join(f"{m} {n}" for m, n in sorted(later.items())))
        names = ", ".join(f"`{k[1]}`" for k in sorted(keys, key=lambda k: k[1])[:6]) + (" ..." if len(keys) > 6 else "")
        out.append(f"| {label} | {status} | {names} ({n_ported}/{len(keys)}) | {'; '.join(left)} | {verdict} |")
        gaps += verdict == "gap"
    print("\n".join(out))
    print(f"\n{gaps} row(s) with a gap")
    left = plan_findings(ct.FINDINGS, t.plan_label)
    if left:
        print(f"\n## Findings still on {t.plan_label}'s cards\n")
        print("Each is fixed, or moved to a later milestone with its reason, before the gate closes.\n")
        for k, st in left:
            print(f"- {k}: {st}")
    print(f"\n{len(left)} finding(s) still on the plan's cards")
    named = plan_rows(ct.ROOT / "docs" / "parity", t.plan_label, plan_cards(plan))
    if named:
        print(f"\n## Parity rows that still name {t.plan_label} or its cards\n")
        for page, row in named:
            print(f"- {page} \"{row}\"")
    print(f"\n{len(named)} parity row(s) that still name {t.plan_label} or its cards")
    return 1 if gaps or left or named else 0


if __name__ == "__main__":
    sys.exit(main())
