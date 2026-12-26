#!/usr/bin/env python3
"""Remaining port work of NetHackED, derived from the C call graph.

Reads the logic map (data/nethack-5.0/logic-index.json), the roadmap, the parity
tables and the engine plans (PLANS), and writes docs/parity/call-clusters.md:

1. The graph of unported mechanics functions over `calls`. Ported functions
   (`rust_src` not empty) and c_logic's own primitives (the draw, message and
   prompt calls it counts) are fixed points: they cut the graph.
2. Clusters: strongly connected parts first (a part above the slice size is cut
   by file, then callee first), then callees grouped with their single caller,
   then same-file affinity, never above the slice size. The slice size is the
   median slice of the engine lanes of those plans, measured from what each names
   for a card or a sheet.
3. Each cluster goes to a milestone: through the parity rows that cite its
   functions, else the roadmap's scope by file and area, else the earliest
   milestone of a cluster that calls it. A cluster that fits none is unassigned.
4. Inside a milestone, callees come before callers.

  call_clusters.py                       write docs/parity/call-clusters.md
  call_clusters.py --check               exit 1 if the committed file is stale
  call_clusters.py --compare PLAN [--milestone M3]
                                         how a hand-made plan's slices fall into clusters

Standard library only.
"""
import argparse
import json
import os
import re
import statistics
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "extract"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import c_logic  # noqa: E402
import engine_map  # noqa: E402
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)
import milestones  # noqa: E402

INDEX = nhv.data_dir(ROOT) / "logic-index.json"
ROADMAP = ROOT / "docs" / "roadmap.md"
FILE_OWNERS = Path(__file__).resolve().with_name("c_file_milestones.toml")
# A milestone the roadmap ships in lettered parts, each placing its own rows and files.
PARTS = {"M6": ("M6a", "M6b", "M6c")}
PARITY = ROOT / "docs" / "parity"
PARITY_DOCS = ("hero.md", "flow-ui.md", "monsters-combat.md", "objects-dungeon.md")
# Every plan of milestone 2 and later, oldest first: a new plan (`2026-12-13-m5a-monsters.md`) is read
# without an edit here (scripts/milestones.py).
PLANS = tuple(milestones.plans(ROOT))
OUT = ROOT / "docs" / "parity" / "call-clusters.md"

PRIMITIVES = c_logic.RNG | c_logic.MSG | set(c_logic.PROMPTS)
DIMS = ("functions", "lines", "draws", "messages")
CAPPED = ("functions", "lines")
ENGINE_LANES = {"sim", "weapons", "ident", "names", "grammar", "mkobj", "stacks", "wish", "invent",
                "sight", "walk", "create", "gear", "turn", "death", "pets", "travel", "hit", "damage", "grab",
                "ray", "throw", "engulf", "muse", "misc", "cast", "wizard", "fix", "integ", "repair", "calls",
                "level", "bill", "shk", "temple", "hero",
                "trap", "pit", "water", "tele", "dig", "lock", "feature",
                "glue", "dungeon", "select", "map", "thing", "maze",
                "bridge", "music", "planes", "end",
                "spells", "gods", "wands", "potions", "form",
                "roles", "food", "light", "arti", "scrolls",
                "ride", "tools1", "tools2"}
# Lanes whose tasks are no engine slices (frontends, tools, the agent API, the oracle). A lane in neither
# set that names C functions makes `check_lanes` stop: add the lane to one of the two sets.
OTHER_LANES = {"oracle", "agent", "terminal", "browser", "tools", "crates", "surface", "book", "bookpage"}
# Tasks that port no mechanics measure no slice, per plan (task ids repeat between plans: M3's X1 is an
# Opus C port, M4's X1 is a seam). M3 X0 cards five commands to extract tables and move seams, "behaviour,
# tests and goldens unchanged"; M4 X0 to X3 extract and move seams. A plan not listed excludes nothing,
# but `check_lanes` stops at a plan that is not listed and has an X-task naming functions: list the plan
# (an empty set says "no seams here").
NOT_A_SLICE = {"2026-12-11-m3": {"X0"}, "2026-12-11-m4": {"X0", "X1", "X2", "X3"},
               "2026-12-13-m5a": {"X0", "X1", "X2"}, "2026-12-19-m5b": {"X0", "X1", "X2"},
               "2026-12-20-m5c": {"X0", "X1", "X2"},
               "2026-12-22-m6a": {"X1", "X2"}, "2026-12-23-m6b": {"X0", "X1", "X2"},
               "2026-12-24-m6c": {"X1"}, "2026-12-24-m7a": {"X1", "X2"},
               "2026-12-25-m7b": {"X1", "X2"}, "2026-12-25-m7c": {"X1", "X2"}}


def source_line(marker):
    """The line number of `marker` in this file, for a message that names the line to change."""
    for n, line in enumerate(Path(__file__).read_text().splitlines(), 1):
        if line.startswith(marker):
            return n
    return 0


def check_lanes(plan, tasks):
    """Stop, naming the line to change, at what the tool cannot decide alone: a lane that is neither an
    engine lane nor another lane but names C functions, and an unlisted plan with an X-task that names
    functions (it may be a seam, as M3's X0 and M4's X0 to X3 were). `tasks` is plan_tasks' output."""
    name = Path(plan).name
    me = Path(__file__).name
    for task, lane, names, ports in tasks:
        if lane and names and lane not in ENGINE_LANES | OTHER_LANES:
            sys.exit(f"{me}: {name}: task {task} has lane `{lane}`, which is in neither ENGINE_LANES "
                     f"({me}:{source_line('ENGINE_LANES')}) nor OTHER_LANES ({me}:{source_line('OTHER_LANES')}); "
                     f"add `{lane}` to the one it belongs to")
    listed = any(name.startswith(stem) for stem in NOT_A_SLICE)
    for task, lane, names, ports in tasks:
        if not listed and lane in ENGINE_LANES and names and re.fullmatch(r"X\d+", task):
            stem = re.match(r"\d{4}-\d{2}-\d{2}-m\d+[a-z]?", name)
            sys.exit(f"{me}: {name}: task {task} names functions and may be a seam, not a slice; the plan is not in "
                     f"NOT_A_SLICE ({me}:{source_line('NOT_A_SLICE')}): add `\"{stem.group(0) if stem else name}\": "
                     f"{{<the seam task ids>}}` (an empty set if none is a seam)")


