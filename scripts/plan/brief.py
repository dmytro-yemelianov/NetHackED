#!/usr/bin/env python3
"""Generate the prompt of a batch agent from a plan, so every brief is complete and the same shape.

  brief.py --plan docs/superpowers/plans/<plan>.md --card S3,S4 --lane sim --model opus
           [--reports DIR] [--base COMMIT] [--handoff IDS] [--out FILE]

Prints Markdown with, in order: task line, where, engine or API map, read once, handoffs,
open findings, rules, report. The task line names the agent type to launch (`.claude/agents/`: the model, the
tools and the auto-compact window come from it). *Read once* carries the worker's sections of `docs/workflow.md`
and the plan's common sections whole, so a worker opens neither file; the map is given as an index of its parts,
because every skeleton prints its function's part. The batch ends with the commit and the report: the agent does not run
check-lane.sh (the orchestrator runs it on the commit and sends back what fails). The report goes to
`<worktree>/.reports/<card ids>.md`, which the common `info/exclude` ignores (the script adds the line).
For each card, the tests that assert its stubs were entered are listed (stubs.py --tests): the card changes them. The report's `rows:` lines have the strict form that
apply_rows.py reads: `- <table file> "<row's first cell>" -> done | 🟡 | lower: 🟡 | <note> | <evidence>`. Side effect: the engine map goes to
~/.cache/nethacked-<m>/maps/<cards>.md. An unknown card exits 2.
Deterministic apart from the base commit. Standard library only.
"""
import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(HERE))
import stubs  # noqa: E402
sys.path.insert(0, str(REPO / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)
MAIN = Path("/Users/dmytro/github/NetRust")
MODELS = {"opus": "Opus", "sonnet": "Sonnet", "haiku": "Haiku"}
AGENTS = {"opus": "porter", "sonnet": "worker", "haiku": "chore"}
SECTIONS = ["Global Constraints", "Batching", "Lane ownership", "Engine map before each batch", "Review Focus"]
WORKER_SECTIONS = ["If you are a worker", "Tests and status marks", "Code shape"]
HANDOFF_CAP = 60
HEADING_RE = re.compile(r"^(#{1,6})\s+(.*)$")


def exclude_reports(wt):
    """Add `.reports/` to the common info/exclude of the worktree's repository (once)."""
    r = run(["git", "rev-parse", "--git-common-dir"], cwd=wt)
    if r.returncode != 0:
        return
    common = Path(r.stdout.strip())
    common = common if common.is_absolute() else wt / common
    exclude = common / "info" / "exclude"
    try:
        text = exclude.read_text() if exclude.exists() else ""
        if ".reports/" not in text.splitlines():
            exclude.parent.mkdir(parents=True, exist_ok=True)
            exclude.write_text(text + ("" if not text or text.endswith("\n") else "\n") + ".reports/\n")
    except OSError:
        pass


def fail(msg):
    print(f"brief.py: {msg}", file=sys.stderr)
    sys.exit(2)


def run(args, **kw):
    return subprocess.run(args, capture_output=True, text=True, cwd=kw.pop("cwd", REPO), **kw)


def headings(lines):
    """(index, level, text) of every heading outside code fences."""
    out, fence = [], False
    for i, line in enumerate(lines):
        if line.startswith("```"):
            fence = not fence
        m = None if fence else HEADING_RE.match(line)
        if m:
            out.append((i, len(m.group(1)), m.group(2).strip()))
    return out


def section(lines, hs, start_pos):
    i, level, _ = hs[start_pos]
    end = len(lines)
    for j, lv, _ in hs[start_pos + 1:]:
        if lv <= level:
            end = j
            break
    return "\n".join(lines[i:end]).rstrip()


def inlined(lines, hs, title):
    """The section whose heading starts with `title`, its headings two levels down; None if there is none."""
    pos = next((p for p, (_, _, t) in enumerate(hs) if t.startswith(title)), None)
    if pos is None:
        return None
    start, level, _ = hs[pos]
    end = next((j for j, lv, _ in hs[pos + 1:] if lv <= level), len(lines))
    heads = {j for j, _, _ in hs}
    return "\n".join("##" + line if k in heads else line for k, line in enumerate(lines[start:end], start)).rstrip()


def map_parts(map_text):
    """`- <line>: <part>` for each card and each C function of the map."""
    return "\n".join(f"- {i}: `{line.lstrip('# ').strip()}`"
                     for i, line in enumerate(map_text.splitlines(), 1) if re.match(r"#{1,2} ", line))


def task_ids(text):
    m = re.match(r"Task\s+([^:]+):", text)
    if not m:
        return []
    return [t for t in re.split(r"\s*(?:,|\band\b)\s*", m.group(1).strip()) if t]


def find_cards(lines, hs, cards):
    """card id -> the text of its `### Task` section (through the next `### Task`)."""
    out = {}
    for pos, (i, level, text) in enumerate(hs):
        if level != 3 or not text.startswith("Task "):
            continue
        ids = task_ids(text)
        wanted = [c for c in cards if c in ids]
        if not wanted:
            continue
        end = len(lines)
        for j, lv, t in hs[pos + 1:]:
            if (lv == 3 and t.startswith("Task ")) or lv < 3:
                end = j
                break
        body = "\n".join(lines[i:end]).rstrip()
        for c in wanted:
            out[c] = body
    return out


def wave_preambles(lines, hs, cards):
    """The text between a `## Wave` heading and its first `###` heading, once per wave the cards sit in.

    A wave's preamble settles what its lanes share (files, state, moves at the gate), so every card of it needs it."""
    out = {}
    for pos, (_, level, text) in enumerate(hs):
        if level != 3 or not text.startswith("Task ") or not any(c in task_ids(text) for c in cards):
            continue
        wave = next((p for p in range(pos - 1, -1, -1) if hs[p][1] <= 2), None)
        if wave is None or not hs[wave][2].startswith("Wave"):
            continue
        start = hs[wave][0]
        body = "\n".join(lines[start + 1:hs[wave + 1][0]]).strip()
        if body:
            out.setdefault(hs[wave][2], body)
    return out


def batch_name(lines, cards, lane):
    for line in lines:
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if line.startswith("|") and len(cells) >= 3 and cells[1].strip("`") == lane:
            ids = re.findall(r"\b[A-Z][A-Za-z0-9]*\b", cells[2])
            if cards[0] in ids:
                return cells[0]
    return lane.capitalize()


def cards_before(card_text, extra):
    """The cards whose handoff this batch needs: those its titles come after (`### Task X1: ... (Sonnet,
    lane `sim`, after X0)`) and those named with --handoff."""
    ids = set(extra)
    for text in card_text:
        m = re.search(r"\bafter ((?:[A-Z][A-Za-z]?\d+[a-z]?(?:,| and|, and)? ?)+)", text.split("\n", 1)[0])
        if m:
            ids.update(re.findall(r"[A-Z][A-Za-z]?\d+[a-z]?", m.group(1)))
    return ids


def report_cards(path):
    """`X1X2.md`, `X1-X2.md` -> {X1, X2}: the cards a report is about."""
    return set(re.findall(r"[A-Z][A-Za-z]?\d+[a-z]?", path.stem))


def report_handoffs(reports, cards, lane, before=()):
    """Report sections that hand something to these cards: those that name one of them or the lane, every
    handoff of a card in `before`, and the batch's own earlier report."""
    own = "".join(cards) + ".md"
    id_re = re.compile(r"\b(" + "|".join(map(re.escape, cards)) + r")\b")
    lane_re = re.compile(r"\b" + re.escape(lane) + r"\b")
    found = []
    if not reports.is_dir():
        return found
    for path in sorted(reports.glob("*.md")):
        text = path.read_text(errors="replace").splitlines()
        hs = headings(text)
        taken = set()
        for pos, (i, level, t) in enumerate(hs):
            if t.lower().startswith("handoff for") and (id_re.search(t) or lane_re.search(t)):
                body = section(text, hs, pos).splitlines()
                found.append((path, i + 1, body))
                taken.update(range(i, i + len(body)))
        for i, line in enumerate(text):
            if i in taken or "handoff" not in line.lower() or re.match(r"#+\s", line):
                continue
            j = i + 1
            while j < len(text) and (text[j].startswith((" ", "\t", "- ", "* ")) and text[j].strip()):
                j += 1
            block = text[i:j]
            if id_re.search("\n".join(block)) or path.name == own or (
                    report_cards(path) & set(before) and re.match(r"[-* `]*handoff", line.lower())):
                found.append((path, i + 1, block))
                taken.update(range(i, j))
    return found


def findings_rows(cards, batch, label=None, path=None):
    """The open rows of docs/findings.md for the cards. A status that names `<plan label> <card>` (`M5c Q3`)
    belongs to that plan's card only, so a card id that a later plan reuses does not pick up the earlier one's rows.
    So does a row tagged `(M5b)` in any cell, as the oracle limits are."""
    path = path or REPO / "docs" / "findings.md"
    if not path.exists():
        return []
    labelled = [re.compile(r"\b(M\d+[a-z]?) " + re.escape(c) + r"\b") for c in cards if c != "R"]
    pats = [re.compile(r"\b" + re.escape(c) + r"\b") for c in cards if c != "R"]
    pats.append(re.compile(r"\b" + re.escape(batch) + r"\b"))
    rows = []
    for line in path.read_text().splitlines():
        if not line.startswith("|"):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 3:
            continue
        last = cells[-1]
        if last.lower().startswith("fixed"):
            continue
        tagged = re.findall(r"\((M\d+[a-z]?)\)", line)
        if label and tagged and label not in tagged:
            continue
        named = [m.group(1) for p in labelled for m in p.finditer(last)]
        if named:
            if label in named:
                rows.append(line)
            continue
        if ("R" in cards and re.search(r"\btask R\b", last)) or any(p.search(last) for p in pats):
            rows.append(line)
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--plan", required=True)
    ap.add_argument("--card", required=True)
    ap.add_argument("--lane", help="the lane (required unless --main)")
    ap.add_argument("--main", action="store_true", help="a brief for the main checkout (F1, F2, Cw): no worktree")
    ap.add_argument("--model", required=True, choices=sorted(MODELS))
    ap.add_argument("--reports")
    ap.add_argument("--handoff", default="", help="cards whose handoff goes into the brief too, as X1,X2")
    ap.add_argument("--base")
    ap.add_argument("--out")
    a = ap.parse_args()
    if a.main:
        a.lane = a.lane or "main"
    elif not a.lane:
        ap.error("--lane is required unless --main")

    plan = Path(a.plan)
    if not plan.is_absolute():
        plan = REPO / plan
    if not plan.exists():
        fail(f"no plan {a.plan}")
    mm = re.search(r"-(m\d+[a-z]?)-", plan.name)
    if not mm:
        fail(f"cannot read the milestone from the plan's file name {plan.name}: "
             "it must look like 2026-12-13-m5a-monsters.md (-m<number>[<part letter>]-)")
    milestone = mm.group(1)
    cards = [c for c in a.card.split(",") if c]
    lines = plan.read_text().splitlines()
    hs = headings(lines)
    card_text = find_cards(lines, hs, cards)
    for c in cards:
        if c not in card_text:
            fail(f"unknown card {c} in {plan.name}")

    cache = Path.home() / ".cache" / f"nethacked-{milestone}"
    reports = Path(os.path.expanduser(a.reports)) if a.reports else cache / "reports"
    # A milestone in parts (m5a, m5b, m5c) keeps one cache folder per part, so card ids that repeat between
    # parts do not overwrite each other's maps and reports; the handoffs of the other parts are read too.
    number = re.match(r"m(\d+)", milestone).group(1)
    others = [] if a.reports else sorted(d / "reports" for d in cache.parent.glob(f"nethacked-m{number}[a-z]") if d != cache)
    joined = "".join(cards)
    name = batch_name(lines, cards, a.lane)
    wt = MAIN if a.main else MAIN / ".worktrees" / a.lane
    base = a.base
    if not base:
        r = run(["git", "rev-parse", "--short", "HEAD"], cwd=wt if wt.is_dir() else REPO)
        base = r.stdout.strip() or "unknown"
    plan_rel = os.path.relpath(plan, REPO)
    model = MODELS[a.model]
    desc = f"{milestone.upper()} batch {name} {','.join(cards)}" if a.model == "opus" else f"{name} {','.join(cards)}"

    # engine / API map
    maps = cache / "maps"
    maps.mkdir(parents=True, exist_ok=True)
    map_path = maps / f"{joined}.md"
    parts, ported = [], []
    for c in cards:
        sz = run([sys.executable, str(HERE / "engine_map.py"), "--size", "--card", c, "--plan", str(plan)]).stdout
        if re.search(rf"^\| {re.escape(c)} \| 0 \|", sz, re.M):
            parts.append(f"# Engine map: card {c}\n\nCard {c} ports no C function: no engine map.\n")
            continue
        ported.append(c)
        r = run([sys.executable, str(HERE / "engine_map.py"), "--card", c, "--plan", str(plan)])
        parts.append(f"# Engine map: card {c}\n\n" + (r.stdout if r.returncode == 0 else f"(no engine map: {r.stderr.strip()})\n"))
    # the calls the cards' ports leave out and the unported functions they reach (the C call tree); a card
    # that clears other cards' items names them in its `call_tree.py --cards A,B` command (M5b Q2, Q3)
    tree = list(ported)
    for c in cards:
        for m in re.finditer(r"call_tree\.py --cards ([A-Z][A-Za-z0-9]*(?:,[A-Z][A-Za-z0-9]*)*)", card_text[c]):
            tree += [x for x in m.group(1).split(",") if x not in tree]
    if tree:
        r = run([sys.executable, str(HERE / "call_tree.py"), "--plan", str(plan), "--cards", ",".join(tree)])
        if r.returncode == 0 and r.stdout.strip():
            parts.append("# The C call tree of these cards\n\nEach item is one C call the port's Rust does not make, "
                         "or one unported function the card owns. Clear every item: make the call, port or tag the "
                         "function, or name it in a `not modelled` marker with its owner.\n\n" + r.stdout)
    r = run([sys.executable, str(HERE / "api_map.py")])
    if r.returncode:
        sys.exit(f"brief: api_map.py failed: {r.stderr.strip()}")
    variants = r.stdout
    commands = re.findall(r"^## Command::(\w+)", variants, re.M)
    named = sorted({t for c in cards for tick in re.findall(r"`([^`]+)`", card_text[c])
                    for t in re.findall(r"\b(\w+)\b", tick.split("::")[-1]) if t in commands})
    for cmd in named:
        r = run([sys.executable, str(HERE / "api_map.py"), "--flow", cmd])
        parts.append(f"# API flow: Command::{cmd}\n\n" + r.stdout)
    map_text = "\n".join(parts)
    map_path.write_text(map_text)
    size = (run([sys.executable, str(HERE / "engine_map.py"), "--size", "--card", ",".join(ported), "--plan", str(plan)]).stdout.rstrip()
            if ported else "")

    out = []
    w = out.append
    w(f"# Batch {name}: cards {', '.join(cards)} ({milestone.upper()}, lane `{a.lane}`, {model})\n")
    w(f"Agent type: `{AGENTS[a.model]}`. Agent description: `{desc}`\n")
    w(f"Run cards {', '.join(cards)} of `{plan_rel}` in this order, one after the other, and commit after each.\n")
    w("## Where\n")
    if a.main:
        w(f"- Working folder `MAIN` = `{wt}` (the main checkout, no worktree), HEAD `{base}`.")
    else:
        w(f"- Worktree `{wt}`, branch `lane/{a.lane}`, base commit `{base}`.")
    w(f"- The C tree `{nhv.DEFAULT_TREE}` is read-only.")
    w("- Work only there.\n")
    w("## Engine map\n" if not named else "## Engine and API map\n")
    if ported or named:
        w(f"Map file: `{map_path}` ({len(map_text.splitlines())} lines). Do not read it whole: "
          "`python3 scripts/plan/sheet_skeleton.py <function>` prints a C function's part of the map at the head of its skeleton, "
          "so run that when you start the function and edit at those places. Open the map file only at the lines of a part no skeleton prints. "
          "Grep only for what neither gives.\n")
    if named:
        w("API flows appended to the map (key, `Command`, plan arm, prompts, answers, `ActionAst`, sim handler): "
          + ", ".join(f"`{n}`" for n in named) + ". Run `python3 scripts/plan/api_map.py --flow <Command>` again after you change one.\n")
    if ported:
        w("Size of the batch:\n")
        w(size + "\n")
    else:
        w(f"Card{'s' if len(cards) > 1 else ''} {', '.join(cards)} port{'' if len(cards) > 1 else 's'} no C function: no engine map, no size table.\n")
    if ported or named:
        w("Parts of the map (line, part):\n")
        w(map_parts(map_text) + "\n")
    w("## Read once\n")
    w(f"What a worker needs of `docs/workflow.md` and of `{plan_rel}` is here, whole: open neither file.\n")
    flow = (REPO / "docs" / "workflow.md").read_text().splitlines()
    for src, src_hs, titles in ((flow, headings(flow), WORKER_SECTIONS), (lines, hs, SECTIONS)):
        for text in filter(None, (inlined(src, src_hs, s) for s in titles)):
            w(text + "\n")
    for wave, text in wave_preambles(lines, hs, cards).items():
        w(f"The preamble of {wave}, which binds every lane of it:\n")
        w(text + "\n")
    w("The full text of your cards:\n")
    for c in dict.fromkeys(card_text[c] for c in cards):
        w(c + "\n")
    at = stubs.stub_tests(plan.read_text(), wt if wt.is_dir() else REPO)
    for c in cards:
        if at.get(c):
            w(f"Tests that assert the stubs of card {c} were entered: the card changes them to assert what the port does.\n")
            w("\n".join(f"- `{name}`: {where}" for name, where in at[c]) + "\n")
    w("## Handoffs\n")
    before = cards_before([card_text[c] for c in cards], [c for c in a.handoff.split(",") if c])
    hand = [h for d in [reports, *others] for h in report_handoffs(d, cards, a.lane, before)]
    if not hand:
        w("None found in the reports.\n")
    for path, ln, body in hand:
        cut = len(body) > HANDOFF_CAP
        w(f"### Handoff from `{path}` line {ln}\n")
        w("```\n" + "\n".join(body[:HANDOFF_CAP]) + "\n```")
        if cut:
            w(f"(cut at {HANDOFF_CAP} lines; the rest is in the file)")
        w("")
    w(f"## Open findings for {', '.join(cards)}\n")
    rows = findings_rows(cards, name, "M" + milestone[1:])
    w("\n".join(rows) if rows else "None open.")
    w("")
    w("## Rules\n")
    w("- No C fact from memory. Card and sheet each C function with `python3 scripts/extract/c_logic.py --card <function>` and `--sheet <function>`. "
      f"Take every text from `data/{nhv.data_name(root=REPO)}/logic-messages.tsv`; it squeezes double spaces, so check each text against C with `sed`.")
    w("- Prompts and texts come from the engine and i18n, never from a frontend.")
    w("- A test reaches another card's stub only through a replay up to its first stub: it does not assert what the stub returns, "
      "and a tape does not end where another card's stub draws nothing (the 10 tests of gate 2 that S7 rewrites). "
      "The reason of a test exception names the card that owns the function it excuses (`python3 scripts/check-exception-owners.py --check`; it reads the replay filters of `tests/all` too: each reason a filter returns, and each arm of a `bool` filter, names an owner). "
      "Three more checks of the lane check: a `not modelled` or `not ported` comment you add names an owner, an F, GR or T row, a card or M6a to M8 (`python3 scripts/check-markers-owned.py --check`); "
      "a line C says through `You_hear` is said only in a function that calls `you_hear` or tests `deaf` and `unaware` (`python3 scripts/check-hear-lines.py --check`); "
      "and every field `scripts/oracle/oraclestate.h` writes is compared or skipped with an owner (`python3 scripts/check-oracle-fields.py --check`).")
    w("- No save migration.")
    w("- If goldens move, run `python3 scripts/update-goldens.py` and prove the cause by reverting the change that moved them.")
    w("- Batch rhythm: after each card, run the touched crates' tests, `cargo fmt` and `cargo clippy -p <crate> --all-targets -- -D warnings`, then commit. "
      "Before the report, run the three quick checks that need no build: `python3 scripts/find-data-copies.py --check`, "
      "`python3 scripts/find-name-tests.py --check` (where C itself tests a text, a `// typed:` marker names the C line) and "
      "`python3 scripts/tests/test_c_rust_map.py` (a moved function moves its map entry). "
      "The batch ends with the last commit and the report. Do not run `scripts/check-lane.sh`: the orchestrator runs it on your commit and sends you what fails, if anything; `check-all.sh` runs on the merged tree at the gate. "
      "After any merge, run `scripts/regen-generated.sh`. No command may run longer than five minutes in the foreground.")
    w("- Stop only what you started, by its task id (TaskStop) or its PID. Never `pkill`, `killall` or a kill by name or pattern: "
      "other lanes and other projects run the same commands on this machine.")
    w("- A waiting loop ends by a PID or by a file that your own command writes, never by `pgrep -f cargo`: the other lanes keep such a loop alive forever.")
    w(f"- `ls` is an alias of a program that can hang here: call `/bin/ls`. `{nhv.DEFAULT_TREE}` is a symlink to the one real C tree: never write through it, and copy it only with `cp -RL`.")
    w(f"- Scratch files go to a folder of your own, `<scratchpad>/{joined.lower()}/`: every agent of this session shares the scratchpad, and two lost a log to another's file of the same name.")
    if a.main:
        w("- Commit in the main checkout; do not push. Do not touch `docs/status.md` or the hub. The files your card names are yours: "
          "Cw edits the parity tables only through `scripts/plan/apply_rows.py` and closes rows of `docs/findings.md` by hand; "
          "F1 and F2 edit tests and sim code and leave the parity tables and `docs/findings.md` to Cw.")
    else:
        w("- Commit in the worktree; do not push. Do not touch `docs/status.md`, the parity tables, `docs/findings.md` or the hub.")
    w("- Commit subjects start with `feat:`, `fix:`, `split:`, `test:` or `docs:` and end with:")
    w("```")
    w(f"Co-Authored-By: Claude {model} 5.5 <noreply@anthropic.com>")
    w("```\n")
    w("## Report\n")
    report_path = wt / ".reports" / f"{joined}.md"
    if wt.is_dir():
        exclude_reports(wt)
    w(f"Write the full report to `{report_path}` (git-ignored; make the folder), one section per card ({', '.join(cards)}) with:")
    w("- `commits:` sha and subject")
    w("- `tests:` command and passed/failed counts")
    w("- `goldens:` what moved and why")
    w("- `carded` and `sheeted` C functions")
    w("- `rows:` the line `rows:` (or `rows: none`), then one line per parity row, each on ONE line, never wrapped, "
      "with three fields split by ` | ` (a `|` inside a field is not allowed):")
    w("  `- <table file> \"<row's first cell>\" -> <status> | <note> | <evidence>`")
    w("  - `<table file>`: `objects-dungeon.md`, `hero.md`, `flow-ui.md` or `monsters-combat.md`; the quoted cell is the row's first cell, letter for letter.")
    w("  - `<status>`: `done` (the engine, and for a row a player sees both frontends, are finished) or `🟡` (something stays open). "
      "Never `✅`, `PARTIAL` or prose. A row that is already `✅ PRESENT` is lowered only by `lower: 🟡`.")
    w("  - `<note>`: the text for the table's last column (player impact), what is done and `open:` what is not. It replaces the old text.")
    w("  - `<evidence>`: the text for the `Evidence` column: code names and tests (`sim/o_init.rs` `shuffle_all`, `mksobj_tests`), no prose. It replaces the old text.")
    w("  - A row that needs no change is left out. `python3 scripts/plan/apply_rows.py <report> --check` must pass; it names the line it cannot read.")
    w("- `findings:` the ids of tracker findings this batch closes (`F33, F56`), or `none`. Not a `rows:` line.")
    w("- `gaps:` each with C and Rust file:line")
    w("- `map:` one line for each C name you had to find by search, as `- <C name> -> <Rust expression> (<file> <symbol>)`, or `map: none`. "
      "The orchestrator adds them to `scripts/plan/c_rust_map.toml`.")
    w("- `handoff:` for the next batch (at most 20 lines)\n")
    w("Your final message is at most 15 lines: the batch result, the commits, and the report path. Commit, write the report, and stop.")
    text = "\n".join(out) + "\n"
    if a.out:
        Path(a.out).write_text(text)
    else:
        sys.stdout.write(text)


if __name__ == "__main__":
    main()
