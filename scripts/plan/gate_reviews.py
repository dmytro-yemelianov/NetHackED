"""The reviews of a milestone, for gate_metrics.py (Markdown).

The findings come from the sections of docs/findings.md headed `... review of M7a (GR28)`, the dollars
from the transcripts of the review's workflow, named `m7a-gate1-review` or `m7a-final-review`.
"""

import collections
import re

HEADING = re.compile(r"^## (.*?review.*?) \((GR[\w-]+)\)", re.I)
SEVERITIES = ("high", "medium", "low")


def kind_of(title):
    """`gate1` or `final`: the slug of the review's workflow; None for another review."""
    m = re.match(r"Gate (\d+) review", title, re.I)
    if m:
        return "gate" + m.group(1)
    return "final" if re.match(r"(Final review|Review of the whole branch)", title, re.I) else None


def reviews(text, milestone):
    """[(slug, GR id, [(finding id, severity)])] of the milestone's sections of docs/findings.md."""
    out, cur = [], None
    for line in text.splitlines():
        if line.startswith("## "):
            cur = None
            m = HEADING.match(line)
            if m and re.search(rf"\b{re.escape(milestone)}\b", m.group(1), re.I) and kind_of(m.group(1)):
                cur = (kind_of(m.group(1)), m.group(2), [])
                out.append(cur)
            continue
        row = re.match(r"\|\s*(GR\d+-\d+)\s*\|", line)
        if cur and row:
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            word = cells[-2].split()
            cur[2].append((row.group(1), word[0] if word and word[0] in SEVERITIES else "other"))
    return out


def reviews_section(text, milestone, rows):
    """Per review: findings by severity, dollars, dollars per finding, and the findings it caught.
    `rows` are the agents of pipeline_metrics.collect, or None without transcripts."""
    found = reviews(text, milestone) if milestone else []
    if not found:
        return ""
    out = ["## Reviews\n",
           "| review | findings | high | medium | low | other | agents | $ | $ per finding |",
           "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    total, caught, spent, agents = collections.Counter(), [], 0.0, 0
    priced = rows is not None
    for slug, gr, items in found:
        by = collections.Counter(sev for _, sev in items)
        mine = [r for r in rows or [] if r["desc"].startswith(f"{milestone}-{slug}-review:")]
        cost = sum(r["dollars"] for r in mine)
        total.update(by)
        spent += cost
        agents += len(mine)
        priced = priced and bool(mine)
        out.append(row_of(f"{slug} ({gr})", len(items), by, len(mine), cost if mine else None))
        caught.append(f"- {slug} ({gr}) caught " + "; ".join(
            f"{s}: {', '.join(i for i, sev in items if sev == s)}" for s in SEVERITIES + ("other",) if by[s]))
    out.append(row_of("total", sum(total.values()), total, agents, spent if priced else None))
    return "\n".join(out + [""] + caught) + "\n"


def row_of(name, n, by, agents, cost):
    money = f"{cost:.1f} | {cost / n:.2f}" if cost is not None and n else "n/a | n/a"
    sev = " | ".join(str(by[s]) for s in SEVERITIES + ("other",))
    return f"| {name} | {n} | {sev} | {agents} | {money} |"