def not_a_slice(plan):
    """The task ids of `plan` (a path) that are left out of the calibration."""
    name = Path(plan).name
    return set().union(*(ids for stem, ids in NOT_A_SLICE.items() if name.startswith(stem)))


def plan_label(plan):
    """`.../2026-12-11-m3-equipment.md` -> `M3`; a part keeps its letter: `...-m5a-monsters.md` -> `M5A`."""
    m = re.search(r"-(m\d+[a-z]?)-", Path(plan).name)
    return m.group(1).upper() if m else Path(plan).stem


def join_and(items):
    items = list(items)
    return items[0] if len(items) == 1 else ", ".join(items[:-1]) + " and " + items[-1]

# Parity rows -> milestone, from docs/roadmap.md. None: the row belongs to a
# released milestone, so it assigns nothing. Row rules (feature prefix) are
# tried before section rules (section prefix); the first match wins.
ROW_RULES = {
    "hero.md": [
        ("Starting HP", None), ("Starting Pw", None),          # M2 exit
        *[(p, "M6a") for p in (                                # M6a's spec, Exit
            "Swimming/drowning", "#sit (on traps", "Quaffing from a fountain", "Dipping into a fountain",
            "Fountain drying up", "Sinks (quaff", "Levitation timeout", "Boulder pushing")],
    ],
    "flow-ui.md": [
        ("Main turn loop", "M5"), ("Bones on death", "M8"),    # M2 exit: monster speed M5, bones M8
        ("DYWYPI", "M8"),                                      # M2 exit: enlightenment, overview
        *[(p, "M6a") for p in ("#sit (M-s)", "#force (M-f)", "#untrap (M-u)", "^T teleport", "#dip (M-d)")],
    ],
    "objects-dungeon.md": [
        ("Map memory", None),                                  # M1 exit
        *[(p, "M3") for p in (                                 # M3 scope: rings, amulets, throw
            "Rings (whole class)", "Helms, boots", "Launchers and ammo", "Throwing arbitrary",
            "Fire from quiver", "Multishot", "Returning throws")],
        *[(p, "M4") for p in (                                 # M4 exit: identification, naming, generation
            "Randomized appearances", "Discoveries list", "Per-object knowledge", "Object naming",
            "Pluralization", "Object stacking", "#name / #call", "Wishing parser", "Wish restrictions",
            "Random object generation", "BUC at creation", "Initial enchantment",
            "Container contents at creation")],
        ("Price identification", "M5"),                        # M5 scope: price identification
        *[(p, "M6a") for p in (                                # M6a's spec, Exit; the roadmap's release table
            "Trap ", "Flying/levitation vs floor traps", "#untrap", "Monsters triggering traps",
            "Teleport within level", "Teleport control", "Level teleport", "Locked doors in levels",
            "Room-and-corridor", "Doors, secret doors", "Vaults and vault", "Fountains, sinks, thrones",
            "Keys, lock picks", "#force", "Pick-axe", "Digging (dig.c", "Gas clouds")],
        *[(p, "M6b") for p in (                                # M6b: the level language and the dungeon
            "Lit/dark rooms", "Shops (by type)", "Temples / priests", "Zoos", "Themed rooms",
            "Dungeon structure", "Gnomish Mines", "Minetown", "Mines' End", "Sokoban", "Oracle", "Big Room",
            "Rogue level", "Quest per role", "Medusa", "Tutorial levels", "Special-level engine",
            "Stairs and branch", "Level persistence")],
        *[(p, "M6c") for p in (                                # M6c: the castle down to the planes
            "Fort Ludios", "Castle", "Drawbridge", "Valley", "Gehennom", "Demon lairs", "Vlad",
            "Wizard's Tower", "Vibrating square", "Moloch", "Elemental Planes", "Astral Plane")],
        *[(p, "M7") for p in (                                 # M7 scope: effects for the object types
            "Potions:", "Potion vapors", "Dipping", "Alchemy", "Scrolls:", "Scroll of", "Remove curse",
            "Confused/blind scroll", "Spellbook", "Wand", "Ray ", "IMMEDIATE", "Zapping while",
            "Breaking wands", "Lamps", "Magic lamp", "Invocation tools", "Horns, whistles", "Mirror",
            "Stethoscope", "Unicorn horn", "Magic marker", "Detection", "Engrave-testing", "Polypiling")],
        ("Bones files", "M8"),                                 # M8 scope: bones
    ],
}
SECTION_RULES = {
    "hero.md": [
        ("Experience", None), ("Attributes", None),            # M2 exit
        ("Wielding", "M3"), ("Armor and accessories", "M3"),   # M3 exit
        ("", "M7"),                                            # M7 exit: the remaining hero.md sections
    ],
    "flow-ui.md": [
        ("A.", None), ("B.", None), ("C.", None),              # M1 and M2 exits
        ("D.", "M8"), ("F.", "M8"),                            # M8 exit
        ("E.", "M7"),                                          # M7 scope: roles, choices, starting kits
    ],
    "monsters-combat.md": [(s, "M5") for s in (                # M5 exit sections
        "makemon.c", "monmove.c", "mhitu.c", "muse.c", "dog.c", "shk.c", "vault.c", "wizard.c")],
}
# Roadmap scope by area, where the roadmap names the area's subject as one milestone's.
AREA_SCOPE = {"monsters": "M5",   # M5: "Monsters act like NetHack monsters."
              "levelgen": "M6c",  # what M6b left of the levels; it counts only while its milestone is open
              "hero": "M7"}       # M7: "the remaining hero systems"


# ---------------------------------------------------------------- sources

def load_index(path=INDEX):
    return {f["name"]: f for f in json.loads(Path(path).read_text())["functions"]}


def milestones(text):
    """-> {id: (title, released, files named in its scope)} from the roadmap."""
    out = {}
    for m in re.finditer(r"^### (M\d) — ([^·\n]+)·[^\n]*$", text, re.M):
        nxt = re.search(r"^##", text[m.end():], re.M)
        body = text[m.end():m.end() + nxt.start()] if nxt else text[m.end():]
        scope = body.split("**Scope:**")[-1].split("**Exit criteria.**")[0]
        entry = (m.group(2).strip(), "v0." in m.group(0), sorted(set(re.findall(r"\b(\w+\.c)\b", scope))))
        if m.group(1) in PARTS:
            out.update(parts(m.group(1), entry, text))
        else:
            out[m.group(1)] = entry
    return out


def parts(whole, entry, text):
    """The lettered parts of a milestone: a part is released when the Done table names it, and its files are
    those `c_file_milestones.toml` gives to it."""
    owners = tomllib.loads(FILE_OWNERS.read_text())["files"]
    done = re.search(r"^## Done\n(.*?)(?=^## |\Z)", text, re.S | re.M)
    return {p: (entry[0], entry[1] or re.search(rf"^\| v[\d.]+ \| {p}\b", done.group(1) if done else "", re.M) is not None,
                sorted(f for f, m in owners.items() if m == p))
            for p in PARTS[whole]}


def split_cells(line):
    """Cells of a Markdown table row; a | inside backticks is text, \\` is no backtick."""
    out, cur, tick = [], "", False
    for ch in line.strip():
        if ch == "`" and not cur.endswith("\\"):
            tick = not tick
        if ch == "|" and not tick:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    return out[1:]


NAME_RE = re.compile(r"(?<![\w.])([A-Za-z_]\w*\*?(?:/[A-Za-z_]\w*\*?)*)(?!\w|\.\w)")
LINES_RE = re.compile(r"(\w+\.c):\s*(\d+(?:\s*[-–]\s*\d+)?(?:\s*[,/]\s*\d+(?:\s*[-–]\s*\d+)?)*)")


def is_citation(cell, m):
    """A bare word names a function only where a C reference puts one: in backticks,
    right after `file.c`, `file.c:` or `file.c:123`, before `(`, or spelled like code."""
    tok = m.group(1)
    return (cell[:m.start()].count("`") % 2 == 1 or re.search(r"[_\d*/]", tok) is not None
            or re.search(r"\.c:?\s*(\d+(\s*[-–,/]\s*\d+)*\s*)?$", cell[:m.start()]) is not None
            or re.match(r"\s*\(", cell[m.end():]) is not None)


def cited(cell, index):
    """Mechanics functions a parity C-reference cell names or points into. A line
    number followed by a name stands for that name: the tables' line numbers can be
    stale, their names are not."""
    out = set()
    for m in NAME_RE.finditer(cell):
        if not is_citation(cell, m):
            continue
        parts = m.group(1).split("/")
        stem = parts[0][:parts[0].rfind("_") + 1]
        for i, p in enumerate(parts):
            if p.endswith("*"):
                out |= {n for n in index if n.startswith(p[:-1])}
            elif p in index:
                out.add(p)
            elif i and stem + p in index:
                out.add(stem + p)
    for m in LINES_RE.finditer(cell):
        if re.match(r"\s*`?[A-Za-z_]", cell[m.end():]):
            continue
        for part in re.split(r"\s*[,/]\s*", m.group(2)):
            lo, _, hi = part.replace("–", "-").partition("-")
            lo, hi = int(lo), int(hi or lo)
            out |= {n for n, f in index.items()
                    if f["file"] == m.group(1) and f["line"] <= hi and f["end"] >= lo}
    return out - PRIMITIVES


def first_rule(rules, text):
    """-> (matched, milestone) of the first rule whose prefix starts `text`."""
    return next(((True, ms) for prefix, ms in rules if text.startswith(prefix)), (False, None))


def parity_rows(doc, text, index):
    """-> rows: {doc, section, feature, milestone, section_ms, cites}."""
    rows, section, head, prev = [], "", None, None
    for line in text.splitlines():
        if line.startswith("## "):
            section, head = line[3:].strip(), None
        if not line.startswith("|"):
            prev = None
            continue
        cells = split_cells(line)
        if set(line.strip()) <= set("|-: "):
            head = [c.lower() for c in prev or []]
            continue
        prev = cells
        bold = [c for c in cells if c.startswith("**")]
        if head is None or not any("c reference" in h for h in head):
            continue
        if bold and all(not c or c.startswith("**") for c in cells):
            section = bold[0].strip("*").strip()
            continue
        col = next(i for i, h in enumerate(head) if "c reference" in h)
        feat = next(i for i, h in enumerate(head) if h in ("mechanic", "feature", "behavior"))
        if len(cells) <= max(col, feat):
            continue
        feature = " ".join(re.sub(r"[`\\]", "", cells[feat]).split())
        by_row = first_rule(ROW_RULES.get(doc, []), feature)
        by_section = first_rule(SECTION_RULES.get(doc, []), section)
        rows.append({"doc": doc, "section": section, "feature": feature,
                     "milestone": (by_row if by_row[0] else by_section)[1],
                     "section_ms": by_section[1], "cites": sorted(cited(cells[col], index))})
    return rows


def load_rows(index, parity=PARITY):
    return [r for d in PARITY_DOCS for r in parity_rows(d, (Path(parity) / d).read_text(), index)]


def idle_rules(rows):
    """Rules that match no parity row: a renamed row or section silently loses its milestone."""
    out = []
    for kind, table, key in (("row", ROW_RULES, "feature"), ("section", SECTION_RULES, "section")):
        for doc, rules in table.items():
            out += [f"{doc} {kind} {prefix!r}" for prefix, _ in rules
                    if not any(r["doc"] == doc and r[key].startswith(prefix) for r in rows)]
    return out


TASK_RE = re.compile(r"^### Task ([^:]+):(.*)$")
NAMING_RE = re.compile(r"\b(card|sheet|sheets)\b", re.I)


def default_ctree(index_path=INDEX):
    """The C tree (the index, then the C source) that resolves a **Ports** list."""
    src = str(nhv.tree(ROOT))
    return engine_map.CTree(ROOT, src, index_path)


def plan_tasks(text, index, c=None):
    """-> [(task, lane, names, ports)]: `ports` is true when the task has a **Ports** line.

    A task with a **Ports** line takes exactly the functions on it that resolve (`c.resolved`: the index or
    the C source, as `engine_map.card_functions` reads it; without `c`, the index). Without one, the
    mechanics functions named for a card or a sheet.
    """
    tasks, cur = [], None
    for line in text.splitlines():
        m = TASK_RE.match(line)
        if m:
            lane = re.search(r"\blane `(\w+)`", m.group(2))
            cur = [m.group(1), lane.group(1) if lane else "", [], False, []]
            tasks.append(cur)
            continue
        if line.startswith(("## ", "---")):
            cur = None
        if cur is None:
            continue
        if line.startswith("**Ports**"):
            cur[4].append(line)
        s = line.strip()
        if NAMING_RE.search(line) and not s.startswith("**Files"):
            cur[3] = True
        elif not s or s.startswith(("- [ ]", "**", "- **")):
            cur[3] = False
        if cur[3]:
            for tok in re.findall(r"`([^`]*)`", line):
                tok = re.sub(r"^(python3 \S+ )?--(card|sheet) ", "", tok.strip())
                tok = re.sub(r"^\w+\.c[: ]", "", tok)
                name = re.match(r"[A-Za-z_]\w*", tok)
                if name and name.group(0) in index and name.group(0) not in cur[2]:
                    cur[2].append(name.group(0))
    ok = c.resolved if c else (lambda w: w in index)
    return [(t, lane, engine_map.ports_names(ports, ok) if ports else names, bool(ports))
            for t, lane, names, _, ports in tasks]


def plan_slices(text, index, c=None):
    """-> [(task, lane, [functions named for a card or a sheet, or on the **Ports** line])]."""
    return [t[:3] for t in plan_tasks(text, index, c)]


def measure(names, index):
    fs = [index[n] for n in names]
    return {"functions": len(fs), "lines": sum(f["end"] - f["line"] for f in fs),
            "draws": sum(f["rng"] for f in fs), "messages": sum(f["msg"] for f in fs)}


def measure_ports(names, c):
    """Size of a **Ports** list as `engine_map.EngineMap.size` counts it: C lines are `end - line + 1`."""
    recs, seen = [], set()
    for n in names:
        for r in c.resolve(n):
            if (r["file"], r["name"]) not in seen:
                seen.add((r["file"], r["name"]))
                recs.append(r)
    return {"functions": len(recs), "lines": sum(r["end"] - r["line"] + 1 for r in recs),
            "draws": sum(r.get("rng", 0) for r in recs), "messages": sum(r.get("msg", 0) for r in recs)}


def calibrate(plans, index, c=None):
    """-> (rows of (plan, task, size), cap): the median engine slice of the plans."""
    rows = []
    for p in plans:
        skip = not_a_slice(p)
        tasks = plan_tasks(Path(p).read_text(), index, c)
        check_lanes(p, tasks)
        for task, lane, names, ports in tasks:
            if lane in ENGINE_LANES and names and task not in skip:
                size = measure_ports(names, c) if ports and c else measure([n for n in names if n in index], index)
                rows.append((Path(p).name, task, size))
    cap = {d: statistics.median(r[2][d] for r in rows) for d in DIMS}
    return rows, cap


# ---------------------------------------------------------------- graph and clusters

def graph(index):
    """-> (unported names, {name: unported callees}); fixed points cut the graph."""
    free = {n for n, f in index.items() if not f["rust_src"] and n not in PRIMITIVES}
    return free, {n: sorted(c for c in index[n]["calls"] if c in free and c != n) for n in free}


def sccs(nodes, adj):
    """Tarjan, iterative and deterministic: -> sorted components, callees first."""
    num, low, on, stack, out = {}, {}, set(), [], []
    for root in sorted(nodes):
        if root in num:
            continue
        work = [(root, 0)]
        while work:
            v, i = work[-1]
            if i == 0:
                num[v] = low[v] = len(num)
                stack.append(v)
                on.add(v)
            if i < len(adj[v]):
                work[-1] = (v, i + 1)
                w = adj[v][i]
                if w not in num:
                    work.append((w, 0))
                elif w in on:
                    low[v] = min(low[v], num[w])
                continue
            work.pop()
            if work:
                low[work[-1][0]] = min(low[work[-1][0]], low[v])
            if low[v] == num[v]:
                comp = []
                while not comp or comp[-1] != v:
                    comp.append(stack.pop())
                    on.discard(comp[-1])
                out.append(sorted(comp))
    return out


def fits(names, index, cap):
    s = measure(names, index)
    return all(s[d] <= cap[d] for d in CAPPED)


def postorder(names, adj):
    """Callee-first order of `names` along their own edges."""
    inside, seen, out = set(names), set(), []
    for root in sorted(names):
        if root in seen:
            continue
        seen.add(root)
        work = [(root, iter(adj[root]))]
        while work:
            v, it = work[-1]
            nxt = next((w for w in it if w in inside and w not in seen), None)
            if nxt is None:
                work.pop()
                out.append(v)
            else:
                seen.add(nxt)
                work.append((nxt, iter(adj[nxt])))
    return out


def split(names, adj, index, cap):
    """Cut a group above the cap: by file, then into callee-first runs that fit."""
    if fits(names, index, cap):
        return [sorted(names)]
    pieces, order = [], postorder(names, adj)
    for file in sorted({index[n]["file"] for n in names}):
        cur = []
        for n in (n for n in order if index[n]["file"] == file):
            if cur and not fits(cur + [n], index, cap):
                pieces.append(sorted(cur))
                cur = []
            cur.append(n)
        pieces.append(sorted(cur))
    return pieces


class Groups:
    """Function groups that merge only while they stay within the cap."""

    def __init__(self, parts, adj, index, cap):
        self.of = {n: i for i, p in enumerate(parts) for n in p}
        self.members = {i: list(p) for i, p in enumerate(parts)}
        self.adj, self.index, self.cap = adj, index, cap

    def callers(self):
        out = {g: set() for g in self.members}
        for n, cs in self.adj.items():
            for c in cs:
                if self.of[n] != self.of[c]:
                    out[self.of[c]].add(self.of[n])
        return out

    def merge(self, a, b):
        """-> the surviving group, or None when the two would not fit."""
        if a == b or not fits(self.members[a] + self.members[b], self.index, self.cap):
            return None
        a, b = min(a, b), max(a, b)
        for n in self.members.pop(b):
            self.of[n] = a
            self.members[a].append(n)
        return a

    def primary(self, g):
        """The file that holds most of the group's C lines."""
        by = {}
        for n in self.members[g]:
            f = self.index[n]
            by[f["file"]] = by.get(f["file"], 0) + f["end"] - f["line"] + 1
        return max(sorted(by), key=by.get)


def single_callers(gs):
    """A group called from one other group only joins it, callees first."""
    merged = True
    while merged:
        merged = False
        for g, callers in sorted(gs.callers().items()):
            if len(callers) == 1 and gs.merge(next(iter(callers)), g) is not None:
                merged = True
                break


def linked_same_file(gs):
    """Groups that call each other and live in the same file join, most calls first."""
    merged = True
    while merged:
        merged = False
        prim = {g: gs.primary(g) for g in gs.members}
        pairs = {}
        for n, cs in gs.adj.items():
            for c in cs:
                a, b = sorted((gs.of[n], gs.of[c]))
                if a != b and prim[a] == prim[b]:
                    pairs[(a, b)] = pairs.get((a, b), 0) + 1
        for a, b in sorted(pairs, key=lambda k: (-pairs[k], k)):
            if gs.merge(a, b) is not None:
                merged = True
                break


def pack_same_file(gs, hint):
    """What is left of one file with one milestone hint packs in source order."""
    buckets = {}
    for g in sorted(gs.members):
        buckets.setdefault((gs.primary(g), hint(gs.members[g])[0] or ""), []).append(g)
    for key in sorted(buckets):
        bins = []
        for g in sorted(buckets[key], key=lambda g: min(gs.index[n]["line"] for n in gs.members[g])):
            for k, b in enumerate(bins):
                won = gs.merge(b, g)
                if won is not None:
                    bins[k] = won
                    break
            else:
                bins.append(g)


def cluster(index, cap, hint):
    """-> (clusters as sorted name lists, the cut graph, its strongly connected parts)."""
    free, adj = graph(index)
    parts, comps = [], sccs(free, adj)
    for comp in comps:
        parts += split(comp, adj, index, cap)
    gs = Groups(parts, adj, index, cap)
    single_callers(gs)
    linked_same_file(gs)
    pack_same_file(gs, hint)
    return sorted((sorted(m) for m in gs.members.values()), key=lambda m: m[0]), adj, comps


# ---------------------------------------------------------------- assignment and order

def scope_files(index, rows, ms, open_ms):
    """File -> milestone: the roadmap's scope text, and the files a ruled section names."""
    known, files = {f["file"] for f in index.values()}, {}
    for m in open_ms:
        for f in ms[m][2]:
            files.setdefault(f, m)
    for r in rows:
        if r["section_ms"] in open_ms:
            for f in re.findall(r"\b(\w+\.c)\b", r["section"]):
                if f in known:
                    files[f] = min(files.get(f, r["section_ms"]), r["section_ms"], key=open_ms.index)
    return files


def hinter(index, rows, ms):
    """-> hint(names) -> (milestone or None, reason, parity rows served)."""
    open_ms = [m for m, (_, released, _) in ms.items() if not released]
    by_fn = {}
    for r in rows:
        for n in r["cites"]:
            by_fn.setdefault(n, []).append(r)
    files = scope_files(index, rows, ms, open_ms)

    def first(found):
        return sorted(found, key=open_ms.index)[0] if found else None

    def hint(names):
        served = [r for n in names for r in by_fn.get(n, [])]
        for why, found in (
                ("rows", {r["milestone"] for r in served if r["milestone"] in open_ms}),
                ("file", {files[index[n]["file"]] for n in names if index[n]["file"] in files}),
                ("area", {m for m in (AREA_SCOPE.get(index[n]["area"]) for n in names) if m in open_ms})):
            if found:
                return first(found), why, served
        return None, "", served
    hint.open, hint.files = open_ms, files
    return hint


def assign(clusters, adj, hint):
    """-> one dict per cluster: names, milestone, why, rows, callees, callers, needed.

    `needed` is, for an unassigned cluster, the earliest milestone of an assigned
    cluster that reaches it through calls (through unassigned clusters only)."""
    of = {n: i for i, c in enumerate(clusters) for n in c}
    out = []
    for i, c in enumerate(clusters):
        ms, why, served = hint(c)
        out.append({"names": c, "milestone": ms, "why": why, "rows": served, "callers": set(),
                    "callees": sorted({of[w] for n in c for w in adj[n]} - {i}), "needed": ms})
    for i, c in enumerate(out):
        for j in c["callees"]:
            out[j]["callers"].add(i)
    rank = (hint.open + [None]).index
    changed = True
    while changed:
        changed = False
        for c in out:
            for j in c["callees"]:
                d = out[j]
                if d["milestone"] is None and rank(c["needed"]) < rank(d["needed"]):
                    d["needed"], changed = c["needed"], True
    return out


def order(cs, members):
    """Callees first among `members`; inside a cycle, the fewest callees still open first."""
    left, out = set(members), []
    while left:
        nxt = min(left, key=lambda i: (len(set(cs[i]["callees"]) & left), cs[i]["names"][0]))
        out.append(nxt)
        left.discard(nxt)
    return out


def label(cs, open_ms):
    """Give each cluster its id (M5-03; U-01 for unassigned, by the milestone that
    first needs it) in milestone order, callees first. -> indexes in page order."""
    rank = (open_ms + [None]).index
    for m in open_ms + [None]:
        members = [i for i, c in enumerate(cs) if c["milestone"] == m]
        by_need = [[i for i in members if cs[i]["needed"] == n] for n in open_ms + [None]]
        members = [i for part in by_need for i in order(cs, part)] if m is None else order(cs, members)
        for k, i in enumerate(members, 1):
            cs[i]["id"] = f"{m or 'U'}-{k:02d}"
            cs[i]["pos"] = rank(m), k
    return sorted(range(len(cs)), key=lambda i: cs[i]["pos"])


# ---------------------------------------------------------------- model

def plan_has_ports(plan):
    return any(l.startswith("**Ports**") for l in Path(plan).read_text().splitlines())


def build(index_path=INDEX, roadmap=ROADMAP, parity=PARITY, plans=PLANS, c=None):
    index = load_index(index_path)
    if c is None and any(plan_has_ports(p) for p in plans):
        c = default_ctree(index_path)
        if not (c.src / "src").is_dir():
            raise SystemExit(f"a plan has a **Ports** line and the C source is not at {c.src} (set NETHACK_SRC)")
    ms = milestones(Path(roadmap).read_text())
    rows = load_rows(index, parity)
    calib, cap = calibrate(plans, index, c)
    hint = hinter(index, rows, ms)
    clusters, adj, comps = cluster(index, cap, hint)
    cs = assign(clusters, adj, hint)
    seq = label(cs, hint.open)
    return {"index": index, "ms": ms, "rows": rows, "calib": calib, "cap": cap, "hint": hint,
            "adj": adj, "cs": cs, "seq": seq, "comps": comps, "plans": [Path(p) for p in plans], "c": c}


# ---------------------------------------------------------------- page

def sums(cs, idx, index):
    return measure([n for i in idx for n in cs[i]["names"]], index)


def fn_cell(names, index):
    by = {}
    for n in sorted(names, key=lambda n: (index[n]["file"], index[n]["line"])):
        by.setdefault(index[n]["file"], []).append(n)
    return "; ".join(f"{f}: " + ", ".join(ns) for f, ns in by.items())


def rows_cell(rows):
    seen = []
    for r in rows:
        key = f"{r['doc'][:-3]}: {r['feature']}".replace("|", "\\|")
        if key not in seen:
            seen.append(key)
    return "; ".join(seen) or "-"


def render_how(m):
    index, cap, comps, adj = m["index"], m["cap"], m["comps"], m["adj"]
    ported = sum(1 for f in index.values() if f["rust_src"])
    prim = sum(1 for n in index if n in PRIMITIVES and not index[n]["rust_src"])
    big = sorted((c for c in comps if len(c) > 1), key=len, reverse=True)
    out = ["## How it is derived", "",
           f"- **Graph.** {len(index)} mechanics functions. {ported} are ported (`rust_src` is not empty) and "
           f"{prim} more are c_logic's own draw, message and prompt primitives (`You`, `yn_function`, ...): "
           f"both are fixed points that cut the graph. {len(adj)} unported functions remain, with "
           f"{sum(len(v) for v in adj.values())} calls among them.",
           f"- **Clusters.** Strongly connected parts first: {len(big)} with more than one function "
           f"({', '.join(str(len(c)) for c in big)} functions); a part above the slice size is cut by file, "
           "then into callee-first runs. Then a group called from one group only joins it; then groups that "
           "call each other in the same file join; then what is left of a file packs in source order, "
           "one milestone hint at a time. No merge goes above the slice size; a single function above it "
           "is a cluster of its own.",
           f"- **Slice size.** The median engine slice of the {join_and(plan_label(p) for p in m['plans'])} plans (below): at most "
           f"{cap['functions']:g} functions and {cap['lines']:g} C lines (`end - line`). Draws and messages "
           "are shown, not capped.",
           "- **Milestone.** Through the parity rows that cite a cluster's functions in their C column "
           "(the earliest open milestone among them; a row's milestone comes from the roadmap's exit "
           "criteria and scope, rules in the script). Else the roadmap's scope by file (the `.c` files the "
           "scope names, and those a ruled parity section names), else by area ("
           + ", ".join(f"`{a}` {ms}" for a, ms in AREA_SCOPE.items())
           + "). Else unassigned, with the first milestone that calls it.",
           "- **Order.** Inside a milestone a cluster's callees come first; in a cycle, the cluster with "
           "the fewest open callees goes first. *Later* lists the callees that sit in a later milestone "
           "or are unassigned: the order of the milestones runs against the calls there.", ""]
    return out


def render_calib(m):
    plans = m["plans"]
    skipped = [f"{plan_label(p)} {join_and(sorted(not_a_slice(p)))}" for p in plans if not_a_slice(p)]
    out = ["### Slice size", "",
           f"Each engine slice (lanes {join_and('`' + l + '`' for l in sorted(ENGINE_LANES))}) of the "
           f"{join_and(plan_label(p) for p in plans)} plans, measured over the mechanics functions it names for a "
           "card or a sheet; for a task with a **Ports** line, over exactly the functions on it, read from the "
           "C source as well as the index, C lines as `end - line + 1`. "
           + (f"Left out, as they port no mechanics: {join_and(skipped)}. " if skipped else "")
           + "", "",
           "| Plan | Slice | Functions | C lines | Draws | Messages |", "|---|---|---:|---:|---:|---:|"]
    for plan, task, s in m["calib"]:
        out.append(f"| {plan[:13]} | {task} | " + " | ".join(str(s[d]) for d in DIMS) + " |")
    out.append("| **median** | | " + " | ".join(f"**{m['cap'][d]:g}**" for d in DIMS) + " |")
    return out + [""]


def render_totals(m):
    cs, index, hint = m["cs"], m["index"], m["hint"]
    out = ["## Totals", "",
           "Unassigned clusters are split by the first milestone that calls them, directly or through "
           "other unassigned clusters.", "",
           "| Milestone | Clusters | Functions | C lines | Draws | Messages | by rows | by file | by area |",
           "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    groups = [(f"{ms} {m['ms'][ms][0]}", lambda c, ms=ms: c["milestone"] == ms) for ms in hint.open]
    groups += [(f"unassigned, first called from {ms or 'no milestone'}",
                lambda c, ms=ms: c["milestone"] is None and c["needed"] == ms) for ms in hint.open + [None]]
    for name, keep in groups:
        idx = [i for i, c in enumerate(cs) if keep(c)]
        if not idx:
            continue
        s = sums(cs, idx, index)
        why = [sum(1 for i in idx if cs[i]["why"] == w) for w in ("rows", "file", "area")]
        out.append(f"| {name} | {len(idx)} | " + " | ".join(str(s[d]) for d in DIMS) + " | "
                   + " | ".join(map(str, why)) + " |")
    s = sums(cs, range(len(cs)), index)
    out.append(f"| all | {len(cs)} | " + " | ".join(str(s[d]) for d in DIMS) + " | | | |")
    return out + [""]


def render_against(m):
    cs, hint = m["cs"], m["hint"]
    rank = (hint.open + [None]).index
    pairs = {}
    for c in cs:
        for j in c["callees"]:
            d = cs[j]
            if rank(d["milestone"]) > rank(c["milestone"]):
                key = (c["milestone"], d["milestone"])
                calls = sum(1 for n in c["names"] for w in m["adj"][n] if w in d["names"])
                p = pairs.setdefault(key, [0, set(), set()])
                p[0] += calls
                p[1].add(c["id"])
                p[2].add(d["id"])
    out = ["## Calls against the milestone order", "",
           "Calls from a cluster into a cluster of a later milestone, or into an unassigned one.", "",
           "| From | Into | Calls | Calling clusters | Called clusters |", "|---|---|---:|---:|---:|"]
    for (a, b), (n, x, y) in sorted(pairs.items(), key=lambda kv: (rank(kv[0][0]), rank(kv[0][1]))):
        out.append(f"| {a} | {b or 'unassigned'} | {n} | {len(x)} | {len(y)} |")
    return out + [""]


def render_milestone(m, ms):
    cs, index, hint = m["cs"], m["index"], m["hint"]
    rank = (hint.open + [None]).index
    idx = [i for i in m["seq"] if cs[i]["milestone"] == ms]
    s = sums(cs, idx, index)
    out = [f"## {ms} — {m['ms'][ms][0]}" if ms else "## Unassigned", "",
           f"{len(idx)} clusters, {s['functions']} functions, {s['lines']} C lines, "
           f"{s['draws']} draws, {s['messages']} messages.", ""]
    if ms:
        out += ["| # | Functions | Lines | Draws | Msgs | Why | Parity rows | Later |",
                "|---|---|---:|---:|---:|---|---|---|"]
    else:
        out += ["No parity row, scope file or area places these. *First called from* is the earliest "
                "milestone that calls one, directly or through other unassigned clusters; *Callers* are "
                "the clusters that call it from there.", "",
                "| # | Functions | Lines | Draws | Msgs | First called from | Callers | Parity rows |",
                "|---|---|---:|---:|---:|---|---|---|"]
    for i in idx:
        c = cs[i]
        s = measure(c["names"], index)
        head = (f"| {c['id']} | {fn_cell(c['names'], index)} | {s['lines']} | {s['draws']} | "
                f"{s['messages']} | ")
        if ms:
            later = sorted({cs[j]["id"] for j in c["callees"] if rank(cs[j]["milestone"]) > rank(ms)})
            out.append(head + f"{c['why']} | {rows_cell(c['rows'])} | {', '.join(later) or '-'} |")
        else:
            callers = sorted((cs[j] for j in c["callers"] if c["needed"] and (
                cs[j]["milestone"] == c["needed"] or cs[j]["needed"] == c["needed"])), key=lambda d: d["pos"])
            out.append(head + f"{c['needed'] or '-'} | {', '.join(d['id'] for d in callers) or '-'} | "
                       f"{rows_cell(c['rows'])} |")
    return out + [""]


def render(m):
    out = ["# Call clusters", "",
           "Generated by `scripts/plan/call_clusters.py` from `data/%s/logic-index.json`, " % nhv.data_name(root=ROOT) +
           f"[the roadmap](../roadmap.md), the parity tables and the {join_and(plan_label(p) for p in m['plans'])} plans; do not edit. "
           "`python3 scripts/plan/call_clusters.py --check` fails when this page is stale.", "",
           "The port work left, derived from the C call graph: each cluster is a group of unported "
           "mechanics functions that call each other, at most one slice of work, placed in a milestone "
           "and ordered so that callees come first.", ""]
    out += render_how(m) + render_calib(m) + render_totals(m) + render_against(m)
    for ms in m["hint"].open + [None]:
        out += render_milestone(m, ms)
    return "\n".join(out).rstrip("\n") + "\n"


# ---------------------------------------------------------------- compare

def compare(m, plan_text, milestone):
    """How a hand-made plan's engine slices fall into the clusters, as text lines."""
    index, cs = m["index"], m["cs"]
    of = {n: i for i, c in enumerate(cs) for n in c["names"]}
    slices = [(t, names) for t, lane, names in plan_slices(plan_text, index, m.get("c")) if lane in ENGINE_LANES and names]
    owners = {}
    for t, names in slices:
        for n in names:
            owners.setdefault(n, []).append(t)
    where = {}
    for n in owners:
        where.setdefault(cs[of[n]]["milestone"] or "unassigned" if n in of else "cut", []).append(n)
    out = [f"# Engine slices {', '.join(t for t, _ in slices)} against the clusters ({milestone})",
           f"named mechanics functions: {len(owners)}; "
           + "; ".join(f"{k}: {len(v)}" for k, v in sorted(where.items()))]
    for t, names in slices:
        cut = [n for n in names if n not in of]
        out.append(f"## {t}: {len(names)} named, {len(cut)} cut" + (f" ({', '.join(cut)})" if cut else ""))
        for i in sorted({of[n] for n in names if n in of}, key=lambda i: cs[i]["pos"]):
            c = cs[i]
            other = sorted({o for n in c["names"] for o in owners.get(n, []) if o != t})
            rest = [n for n in c["names"] if n not in owners]
            out.append(f"- {c['id']} ({c['why'] or 'first called from ' + (c['needed'] or 'no milestone')}): "
                       + ", ".join(n for n in c["names"] if t in owners.get(n, []))
                       + (f" | also named by {', '.join(other)}" if other else "")
                       + (f" | not named: {', '.join(rest)}" if rest else ""))
        away = [f"{n} -> {cs[of[n]]['id']}" for n in names if n in of and cs[of[n]]["milestone"] != milestone]
        out.append(f"- elsewhere: {', '.join(away) or 'none'}")
    return out + compare_ties(m, owners, of, milestone)


def compare_ties(m, owners, of, milestone):
    cs, adj = m["cs"], m["adj"]
    spanned = sorted({of[n] for n in owners if n in of}, key=lambda i: cs[i]["pos"])
    shared = [i for i in spanned if len({t for n in cs[i]["names"] for t in owners.get(n, [])}) > 1]
    in_clusters = sorted({n for i in spanned for n in cs[i]["names"]} - set(owners))
    callees = sorted({w for n in owners if n in adj for w in adj[n]} - set(owners))
    mine = [i for i, c in enumerate(cs) if c["milestone"] == milestone]

    def by_ms(names):
        got = {}
        for n in names:
            got.setdefault(cs[of[n]]["milestone"] or "unassigned", []).append(n)
        return "; ".join(f"{k} {len(v)}" for k, v in sorted(got.items()))
    out = [f"## Clusters that more than one slice names: {len(shared)}"]
    for i in shared:
        tasks = {}
        for n in cs[i]["names"]:
            for t in owners.get(n, []):
                tasks.setdefault(t, []).append(n)
        out.append(f"- {cs[i]['id']}: " + "; ".join(f"{t} ({', '.join(ns)})" for t, ns in sorted(tasks.items())))
    out += [f"## Ties the cards do not name",
            f"- in the clusters the slices span: {len(in_clusters)} ({by_ms(in_clusters)}): "
            + ", ".join(f"{n} ({cs[of[n]]['id']})" for n in in_clusters),
            f"- unported direct callees of named functions: {len(callees)} ({by_ms(callees)}): "
            + ", ".join(f"{n} ({cs[of[n]]['id']})" for n in callees),
            f"## {milestone} clusters no slice names a function of"]
    for i in sorted(mine, key=lambda i: cs[i]["pos"]):
        if not set(cs[i]["names"]) & set(owners):
            out.append(f"- {cs[i]['id']} ({cs[i]['why']}): {', '.join(cs[i]['names'])}")
    return out


# ---------------------------------------------------------------- main

def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--check", action="store_true", help="exit 1 if the page is stale")
    ap.add_argument("--compare", metavar="PLAN", help="print how PLAN's slices fall into clusters")
    ap.add_argument("--milestone", default="M3", help="the milestone PLAN delivers (with --compare)")
    ap.add_argument("--out", default=str(OUT))
    a = ap.parse_args(argv)
    m = build()
    if a.compare:
        print("\n".join(compare(m, Path(a.compare).read_text(), a.milestone)))
        return 0
    text, idle = render(m), idle_rules(m["rows"])
    for rule in idle:
        print("rule matches no parity row: " + rule, file=sys.stderr)
    if a.check:
        stale = not Path(a.out).exists() or Path(a.out).read_text() != text
        if stale:
            print(f"stale (run scripts/plan/call_clusters.py): {a.out}", file=sys.stderr)
        return 1 if stale or idle else 0
    Path(a.out).write_text(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
