#!/usr/bin/env python3
"""The C call tree against the engine: the ports, the calls each port leaves out, and an owner for every unported function.

  (no flag)        write docs/parity/call-tree.md
  --plan P         the tree of plan P: for each card, its **Ports**, the calls their Rust leaves out,
                   and every unported function they reach, transitively, with its owner
  --check          with --plan: exit 1 when a function the plan's ports reach has no owner;
                   without: exit 1 when docs/parity/call-tree.md is stale
  --json           print the data instead

Inputs: data/<version>/call-graph.json (scripts/extract/c_calls.py: every C function, calls, callbacks,
dispatch tables, from clang's AST), every fn of crates/ from syn (tools/rust-calls), the plan's cards,
scripts/plan/c_file_milestones.toml.

A C function is *ported* when a non-test Rust fn cites it in a comment of its own (`// C: file.c func`,
`file.c:123` inside the function's lines) that is not a `not modelled` / `not ported` marker. A Rust fn
*makes* a C call when it, or an untagged helper it calls (up to four calls deep), calls a fn that cites
the callee. A marker in the port that names the callee excuses the call. An unported function's owner,
in order: a marker naming it with an owner (a milestone after the plan's, an F/T/GR row, a card); a card of the plan
that names it; the milestone of its file. The plan's milestone comes from its file name (`-m5c-` is M5c): a
marker that names it excuses nothing, since the plan's cards must clear it. A file of a shipped milestone owns nothing: such a function is
unrouted.
"""
import argparse
import json
import re
import subprocess
import sys
import tomllib
from collections import defaultdict, deque
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "extract"))
sys.path.insert(0, str(ROOT / "scripts" / "plan"))
import c_logic as cl  # noqa: E402

GRAPH = cl.nhv.data_dir(ROOT) / "call-graph.json"
MILESTONES = ROOT / "scripts" / "plan" / "c_file_milestones.toml"
PAGE = ROOT / "docs" / "parity" / "call-tree.md"
TOOL = ROOT / "tools" / "rust-calls"
TOOL_BIN = ROOT / "target" / "rust-calls" / "release" / "rust-calls"
DEPTH = 4

# C's error paths: a bug's report, never a game's play. Through them every function that might
# fail looked as if it drew or printed (`an` -> `panic` -> ... -> `wipeout_text`'s rn2).
ERROR_PATHS = {"panic", "impossible", "NH_abort", "nh_terminate", "raw_printf", "vraw_printf", "paniclog",
               "nhassert_failed", "NH_panictrace_libc", "NH_panictrace_gdb", "sanity_check", "config_error_add"}
# calls whose callee draws only on a branch the caller never takes: erode_obj_text seeds
# wipeout_text with o_id ^ ubirthday (read.c:94), and a seed draws nothing (engrave.c:133)
SEEDED = {("erode_obj_text", "wipeout_text")}
# C functions that are a plain assignment in Rust (`dungeon.c` `assign_level`: `*dest = *src`).
PLAIN = {"assign_level"}
# display.h's `cmap_walls_to_glyph` asks `In_mines` for the picture of a wall alone; the engine has no such glyphs.
GLYPH_MINES = {(f, "In_mines") for f in (
    "back_to_glyph", "bhit", "boomhit", "display_monster", "explode", "feel_location", "find_trap", "glyph_at",
    "make_gas_cloud", "map_trap", "mfndpos", "newsym", "unmap_object", "you_aggravate")}
# what is no call in the engine, whatever a marker says: `picking_lock` compares go.occupation with
# picklock and never calls it (lock.c:19, 32); the gold a fountain takes is a number here, not an
# object that `delobj` removes (fountain.c:521); a timer's type is a number of C's `enum timeout_types`, whose
# table of functions `nhl_get_timertype` does not read; `dealloc_obj` frees what an object holds
# M6b C3: `makelevel`'s guard against a game without dungeons, which `new_game` has made, and the quest's locate
# level, which the engine keeps in its topology (mklev.c:1262, 1280); a migrant keeps its dungeon and its level, no
# ledger number (dog.c:942); the end page is the frontends' (end.c:1535, nethacked-agent rip.rs)
# M6b V1: a look records the ground she sees: `update_memory` writes `last_seen` after her step and before what the
# square does to her (hack.c:2972), when she leaves a level (do.c:1625) and at the end of an action that took time;
# a square she feels is recorded by `_map_location`'s port (display.c:469); the end's pages are the frontends'
# (endpages.rs `overview_page`)
# M7a B1: an `impossible`'s words name the object and the monster, which no play shows (light.c:837, mkobj.c:3326);
# `cant_finish_meal` compares go.occupation with eatfood and sets a stand-in for the call after it (eat.c:3902);
# `weffects` hands bhito to `bhit`, whose ZAPPED_WAND port (`bhit_zapped`) calls it for itself (zap.c:3448), and so
# does the port of the `bhitpile` that `do_break_wand` hands it to (apply.c:4100);
# a box's record keeps its own weight, and `weight` adds what is in it (mkobj.c:1549);
# what `restgamestate` has `set_uasmon` make anew of the hero's form, the engine's save holds (restore.c:627)
# (the merged wave) `dopray` and `book_cursed` name a callback: `AfterNmv::PrayerDone` and `Occupation::Studying`
# stand for prayer_done and learn, and the loop calls them (pray.c:2263, spell.c:346); the frontend asks which spell
# with `spell_rows` and what to dip with `dip_hands_ok` (spell.c:781, potion.c:2279); `hold_another_object` allows her
# the burden she has (potion.c:2248); `dig_check` refuses her an altar before `dig` comes to its wrath (dig.c:428);
# `hitval` and `dmgval` read their Target's `hates_blessings`, which `weapon_target` fills (weapon.c:164, 327);
# an engraving is a part of the ground she remembers, which `map_background`'s port records (display.c:461);
# `flashburn` says the words of `doengrave`'s flash and blinds her as it does (engrave.c:1248, zap.c)
# the filter of `use_stone`'s question is the agent crate's, in `filters.rs` (apply.c, invent.c)
# `jims_patient` tells a person from an it as `pronoun_gender` does; `simpleonames` serves a named fruit only, which the
# engine has not; inside a swallower `loot_mon` and `dopickup` are one step, as no swallower bears a saddle; the
# purse is a number, never quivered; `trapname` is handed over as a function; C says "impossible" of a leashed
# monster that is caught up and of a steed that `keepdogs` leaves behind
# `use_whip` queues itself again by `canned_rub`, where C puts `doapply` in the command queue
# the question of `use_grease` takes `grease_ok` as a field of its `getobj` table; `set_trap` is run as an occupation
# (`Occupation`), where C hands over its address; `unsplitobj` finds no stack for a lump that `freeinv` took out, and
# does nothing (mkobj.c); an item's weight is computed when it is read, `hornoplenty` has no `owt` to set
# `gulpum` puts the lights out by `gulp_snuffs_lights` and names `Finish_digestion` as an `AfterNmv`; the breath and
# the spit go on from the direction's answer (`dobreathe_aimed`, `dospit_aimed`); `dogaze` asks between two monsters,
# and its blow is five calls deep (`fiery_gaze`, `gazed_back`); the words of `tiphat` take the gender from the view
NO_CALL = {("gulpum", "snuff_lit"), ("gulpum", "Finish_digestion"), ("domonability", "dospit"),
           ("dobreathe", "ubreatheu"), ("dobreathe", "ubuzz"), ("dogaze", "destroy_items"),
           ("dogaze", "ignite_items"), ("dogaze", "killed"), ("dogaze", "done"), ("tiphat", "pronoun_gender"),
           ("use_stone", "any_obj_ok"), ("use_grease", "grease_ok"), ("use_trap", "set_trap"), ("doapply", "set_trap"),
           ("use_royal_jelly", "unsplitobj"), ("hornoplenty", "weight"), ("use_whip", "doapply"),
           ("its_dead", "pronoun_gender"), ("use_stethoscope", "simpleonames"), ("loot_mon", "pickup"),
           ("dopickup", "loot_mon"), ("reverse_loot", "remove_worn_item"), ("mount_steed", "trapname"),
           ("mon_catchup_elapsed_time", "m_unleash"), ("keepdogs", "dismount_steed"), ("dopray", "prayer_done"), ("book_cursed", "learn"), ("getspell", "dospellmenu"),
           ("dodip", "dip_hands_ok"), ("hold_potion", "near_capacity"), ("dig", "altar_wrath"),
           ("hitval", "mon_hates_blessings"), ("dmgval", "mon_hates_blessings"),
           ("map_location", "engr_at"), ("doengrave", "make_blinded"),
           ("picking_lock", "picklock"), ("picking_at", "picklock"), ("dipfountain", "delobj"),
           ("l_obj_gc", "obj_extract_self"),
           ("makelevel", "init_dungeons"), ("makelevel", "find_level"),
           ("migrate_to_level", "ledger_to_dnum"), ("migrate_to_level", "ledger_to_dlev"),
           ("really_done", "single_level_branch"), ("really_done", "In_quest"),
           ("newsym", "update_lastseentyp"), ("feel_location", "update_lastseentyp"),
           ("disclose", "show_overview"),
           ("obj_adjust_light_radius", "xname"), ("insane_object", "doname"), ("insane_object", "x_monnam"),
           # setworn(0, W_SWAPWEP) itself, whose Rust hands on the lines an artifact says when she loses it
           ("glibr", "setuswapwep"),
           ("cant_finish_meal", "eatfood"), ("cant_finish_meal", "donull"), ("weffects", "bhito"),
           ("do_break_wand", "bhito"), ("restgamestate", "set_uasmon"), ("shrink_glob", "container_weight"),
           ("dodown", "goto_hell"),  # `uescaped_shaft` sends every hole she has seen to `dotrap` (do.c:1282)
           ("create_object", "remove_object"),  # obj_extract_self takes the object off the floor
           ("selection_do_grow", "random_wdir"),  # its caller draws W_RANDOM's direction and hands it over
           *(("nhl_get_timertype", f) for f in ("rot_corpse", "rot_organic", "revive_mon", "zombify_mon",
                                                "melt_ice_away", "shrink_glob", "burn_object", "hatch_egg",
                                                "fig_transform")),
           # M7b L1: an `impossible`'s words (timeout.c:1769); the lamp in flight goes back to where its thrower
           # holds it, and `bhit` puts it down (light.c:322)
           ("begin_burn", "xname"), ("show_transient_light", "remove_object"),
           # M7b D2, D1: the frontend counts the worn things and asks which to take off (do_wear.c:1837) and what to read
           # (read.c:358), and its end pages show the list of the genocided (end.c:665); the scroll asks for a class and
           # the answer comes to `do_class_genocide` (read.c:1735); a lit monster stands where the arena has it
           # (light.c:192)
           ("dotakeoff", "count_worn_stuff"), ("doremring", "count_worn_stuff"), ("doread", "read_ok"),
           # M7b E1, E2: a callback again, `Occupation::Eating` and `Occupation::OpeningTin` stand for eatfood and
           # opentin; `EatHere` asks `floorfood` and its answer comes to `doeat` (eat.c:2829), the offering's to
           # `answer_offer`, which takes the thing off the floor (eat.c:3624)
           *((f, "eatfood") for f in ("eating_dangerous_corpse", "eating_glob", "eatspecial", "lesshungry")),
           *((f, "opentin") for f in ("lesshungry", "Popeye", "start_tin", "newuhs")),
           ("doeat", "floorfood"), ("floorfood", "obj_extract_self"),
           # gold she eats comes out of her purse (eat.c:2426), and the food's name is `food_xname`'s (eat.c:2175); a
           # bag or a meal is asked for its place, which is `obj_here` (pickup.c:2687, eat.c:523)
           ("eatspecial", "useupall"), ("fprefx", "singular"), ("in_container", "obj_here"), ("eatfood", "obj_here"),
           ("disclose", "list_genocided"), ("seffect_genocide", "do_class_genocide"),
           ("do_light_sources", "get_mon_location"),
           # what found nothing comes back as `Detected::Nothing` with its line, and who read or drank says it with
           # `strange_feeling`; the letters that erosion took go to `wipeout_text` by the reader (read.c:94)
           ("gold_detect", "strange_feeling"), ("food_detect", "strange_feeling"),
           ("object_detect", "strange_feeling"), ("monster_detect", "strange_feeling"),
           ("trap_detect", "strange_feeling"), ("erode_obj_text", "wipeout_text"),
           # M7b A1, A2: the engine's mksobj makes the arrows without fail (artifact.c:1938), and taming reads no
           # scroll but does what the scroll does (artifact.c:1775). An artifact's name in a question is made with the
           # question: `dip_name` (potion.c:2286,2397), the prompts of a quivered or counted stack (wield.c:428,594); the
           # fruit of a kicked tree is no artifact (dokick.c:1152)
           ("invoke_create_ammo", "nothing_special"), ("invoke_taming", "seffects"),
           *((f, "undiscovered_artifact") for f in ("dodip", "dip_into", "dowield", "doquiver_core", "kick_nondoor")),
           # M7b R1: `borrow_gods` draws the role itself, for `randrole` belongs to the object of the choice, which is
           # gone by then (role.c:2069); a new world begins with 900 nutrition (u_init.c:1002); a hallucinated god's
           # role is drawn for the display only (pray.c:2591, M8); a role's skills are read from the ruleset's table
           # by `role_skill_max` (u_init.c:1096)
           ("role_init", "randrole"), ("u_init_misc", "init_uhunger"), ("halu_gname", "randrole"),
           ("restricted_spell_discipline", "skills_for_role"),
           # the menu's answer comes to `reveal_terrain` (cmd.c:1170)
           ("doterrain", "reveal_terrain")}
# A table of functions for Lua (`const DES: HostFns = &[("level_init", lspo_level_init), ...];`), and an entry
HOST_FNS = re.compile(r":\s*HostFns\s*=\s*&\[(.*?)\n?\];", re.S)
HOST_FN = re.compile(r'\(\s*"[^"]*",\s*(?:\w+::)*(\w+),?\s*\)')
LEAVES = cl.RNG | cl.MSG | set(cl.PROMPTS) | ERROR_PATHS  # how C draws, prints and asks: the engine has its own
from marker_defs import MARKER_RE, marker_owner  # one definition with check-markers-owned.py (GR12-20)
TAG_LIST = re.compile(r"(?:,\s*|\s+and\s+)([A-Za-z_]\w*)")  # the next name of a tag's list
PART_RE = re.compile(r"\bC:\s*part of\b(.*)")  # `// C: part of `x_monnam` (do_name.c)`: no port, a share of one
CITE_DOC = re.compile(r"\bC:?[ \t]+`([A-Za-z_]\w*)")  # C `savelife(how)` (end.c)
# The frontends and the save format cite C too, but port none of its mechanics: no fn of theirs is a port or a
# hop. The i18n crate is not one of them: the engine calls it, and C's text builders (`x_monnam`, `YMonnam`,
# `mon_nam`) are ported there (MESSAGES).
NOT_PORTS = ("nethacked-tui/", "nethacked-wasm/", "nethacked-py/", "nethacked-agent/",
             "nethacked-persistence/",
             "nethacked-sim/src/oracle")  # the trace loader cites the C it reads, and ports none of it
GENERIC = {"new", "get", "set", "init", "run", "main", "done", "reset", "update", "clear", "find", "next", "add",
           "remove", "insert", "push", "pop", "len", "is_empty", "contains", "default", "from", "into", "fmt"}
# A fn of the message crate ports a C text builder (returns `char *`); a tag of it that names any other C
# function names the function whose lines it renders: a share of it (`part of`), never its port
# (2026-12-20: `dismount_steed`'s message made the steed's logic look ported).
MESSAGES = ("nethacked-i18n/",)
IDENT_RE = re.compile(r"`([A-Za-z_]\w*)|\b([a-z]\w*_\w+)\b|\b([a-z_]\w*)\s*\(")


# ---------------------------------------------------------------- C

STOP = {"mtmp", "mdat", "mattk", "magr", "mdef", "youmonst", "data", "ptr", "NULL", "TRUE", "FALSE", "return",
        "else", "sizeof", "char", "int", "boolean", "obj", "otmp", "while", "for", "switch", "case", "break",
        "struct", "const", "void", "long", "unsigned", "static", "mon", "monst", "flags", "context", "svc", "gy",
        "gm", "gc", "gs", "gl", "gn", "ga", "gb", "gd", "ge", "gf", "gg", "gh", "gi", "gk", "go", "gp", "gq", "gr",
        "gt", "gv", "gw", "gx", "gz", "svb", "svd", "svl", "svm", "svn", "svp", "svq", "svs", "svt", "svu", "svx"}
TOKEN_RE = re.compile(r"\b(?:u\.[a-z_]\w*(?:\.[a-z_]\w*)?|[A-Za-z_]\w{3,})\b")


# A dispatch table's field that holds only some of its functions: a body that reads no other field calls only
# these (timeout.c:1980-1989: `cleanup` is 0 but for `burn_object`; `name` is a string).
TABLE_FIELDS = {("timeout_funcs", "cleanup"): {"cleanup_burn"}, ("timeout_funcs", "name"): set()}


class C:
    def __init__(self, graph, src):
        self.funcs = graph["functions"]
        self.by_key = {(f["file"], f["name"]): f for f in self.funcs}
        self.by_name = defaultdict(list)
        for f in self.funcs:
            self.by_name[f["name"]].append(f)
        self.by_file = defaultdict(list)
        for f in self.funcs:
            self.by_file[f["file"]].append(f)
        self.tables = graph["tables"]
        self.src = Path(src)
        self._table_users = None

    def resolve(self, name, from_file):
        cands = self.by_name.get(name, [])
        same = [f for f in cands if f["file"] == from_file]
        if same:
            return same
        glob = [f for f in cands if not f["static"]]
        return glob or cands

    def at_line(self, file, line):
        for f in self.by_file.get(file, []):
            if f["line"] <= line <= f["end"]:
                return f
        return None

    def lines(self, file):
        if not hasattr(self, "_lines"):
            self._lines = {}
        if file not in self._lines:
            p = self.src / "src" / file
            self._lines[file] = p.read_text(errors="replace").split("\n") if p.exists() else []
        return self._lines[file]

    def guards(self, k, line):
        """The words of the conditions that enclose the C line `line` of function `k`: `if`, `else if`, `case`,
        loop headers, and a brace-less `if` just above."""
        f = self.by_key[k]
        L = self.lines(f["file"])
        heads, depth = [], 0
        # the function's own opening brace: its head is the signature, no guard
        own = next((n for n in range(f["line"], f["end"] + 1) if "{" in re.sub(r"/\*.*?\*/|//.*$", "", L[n - 1])), None)
        i = line - 1
        prev = L[i - 1] if 0 < i <= len(L) else ""
        # a brace-less guard: the statement just above ends in `)` and starts with if / else if / for / while
        j = i  # 1-based number of the line directly above the call
        while j >= f["line"] and j > 0 and L[j - 1].strip() == "":
            j -= 1
        if j > 0 and re.match(r"\s*(\}?\s*else\s+)?(if|for|while)\b", L[j - 1]) and not L[j - 1].rstrip().endswith((";", "{")):
            heads.append(L[j - 1])
        for n in range(line - 1, f["line"] - 1, -1):
            t = re.sub(r"/\*.*?\*/|//.*$|\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])'", "", L[n - 1])
            if re.match(r"\s*case\b|\s*default\s*:", t) and depth == 0:
                heads.append(t)
            for ch in reversed(t):
                if ch == "}":
                    depth += 1
                elif ch == "{":
                    if depth == 0 and n == own:
                        pass
                    elif depth == 0:
                        h = [t]
                        m = n
                        while not re.search(r"\b(if|for|while|switch|else|do)\b", " ".join(h)) and m > f["line"] and len(h) < 4:
                            m -= 1
                            h.insert(0, L[m - 1])
                        heads.append(" ".join(h))
                    else:
                        depth -= 1
            depth = max(depth, -1) if False else depth
        # the innermost two guards that say something: an outer `if (!u.uswallow)` excuses nothing by itself
        words, used = set(), 0
        for h in heads:
            ws = {w for w in TOKEN_RE.findall(h)
                  if w != f["name"] and w not in STOP
                  and (w.startswith("u.") or "_" in w or w[0].isupper())}
            if ws:
                words |= ws
                used += 1
                if used == 2:
                    break
        return words

    def table_users(self):
        """function key -> the functions of the dispatch tables its body names."""
        if self._table_users is None:
            self._table_users = defaultdict(set)
            texts = {}
            for t in self.tables:
                pat = re.compile(rf"\b{re.escape(t['var'])}\b")
                for f in self.funcs:
                    if f["file"] not in texts:
                        p = self.src / "src" / f["file"]
                        texts[f["file"]] = p.read_text(errors="replace").split("\n") if p.exists() else []
                    body = "\n".join(texts[f["file"]][f["line"] - 1:f["end"]])
                    if pat.search(body):
                        fields = set(re.findall(rf"\b{re.escape(t['var'])}\[[^\]]*\]\.(\w+)", body))
                        only = [TABLE_FIELDS.get((t["var"], x)) for x in fields]
                        named = set().union(*only) if only and None not in only else None
                        for n in t["funcs"] if named is None else sorted(named):
                            for g in self.resolve(n, t["file"]):
                                self._table_users[(f["file"], f["name"])].add((g["file"], g["name"]))
        return self._table_users

    def text(self, k):
        """A text builder (returns `char *`): the engine composes its text through its own messages."""
        return "char *" in self.by_key[k].get("ret", "")

    def observable(self, k):
        """Does `k`, or anything it calls, draw, print or ask? A call left out then shows in a trace."""
        _memo = self.__dict__.setdefault("_obs_memo", {})
        if k in _memo:
            return _memo[k]
        _memo[k] = False  # a cycle counts as silent until shown otherwise
        f = self.by_key[k]
        res = bool(f["rng"] or f["msg"] or f["prompts"])
        if not res:
            for n in f["calls"] + f["refs"]:
                if n in LEAVES or (f["name"], n) in SEEDED:
                    continue
                if any(self.observable((g["file"], g["name"])) for g in self.resolve(n, f["file"])):
                    res = True
                    break
        _memo[k] = res
        return res

    def draws(self, k):
        """Does `k`, or anything it calls, draw from the core random numbers (not the display's)?"""
        _memo = self.__dict__.setdefault("_draws_memo", {})
        if k in _memo:
            return _memo[k]
        _memo[k] = False
        f = self.by_key[k]
        res = bool(f["rng"])
        if not res:
            for n in f["calls"] + f["refs"]:
                if n in LEAVES or (f["name"], n) in SEEDED:
                    continue
                if any(self.draws((g["file"], g["name"])) for g in self.resolve(n, f["file"])):
                    res = True
                    break
        _memo[k] = res
        return res

    def edges(self, f):
        """-> [(callee key, how)] with how in call, callback, table."""
        out = []
        for how, names in (("call", f["calls"]), ("callback", f["refs"])):
            for n in names:
                if n in LEAVES:
                    continue
                for g in self.resolve(n, f["file"]):
                    # the engine composes text through its own messages; a text builder that draws
                    # (`rnd_hallublast`, `x_monnam` hallucinating) is still a call a trace sees
                    if self.text((g["file"], g["name"])) and not self.draws((g["file"], g["name"])):
                        continue
                    out.append(((g["file"], g["name"]), how))
        for k in sorted(self.table_users().get((f["file"], f["name"]), ())):
            out.append((k, "table"))
        return out


# ---------------------------------------------------------------- Rust

def rust_fns(crates):
    files = [str(p) for p, _ in cl.rust_files(crates)]
    srcs = sorted(TOOL.rglob("*.rs")) + [TOOL / "Cargo.toml"]
    if not TOOL_BIN.exists() or any(s.stat().st_mtime > TOOL_BIN.stat().st_mtime for s in srcs):
        subprocess.run(["cargo", "build", "--release", "--quiet", "--manifest-path", str(TOOL / "Cargo.toml"),
                        "--target-dir", str(ROOT / "target" / "rust-calls")], check=True)
    p = subprocess.run([str(TOOL_BIN), str(crates)] + files, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(f"rust-calls failed:\n{p.stderr[-2000:]}")
    return [json.loads(l) for l in p.stdout.splitlines() if l.strip()]


def comment_blocks(lines, lo, hi):
    """Contiguous `//` runs in lines[lo..hi] (1-based, inclusive): -> [(first line, text)]."""
    out, cur, first, was_doc = [], [], None, False
    for i in range(lo, hi + 1):
        s = lines[i - 1].strip() if 0 < i <= len(lines) else ""
        j = s.find("//")
        if j >= 0:
            doc = s.startswith(("///", "//!"))
            if cur and doc != was_doc:  # a doc comment and the `//` comment below it are two blocks
                out.append((first, " ".join(cur)))
                cur = []
            was_doc = doc
            body = s[j + 2:].lstrip("/!").strip()
            if body.startswith("C:") and cur:  # a `// C:` tag line is a block of its own (Q3: a marker
                out.append((first, " ".join(cur)))  # beside it made the tag a marker)
                cur = []
            if not cur:
                first = i
            cur.append(body)
            if j > 0 or body.startswith("C:"):  # code then a trailing comment, or a tag: a block of its own
                out.append((first, " ".join(cur)))
                cur = []
        elif cur:
            out.append((first, " ".join(cur)))
            cur = []
    if cur:
        out.append((first, " ".join(cur)))
    return out


class Rust:
    def __init__(self, fns, crates, c):
        self._c = c
        self.fns = fns
        self.by_name = defaultdict(list)
        self.tags = defaultdict(set)      # rust fn index -> C keys it ports
        self.ports = defaultdict(set)     # C key -> rust fn indices (non-test)
        self.parts = defaultdict(set)     # C key -> rust fn indices tagged `part of` it: they reach it, port nothing
        self.tests = defaultdict(set)     # C key -> test fn indices
        self.markers = defaultdict(list)  # C key -> [(rust fn index or None, owner or None, rel:line)]
        self.marked_in = defaultdict(set)  # rust fn index -> C names its markers name
        self.marked_by = defaultdict(lambda: defaultdict(set))  # rust fn index -> C name -> owners (None: none)
        self.marker_texts = defaultdict(list)  # rust fn index -> [(marker text, its owner or None)]
        self.stubs = defaultdict(set)     # C key -> rust fn indices whose body is `self.entered_stub(..)`: no port
        self.stub_fns = set()
        self.host_fns = set()             # names of the Rust fns that a `HostFns` table registers for Lua
        for p in Path(crates).glob("*/src/**/*.rs"):  # a file that has the table alone holds no fn
            for table in HOST_FNS.findall(p.read_text(errors="replace")):
                self.host_fns |= set(HOST_FN.findall(table))
        texts = {}
        by_file = defaultdict(list)
        for i, f in enumerate(fns):
            by_file[f["file"]].append(i)
        known = set(c.by_name)
        for rel, idx in by_file.items():
            lines = (Path(crates) / rel).read_text(errors="replace").split("\n")
            texts[rel] = lines
            parts = rel.split("/")
            # a test item is what rust-calls flags (its own cfg span); the file decides only under tests/, or a
            # `*_tests.rs` outside src/
            in_tests = "tests" in parts[:-1] or ("src" not in parts and re.search(r"(^|_)tests\.rs$", parts[-1]) is not None)
            text_only = rel.startswith(NOT_PORTS)
            for i in idx:
                f = fns[i]
                test = f["test"] or in_tests
                f["test"] = test
                f["text"] = text_only
                if not test and any('entered_stub("' in l for l in lines[f["start"] - 1:f["end"]]):
                    self.stub_fns.add(i)
                lo = f["start"]
                while lo > 1 and lines[lo - 2].strip().startswith(("//", "#[")):
                    lo -= 1
                for first, text in comment_blocks(lines, lo, f["end"]):
                    keys = set()
                    for m in cl.CITE_NAME.finditer(text):
                        if (m.group(1), m.group(2)) in c.by_key:
                            keys.add((m.group(1), m.group(2)))
                        # a tag that names several functions of the file: `// C: vision.c right_side, left_side`
                        pos = m.end()
                        while (more := TAG_LIST.match(text, pos)):
                            pos = more.end()
                            if (m.group(1), more.group(1)) in c.by_key:
                                keys.add((m.group(1), more.group(1)))
                    for m in cl.CITE_LINE.finditer(text):
                        g = c.at_line(m.group(1), int(m.group(2)))
                        if g:
                            keys.add((g["file"], g["name"]))
                    files = set(re.findall(r"([A-Za-z0-9_]+\.c)\b", text))
                    for m in CITE_DOC.finditer(text):
                        cands = c.by_name.get(m.group(1), [])
                        pick = [g for g in cands if g["file"] in files] or [g for g in cands if not g["static"]] or cands
                        keys |= {(g["file"], g["name"]) for g in pick}
                    pm = PART_RE.search(text)
                    if pm and not MARKER_RE.search(text):
                        if not test and not text_only:
                            hint = set(re.findall(r"([A-Za-z0-9_]+\.c)\b", pm.group(1)))
                            for n in re.findall(r"`([A-Za-z_]\w*)", pm.group(1)):
                                cands = c.by_name.get(n, [])
                                pick = [g for g in cands if g["file"] in hint] or [g for g in cands if not g["static"]] or cands
                                for g in pick:
                                    self.parts[(g["file"], g["name"])].add(i)
                        continue
                    if MARKER_RE.search(text):
                        own = marker_owner(text)
                        self.marker_texts[i].append((text, own))
                        names = {k[1] for k in keys}
                        for m in IDENT_RE.finditer(text):
                            n = next(x for x in m.groups() if x)
                            if n in known:
                                names.add(n)
                        for n in names:
                            self.marked_in[i].add(n)
                            self.marked_by[i][n].add(own)
                            for g in c.by_name.get(n, []):
                                self.markers[(g["file"], g["name"])].append(
                                    (i, own, f"{rel}:{first}"))
                    else:
                        for k in keys:
                            self.add_tag(i, k)
                if not test and not text_only and f["name"] in c.by_name and f["name"] not in GENERIC:
                    cands = c.by_name[f["name"]]
                    for g in [g for g in cands if not g["static"]] or cands:
                        self.add_tag(i, (g["file"], g["name"]))
        for i, f in enumerate(fns):  # the hops of reaches(): ports and helpers, no test and no frontend fn
            if not f["test"] and not f["text"]:
                self.by_name[f["name"]].append(i)
        self.tagged = {i for i in self.tags if not fns[i]["test"] and not fns[i]["text"]}

    def add_tag(self, i, k):
        f = self.fns[i]
        if i in self.stub_fns:
            self.stubs[k].add(i)  # a stub stands in for its card's port; the function stays unported
            return
        if f["file"].startswith(MESSAGES) and not f["test"] and k in self._c.by_key and not self._c.text(k):
            self.parts[k].add(i)  # a message: a share of the C function whose lines it renders (MESSAGES)
            return
        self.tags[i].add(k)
        if f["test"]:
            self.tests[k].add(i)
        elif not f["text"]:
            self.ports[k].add(i)

    def reaches(self, starts, targets):
        """Does a fn of `starts` reach a fn of `targets`, through untagged helpers, within DEPTH calls?"""
        seen, q = set(starts), deque((s, 0) for s in starts)
        while q:
            i, d = q.popleft()
            if d >= DEPTH:
                continue
            for n in self.fns[i]["calls"]:
                for j in self.by_name.get(n, ()):
                    if j in targets:
                        return True
                    if j in seen:
                        continue
                    seen.add(j)
                    if j not in self.tagged:  # a helper: look inside; a port of another C function: stop
                        q.append((j, d + 1))
        return False


# ---------------------------------------------------------------- the tree

def plan_cards(plan):
    """-> (card -> ports names, name -> first card that names it backticked)."""
    import engine_map
    text = Path(plan).read_text()
    heads = list(re.finditer(r"^### Task ([A-Z]+\d+)\b.*$", text, re.M))
    ports, named = {}, {}
    for h, nxt in zip(heads, heads[1:] + [None]):
        card = h.group(1)
        sec = text[h.end():nxt.start() if nxt else len(text)]
        sec = sec[:m.start()] if (m := re.search(r"^#{1,2} ", sec, re.M)) else sec
        pl = engine_map.ports_lines(sec)
        if pl:
            ports[card] = engine_map.ports_names(pl, lambda w: True)
        for n in re.findall(r"`([A-Za-z_]\w*)", sec):
            named.setdefault(n, card)
    return ports, named


def card_meta(plan):
    """card -> (wave, lane, order), from `## Wave N` and `### Task X: ... (..., lane `l`, ...)`; lane None when the
    card runs on the main checkout."""
    wave, out = None, {}
    pat = r"^(?:## Wave (\d+)|### Task ([A-Z]+\d+)\b(.*))$"
    for i, m in enumerate(re.finditer(pat, Path(plan).read_text(), re.M)):
        if m.group(1):
            wave = int(m.group(1))
            continue
        lane = re.search(r"lane `([\w-]+)`", m.group(3) or "")
        out[m.group(2)] = (wave, lane.group(1) if lane else None, i)
    return out


MILESTONES_AHEAD = ("M7c", "M7", "M8")  # the milestones not shipped, in order
# A marker of before M7 was cut in three says only `M7`: it stands for the last part, and it excuses
# no call of a function a card of the plan ports (`excuses`).
WHOLE = {"M7": "M7c"}
LATER_OWNERS = MILESTONES_AHEAD + ("interface",)


def milestone_of(plan):
    """`.../2026-12-20-m5c-shops.md` -> `M5c`; a plan without a milestone in its name keeps M5b's label."""
    m = re.search(r"-(m\d+[a-z]?)-", Path(plan).name) if plan else None
    return m.group(1)[0].upper() + m.group(1)[1:] if m else "M5b"


def later_owners(label):
    """The owners that excuse a call while `label`'s plan runs: the milestones after it, and the interface."""
    ahead = MILESTONES_AHEAD[MILESTONES_AHEAD.index(label) + 1:] if label in MILESTONES_AHEAD else MILESTONES_AHEAD
    return ahead + ("interface",)
FINDINGS = ROOT / "docs" / "findings.md"
BOARD = ROOT / "docs" / "status.md"
_STATUS = {}


def finding_status():
    """docs/findings.md: row id -> its Status cell (the last one)."""
    if not _STATUS and FINDINGS.exists():
        for line in FINDINGS.read_text().splitlines():
            m = re.match(r"\| ((?:F|T)\d+|GR\d+-\d+) \|", line)
            if m:
                _STATUS[m.group(1)] = line.rstrip().rstrip("|").rsplit("|", 1)[-1].strip()
    return _STATUS


def board_done(plan_label, path=None):
    """The cards the board (`docs/status.md`) marks done: the card ids of each row whose State cell begins
    with `done`. None when the board is not of the plan (its first bold line does not begin with the plan's
    label): then every card counts. A card not done yet misses the calls it is there to make, so `--calls`
    reads only the done ones (2026-12-20: M5c's plan, with no card run, failed with 245 calls)."""
    path = path or BOARD
    lines = path.read_text().splitlines() if path.exists() else []
    head = next((ln for ln in lines if ln.startswith("**")), "")
    if not re.match(rf"\*\*{re.escape(plan_label)}\b", head):
        return None
    done = set()
    for ln in lines:
        cells = [c.strip() for c in ln.strip().strip("|").split("|")]
        if ln.startswith("|") and len(cells) >= 4 and cells[3].lower().startswith("done"):
            done |= set(re.findall(r"\b[A-Z]+\d+\b", cells[0]))
    return done


class Tree:
    def __init__(self, c, rust, milestones, plan=None, plan_label="M5b"):
        self.c, self.r = c, rust
        self.ms, self.fn_owners = milestones["files"], milestones.get("functions", {})
        self.via_guard = {}  # unported function -> the owner of the marker on the branch that calls it
        self.plan_label = plan_label
        self.later = later_owners(plan_label)
        self.card_ports, self.named = plan_cards(plan) if plan else ({}, {})
        self.ported_by = {}  # name -> the first card whose Ports line names it
        for card, names in self.card_ports.items():
            for n in names:
                self.ported_by.setdefault(n, card)

    def status(self, k):
        if self.r.ports.get(k):
            return "ported"
        return "unported"

    def owner(self, k):
        fo = self.fn_owners.get(f"{k[0]} {k[1]}")
        if fo:
            return "interface" if fo == "ui" else fo
        if k[1] in self.ported_by:  # the plan's Ports line beats an older marker (2026-12-20: `block_door`,
            return f"{self.plan_label} card {self.ported_by[k[1]]}"  # `sellobj`, `subfrombill` read as M6's)
        for _, own, _ in self.r.markers.get(k, ()):
            if own:
                o = self.norm_owner(own)
                if self.unplaced(own):
                    continue
                if o.startswith(self.plan_label) or self.live(o):
                    return o  # a closed card's or a fixed row's marker owns nothing
        if k[1] in self.named:
            return f"{self.plan_label} card {self.named[k[1]]}"
        if k in self.via_guard:
            return self.via_guard[k]
        m = self.ms.get(k[0])
        if m in ("ui",):
            return "interface"
        if m and m != "done" and not self.unplaced(m):
            return m
        if self.r.markers.get(k):
            return None  # a marker without owner
        return None

    def unplaced(self, own):
        """A milestone cut in parts, named as a whole while the plan of one part runs, owns nothing: some part's
        card has to (2026-12-24, M7a's review: `in_trouble` and `dopray` stood under `pray.c` = M7, on no card)."""
        return own in WHOLE and self.plan_label != own and self.plan_label.startswith(own)

    def norm_owner(self, own):
        """A marker's owner as the plan reads it. A card is this plan's only when the marker names the plan's
        milestone with it (`M5c card S1`): card ids repeat between plans, so another milestone's card
        (`M5b card H0`) or a bare id (`A1`, `card C1`) is a closed card's and owns nothing (2026-12-20: M3's
        `A1` on `query_category` read as M5c's A1)."""
        own = WHOLE.get(own, own)
        if own in MILESTONES_AHEAD or re.fullmatch(r"(F|T)\d+|GR\d+-\d+", own):
            return own
        m = re.fullmatch(rf"{re.escape(self.plan_label)}(?: card)? ([A-Z]+\d+)", own)
        if m and (m.group(1) in self.card_ports or m.group(1) in self.named.values()):
            return f"{self.plan_label} card {m.group(1)}"
        return own

    def live(self, own):
        """Whether a marker's owner still owns what it names: a later milestone, or a finding row whose
        status names one. A card of the plan, a closed milestone or card (`M3`, `V1`), a fixed row or no
        owner does not: a call such a marker names counts as missing (2026-12-20: `abuse_dog`,
        `erode_armor`, `monkilled` and `rnd_hallublast` were ported, and markers owned by finished cards
        still excused their calls)."""
        if not own:
            return False
        own = self.norm_owner(own)
        if own in self.later:
            return True
        if re.fullmatch(r"(F|T)\d+|GR\d+-\d+", own):
            st = finding_status().get(own, "")
            ahead = "|".join([m for m in self.later if m != "interface"] + [w for w, m in WHOLE.items() if m in self.later])
            return bool(ahead) and re.match(rf"(open|later)\b[^|]*\b({ahead})\b", st) is not None
        return False

    def excuses(self, own, g):
        """Whether a marker of owner `own` excuses the call of `g`: its owner is live, and a bare `M7` does not
        name a function that a card of the plan ports."""
        return self.live(own) and not (own in WHOLE and g[1] in self.ported_by)

    def guard_marker(self, k, g):
        """A marker of `k`'s port that names the condition every call of `g` in `k` sits under: -> its owner
        ("" when it has none), or None when some call is not under a marked condition."""
        starts = self.r.ports.get(k, set())
        marks = [m for i in sorted(starts) for m in self.r.marker_texts[i]]  # in the files' order: a set's own moves with every new fn
        sites = self.c.by_key[k].get("sites", {}).get(g[1], [])
        if not marks or not sites:
            return None
        owners = []
        for at in sites:
            words = self.c.guards(k, at)
            hit = [own for t, own in marks if any(re.search(rf"(?<![\w.]){re.escape(w)}\b", t) for w in words)]
            if not hit:
                return None
            owners.append(next((o for o in hit if o), ""))
        return next((o for o in owners if o), "")

    def text_below(self, g):
        """The text builders `g` calls, through text builders only."""
        _memo = self.__dict__.setdefault("_text_memo", {})
        if g not in _memo:
            seen, q = set(), [g]
            while q:
                x = q.pop()
                for n in self.c.by_key[x]["calls"]:
                    for h in self.c.resolve(n, x[0]):
                        hk = (h["file"], h["name"])
                        if hk not in seen and self.c.text(hk):
                            seen.add(hk)
                            q.append(hk)
            _memo[g] = seen
        return _memo[g]

    def missing_calls(self, k):
        """The C calls of ported `k` that its Rust does not make: -> [(callee key, how, excused by marker)]."""
        f = self.c.by_key[k]
        starts = self.r.ports.get(k, set())
        out = []
        for g, how in self.c.edges(f):
            if g == k or g[0] in ("pline.c",) or self.ms.get(g[0]) == "ui" or (k[1], g[1]) in NO_CALL:
                continue
            targets = self.r.ports.get(g)
            if not targets:
                continue  # unported: the closure lists it
            targets = set(targets) | self.r.parts.get(g, set())  # a fn tagged `part of` g makes the call too
            if self.c.text(g):
                # the engine builds a name or a phrase its own way: `Monnam` is made when its
                # Rust reaches the port of `x_monnam`, which `Monnam` comes down to
                targets = set(targets)
                for h in self.text_below(g):
                    targets |= self.r.ports.get(h, set()) | self.r.parts.get(h, set())
            if starts & targets or self.r.reaches(starts, targets):
                continue
            if how == "table" and any(self.r.fns[i]["name"] in self.r.host_fns for i in targets):
                continue  # registered: Lua calls it by its name
            excused = any(self.excuses(o, g) for i in starts for o in self.r.marked_by[i].get(g[1], ())) \
                or self.excuses(self.guard_marker(k, g), g)
            out.append((g, how, excused, self.c.observable(g)))
        return out

    def open_calls(self, done=None):
        """The observable calls the ported roots of the plan's done cards miss and no live owner excuses:
        -> [(card, root key, callee key, how)]. `done`: the cards to read (default: `board_done`; None
        reads every card)."""
        done = board_done(self.plan_label) if done is None else done
        out = []
        for card, keys in sorted(self.plan_tree().items()):
            if done is not None and card not in done:
                continue  # its calls are its own work: `--cards <card> --calls` lists them
            for k in sorted(keys):
                if self.status(k) != "ported":
                    continue
                for g, how, excused, obs in self.missing_calls(k):
                    if obs and not excused:
                        out.append((card, k, g, how))
        return out

    def closure(self, roots, stop_later=True):
        """Every unported function reachable from `roots` through unported ones: key -> (depth, parent, how)."""
        seen = {}
        q = deque()
        for k in sorted(roots):
            for g, how in self.c.edges(self.c.by_key[k]):
                q.append((g, k, how, 1))
        while q:
            g, par, how, d = q.popleft()
            if g in seen or g in roots or self.status(g) == "ported":
                continue
            if g[0] == "pline.c" or self.ms.get(g[0]) == "ui":
                continue
            seen[g] = (d, par, how)
            if self.owner(g) is None and g not in self.via_guard:
                gm = self.guard_marker(par, g)
                if gm:
                    self.via_guard[g] = self.norm_owner(gm)
            own = self.owner(g)
            if stop_later and own is not None and not own.startswith(self.plan_label):
                continue  # a later milestone owns it, and the calls under it
            for h, how2 in self.c.edges(self.c.by_key[g]):
                q.append((h, g, how2, d + 1))
        return seen

    def plan_tree(self):
        out = {}
        for card, names in self.card_ports.items():
            keys = set()
            for n in names:
                keys |= {(f["file"], f["name"]) for f in self.c.by_name.get(n, [])}
            out[card] = keys
        return out


def fmt_call(g, how, obs):
    s = f"`{g[1]}`" + ("" if how == "call" else f" ({how})")
    return s if obs else f"*{s}*"


def lines_of(f):
    return f["end"] - f["line"] + 1


def mech(f):
    return bool(f["rng"] or f["msg"] or f["prompts"])


def build(plan=None, crates=ROOT / "crates", src=None):
    graph = json.loads(GRAPH.read_text())
    c = C(graph, src or cl.nhv.tree(ROOT))
    rust = Rust(rust_fns(crates), crates, c)
    ms = tomllib.loads(MILESTONES.read_text())
    return Tree(c, rust, ms, plan, milestone_of(plan))


def summary(t):
    c = t.c
    tot = defaultdict(lambda: [0, 0])
    for f in c.funcs:
        k = (f["file"], f["name"])
        m = t.ms.get(f["file"], "?")
        st = t.status(k)
        tot[(m, st)][0] += 1
        tot[(m, st)][1] += lines_of(f)
    return tot


def render_page(t):
    c = t.c
    out = ["# The C call tree against the engine", "",
           "Generated by `scripts/plan/call_tree.py` from `data/nethack-5.0/call-graph.json` (clang), the engine's fns "
           "(syn, `tools/rust-calls`) and `scripts/plan/c_file_milestones.toml`; do not edit.", "",
           "A C function is ported when a non-test Rust fn cites it outside a `not modelled` marker. A missing call is "
           "a call of a ported C function to another ported one that its Rust does not make (directly or through "
           "untagged helpers). Unported functions are counted by the milestone of their file.", ""]
    ported = [f for f in c.funcs if t.status((f["file"], f["name"])) == "ported"]
    out += ["## Totals", "",
            "Missing calls: observable (the callee or what it calls draws, prints or asks, so a trace shows it) / silent.", "",
            "| Milestone of the file | Functions | Ported | Unported | Unported C lines | Missing calls: observable | silent |",
            "|---|---:|---:|---:|---:|---:|---:|"]
    rows = defaultdict(lambda: [0, 0, 0, 0, 0, 0])
    gaps_all = []
    for f in c.funcs:
        k = (f["file"], f["name"])
        m = t.ms.get(f["file"], "?")
        r = rows[m]
        r[0] += 1
        if t.status(k) == "ported":
            r[1] += 1
            miss = [g for g in t.missing_calls(k) if not g[2]]
            r[4] += sum(1 for g in miss if g[3])
            r[5] += sum(1 for g in miss if not g[3])
            gaps_all += [(k, g) for g in miss]
        else:
            r[2] += 1
            r[3] += lines_of(f)
    order = ["done", "M5b", "M5c", "M6a", "M6b", "M6c", "M7a", "M7b", "M7c", "M7", "M8", "ui"]
    for m in order + sorted(set(rows) - set(order)):
        if m in rows:
            r = rows[m]
            out.append(f"| {m} | {r[0]} | {r[1]} | {r[2]} | {r[3]:,} | {r[4]} | {r[5]} |")
    a = [sum(rows[m][i] for m in rows) for i in range(6)]
    out += [f"| **all** | {a[0]} | {a[1]} | {a[2]} | {a[3]:,} | {a[4]} | {a[5]} |", ""]
    if t.card_ports:
        out += render_plan(t)
    out += ["## Missing calls of every port, by file", "", "Silent calls are in italics.", "",
            "| Port | Calls, missing in its Rust |", "|---|---|"]
    by_port = defaultdict(list)
    for k, (g, how, _, obs) in gaps_all:
        by_port[k].append(fmt_call(g, how, obs))
    for k in sorted(by_port):
        out.append(f"| {k[0]} `{k[1]}` | {', '.join(sorted(by_port[k]))} |")
    out.append("")
    return "\n".join(out)


def render_plan(t):
    c = t.c
    pt = t.plan_tree()
    roots = set().union(*pt.values()) if pt else set()
    clo = t.closure(roots)
    out = [f"## The plan's tree ({t.plan_label})", ""]
    n_ported = sum(1 for k in roots if t.status(k) == "ported")
    miss = {k: [g for g in t.missing_calls(k) if not g[2]] for k in roots if t.status(k) == "ported"}
    unrouted = {g: v for g, v in clo.items() if t.owner(g) is None}
    obs = sum(1 for v in miss.values() for g in v if g[3])
    out += [f"{len(roots)} functions on the cards' **Ports** lines, {n_ported} ported; "
            f"{sum(len(v) for v in miss.values())} calls their Rust does not make and no marker excuses "
            f"({obs} observable, the rest silent; silent ones in italics); "
            f"{len(clo)} unported functions they reach ({sum(lines_of(c.by_key[g]) for g in clo):,} C lines), "
            f"{len(unrouted)} of them without an owner.", ""]
    by_owner = defaultdict(list)
    for g in clo:
        by_owner[t.owner(g) or "NONE"].append(g)
    out += ["| Owner | Reached unported functions | C lines |", "|---|---:|---:|"]
    for o in sorted(by_owner, key=lambda o: (o != "NONE", o)):
        out.append(f"| {o} | {len(by_owner[o])} | {sum(lines_of(c.by_key[g]) for g in by_owner[o]):,} |")
    out.append("")
    for card in sorted(pt, key=lambda x: (re.sub(r"\d", "", x), int(re.sub(r"\D", "", x) or 0))):
        keys = pt[card]
        sub = t.closure(keys)
        cm = {k: miss.get(k, []) for k in keys}
        nm = sum(len(v) for v in cm.values())
        out += [f"### {card}", "",
                f"{len(keys)} ports, {sum(1 for k in keys if t.status(k) == 'ported')} ported, {nm} missing calls, "
                f"{len(sub)} unported functions reached.", ""]
        if nm:
            out += ["| Port | Missing calls |", "|---|---|"]
            for k in sorted(cm):
                if cm[k]:
                    out.append(f"| {k[0]} `{k[1]}` | " + ", ".join(
                        fmt_call(g, how, obs) for g, how, _, obs in sorted(cm[k], key=lambda x: (not x[3], x[0]))) + " |")
            out.append("")
        if sub:
            out += ["| Reached | Depth | From | C lines | Owner |", "|---|---:|---|---:|---|"]
            for g in sorted(sub, key=lambda g: (sub[g][0], g)):
                d, par, how = sub[g]
                out.append(f"| {g[0]} `{g[1]}` | {d} | `{par[1]}`" + ("" if how == "call" else f" ({how})") +
                           f" | {lines_of(c.by_key[g])} | {t.owner(g) or '**none**'} |")
            out.append("")
    return out


def seams(t, meta):
    """What the plan's lanes need of each other, from the call graph.

    A card *makes calls* when every function on its Ports line is ported (Q1-Q3: done callers); the others port.
    A call from a porting card X to a function of card Y needs a stub when Y has not landed when X runs: Y is
    in a later wave, or in the same wave in another lane, or later in X's own lane. A ported function that no
    porting card replaces and that calls an unported function of a card is a done caller: X1 writes that call
    through the stub. -> (calls: card -> [(callee key, its card, stub?, engine has it)], stubs: callee key ->
    (card, set of caller labels), done: callee key -> [(caller key, sites)])."""
    home = {}
    for card in sorted(t.card_ports, key=lambda c: meta.get(c, (9, None, 999))[2]):
        for n in t.card_ports[card]:
            for f in t.c.by_name.get(n, []):
                home.setdefault((f["file"], f["name"]), card)
    pt = t.plan_tree()
    makes_calls = {c for c, keys in pt.items() if keys and all(t.status(k) == "ported" for k in keys)}
    makes_calls |= board_done(t.plan_label) or set()  # a done card may leave a port to a later milestone

    def later(y, x):
        wy, ly, oy = meta.get(y, (None, None, 0))
        wx, lx, ox = meta.get(x, (None, None, 0))
        if wy is None or wx is None:
            return False
        return wy > wx or (wy == wx and (ly != lx or oy > ox))

    def callable_(g):  # the engine has a function (or a stub) of C's name: a caller calls it, the card replaces it
        return any(t.r.fns[i]["name"] == g[1] for i in t.r.ports.get(g, set()) | t.r.stubs.get(g, set()))

    calls, stubs, done = defaultdict(list), {}, defaultdict(list)
    for card, keys in pt.items():
        if card in makes_calls:
            continue
        for k in sorted(keys):
            for g, how in t.c.edges(t.c.by_key[k]):
                y = home.get(g)
                if y is None or y == card or y in makes_calls or g in {e[0] for e in calls[card]}:
                    continue
                if not later(y, card):
                    calls[card].append((g, y, "landed"))
                elif callable_(g):
                    calls[card].append((g, y, "engine"))
                else:
                    calls[card].append((g, y, "stub"))
                    stubs.setdefault(g, (y, set()))[1].add(card)
    for f in t.c.funcs:
        k = (f["file"], f["name"])
        if t.status(k) != "ported" or (home.get(k) and home[k] not in makes_calls):
            continue
        for g, how in t.c.edges(f):
            y = home.get(g)
            if y is None or y in makes_calls or meta.get(y, (None,))[0] is None:
                continue
            if t.r.ports.get(g) and callable_(g):
                continue  # an engine port of C's name: `--calls`, or the plan's table in `check_seams`, reports it
            if written(t, k, g):
                continue
            there = t.r.ports.get(g, set()) | t.r.stubs.get(g, set())
            if any(t.r.fns[i]["name"] in t.r.host_fns for i in there):
                continue  # registered in a table: Lua calls it by its name
            done[g].append((k, f.get("sites", {}).get(g[1], [])))
            if meta[y][0] != 0:  # a wave 0 card lands before the lanes: its functions need no stub
                stubs.setdefault(g, (y, set()))[1].add("X1")
    return calls, stubs, done


def written(t, k, g):
    """The done port `k` makes its C call of `g`: it reaches the port or the stub, a later owner's marker names
    the callee, or a caller of the port makes the call (the pickup path: `take_lifted` before `take_in`);
    or the engine needs no such call (`NO_CALL`)."""
    if (k[1], g[1]) in NO_CALL:
        return True
    there = t.r.ports.get(g, set()) | t.r.stubs.get(g, set())
    if there and t.r.reaches(t.r.ports[k], there):
        return True
    if any(t.excuses(o, g) for i in t.r.ports[k] for o in t.r.marked_by[i].get(g[1], ())):
        return True
    names = {t.r.fns[i]["name"] for i in t.r.ports[k]}
    return bool(there) and any(n in t.r.fns[j]["calls"] and t.r.reaches({j}, there)
                               for j in range(len(t.r.fns)) for n in names)


def done_table(plan):
    """callee -> the done ports the plan's table `| Callee (card) | Callers … |` gives to the callee's card."""
    out, inside = {}, False
    for line in Path(plan).read_text().splitlines():
        if line.startswith("| Callee (card) |"):
            inside = True
        elif not line.startswith("|"):
            inside = False
        elif inside and (m := re.match(r"\| `(\w+)` \([A-Z]+\d+\) \| (.*) \|$", line)):
            out[m.group(1)] = set(re.findall(r"`(\w+)`", m.group(2)))
    return out


def shared_callers(plan):
    """caller -> (its wave 1 cards, its wave 2 cards, the callees its wave 2 card adds), of the plan's table
    `| Function | Wave 1 | Calls of other cards it makes | Wave 2 |` (*Shared callers*): the one card that opens
    a done port in a wave makes every call owed there, also those of helpers that landed before it.
    A table `| Function | Owner | Calls it makes |` names the one card of all waves."""
    out, inside = {}, False
    for line in Path(plan).read_text().splitlines():
        if line.startswith(("| Function | Wave 1 |", "| Function | Owner |")):
            inside = True
        elif not line.startswith("|"):
            inside = False
        elif inside and not line.startswith("|---"):
            fns, first, _, second = ([c.strip() for c in line.strip().strip("|").split("|")] + [""])[:4]
            cards = [set(re.findall(r"\b[A-Z]\d+\b", re.sub(r"\([^)]*\)", "", c))) for c in (first, second)]
            for n in re.findall(r"`(\w+)`", fns):
                out[n] = (*cards, set(re.findall(r"`(\w+)`", second)))
    return out


def still_owed(shared, done, caller, callee):
    """Whether a card of *Shared callers* that is not done on the board still has to make this call."""
    if caller not in shared or done is None:
        return False
    first, second, adds = shared[caller]
    return bool(second - done if callee in adds else first - done)


def later_draws(t):
    """card -> [(caller key, callee key, its owner)]: the calls of a card's ports into a function a later
    milestone owns that draws. A marker there leaves C's draws out, so the card's traces part from C at that
    call (2026-12-20, the M5c plan review: `litstate_rnd`, `cardinal_nextto_room`, `Is_branchlev`,
    `crawl_destination` and `search_special` were each found by a reviewer)."""
    out = defaultdict(list)
    for card, keys in t.plan_tree().items():
        if keys and all(t.status(k) == "ported" for k in keys):
            continue  # a card that makes calls: its ports' traces are the engine's today
        for k in sorted(keys):
            for g, how in t.c.edges(t.c.by_key[k]):
                own = t.owner(g)
                if t.status(g) == "ported" or own not in t.later or own == "interface" or not t.c.draws(g):
                    continue
                out[card].append((k, g, own))
    return out


def calls_lines(plan):
    """card -> the backticked names of its `**Calls into other lanes:**` line, or None when it has none."""
    out, card = {}, None
    for line in Path(plan).read_text().splitlines():
        m = re.match(r"###\s+Task\s+([A-Z]+\d+)\b", line)
        if m:
            card = m.group(1)
        elif card and line.startswith("**Calls into other lanes:**"):
            out[card] = set(re.findall(r"`(\w+)`", line))
    return out


def check_seams(t, meta, plan):
    """The plan's Calls lines and stub table against the call graph: -> [problem]."""
    import stubs as stubs_tool  # noqa: E402 (scripts/plan, beside this file)
    calls, stubs, _ = seams(t, meta)
    lines, bad = calls_lines(plan), []
    for card in sorted(calls, key=lambda c: meta.get(c, (9, None, 999))[2]):
        want = {g[1] for g, y, how in calls[card] if how != "landed"}
        have = lines.get(card)
        if have is None:
            bad.append(f"card {card}: no line **Calls into other lanes:** (the graph has {len(want)} calls)")
            continue
        for n in sorted(want - have):
            bad.append(f"card {card}: calls `{n}` of another lane, and its Calls line does not name it")
        for n in sorted(have - want - {k[1] for k in t.plan_tree().get(card, ())}):
            if not any(g[1] == n for g, _, _ in calls[card]):
                bad.append(f"card {card}: its Calls line names `{n}`, which its ports do not call")
    table = {n for _, n in stubs_tool.table(Path(plan).read_text())}
    for g, (y, who) in sorted(stubs.items(), key=lambda x: x[0][1]):
        if g[1] not in table:
            bad.append(f"stub `{g[1]}` ({y}, called by {', '.join(sorted(who))}) is not in the table | Stub | Card |")
    _, _, done = seams(t, meta)
    given = done_table(plan)  # the callee's card makes these calls when it lands (GR14, GR15: X1 must not)
    for g, cs in sorted(done.items(), key=lambda x: x[0][1]):
        who = ", ".join(f"`{k[1]}`" for k, _ in sorted(cs) if k[1] not in given.get(g[1], ()))
        if who:
            bad.append(f"done port {who} calls `{g[1]}` of a card and writes neither a stub call nor a later owner's "
                       "marker, and the plan's table `Calls of done ports into the cards` does not name it")
    shared, closed = shared_callers(plan), board_done(t.plan_label)
    for f in t.c.funcs:
        k = (f["file"], f["name"])
        for g in {e[0] for e in t.c.edges(f)} if t.status(k) == "ported" else ():
            if k[1] in given.get(g[1], ()) and (g[1] in PLAIN or (k[1], g[1]) in GLYPH_MINES):
                continue
            if (k[1] in given.get(g[1], ()) and t.status(g) == "ported" and not written(t, k, g)
                    and not still_owed(shared, closed, k[1], g[1])):
                bad.append(f"`{g[1]}` is ported, and the done port `{k[1]}` still does not call it "
                           "(its card makes the calls of the table `Calls of done ports into the cards`)")
    return bad


def render_seams(t, meta):
    calls, stubs, done = seams(t, meta)
    order = lambda c: meta.get(c, (9, None, 999))[2]
    out = ["## Calls into other lanes", "",
           "Through a stub, or the engine's function of C's name (*engine*) that the card replaces in place; the",
           "cards that landed at an earlier gate are only named.", ""]
    for card in sorted(calls, key=order):
        parts, landed = defaultdict(list), set()
        lane = meta.get(card, (None, None))[1]
        for g, y, how in calls[card]:
            if how == "landed":
                if meta.get(y, (None, None))[1] != lane:
                    landed.add(y)
            else:
                parts[y].append(f"`{g[1]}`" + (" (engine)" if how == "engine" else ""))
        line = "; ".join(f"{', '.join(sorted(v, key=str.lower))} ({y})" for y, v in sorted(parts.items(), key=lambda x: order(x[0])))
        tail = f"landed: {', '.join(sorted(landed, key=order))}" if landed else ""
        out.append(f"- **{card}:** " + ("; ".join(x for x in (line, tail) if x) or "none"))
    out += ["", "## Stubs", "", "| Stub | Card | Callers |", "|---|---|---|"]
    for g, (y, who) in sorted(stubs.items(), key=lambda x: (order(x[1][0]), x[0][1])):
        out.append(f"| `{g[1]}` | {y} | {', '.join(sorted(who, key=order))} |")
    out += ["", "## Calls of done ports into the cards", "",
            "The callee's card makes each, at C's line. The section reads none when every call is written.", "",
            "| Callee (card) | Callers (C line of the call) |", "|---|---|"]
    if not done:
        out[-2:] = ["none"]
    card_of = {}
    for card in sorted(t.plan_tree(), key=order):
        for k in t.plan_tree()[card]:
            card_of.setdefault(k, card)
    for g, cs in sorted(done.items(), key=lambda x: (order(card_of[x[0]]), x[0][1])):
        who = "; ".join(f"`{k[1]}` ({k[0]}:{','.join(map(str, s))})" if s else f"`{k[1]}` ({k[0]})" for k, s in sorted(cs))
        out.append(f"| `{g[1]}` ({card_of[g]}) | {who} |")
    ld = later_draws(t)
    out += ["", "## Calls into later milestones that draw", "",
            "A marker at one of these leaves C's draws out: the card's trace parts from C there. Port the callee",
            "on the card, or say in the card where its traces stop.", ""]
    for card in sorted(ld, key=order):
        out.append(f"- **{card}:** " + "; ".join(
            f"`{k[1]}` → `{g[1]}` ({g[0]}:{t.c.by_key[g]['line']}, {own})" for k, g, own in ld[card]))
    return "\n".join(out) + "\n"


def card_block(t, cards):
    """The calls each card's ports leave out and the unported functions they reach: markdown for a brief."""
    pt = t.plan_tree()
    roots = set().union(*pt.values()) if pt else set()
    allclo = t.closure(roots)  # also fills the owners that branch markers give
    out, ld = [], later_draws(t)
    for card in cards:
        keys = pt.get(card, set())
        if ld.get(card):
            out += [f"#### {card}: calls into later milestones that draw (scripts/plan/call_tree.py)", ""]
            out += [f"- `{k[1]}` calls `{g[1]}` ({g[0]}:{t.c.by_key[g]['line']}, {own}): a trace that reaches this call "
                    f"is compared up to it, and the card's report says so." for k, g, own in ld[card]]
            out.append("")
        sub = allclo  # a card owns functions anywhere in the plan's tree
        miss = {k: [g for g in t.missing_calls(k) if not g[2]] for k in sorted(keys) if t.status(k) == "ported"}
        mine = sorted(g for g in sub if (t.owner(g) or "").endswith(f"card {card}"))
        if not any(miss.values()) and not mine:
            continue
        out.append(f"#### {card}: the C calls of its ports (scripts/plan/call_tree.py)")
        out.append("")
        for k, gs in miss.items():
            for g, how, _, obs in gs:
                f = t.c.by_key[k]
                at = ", ".join(f"{k[0]}:{n}" for n in f.get("sites", {}).get(g[1], [])) or k[0]
                out.append(f"- `{k[1]}` calls `{g[1]}` ({how}, {at}){'' if obs else ', silent'}: its Rust does not. "
                           f"Make the call, or name `{g[1]}` in a `not modelled` marker of the port with an owner.")
        for g in mine:
            d, par, how = sub[g]
            out.append(f"- `{g[1]}` ({g[0]}:{t.c.by_key[g]['line']}, {lines_of(t.c.by_key[g])} lines) is reached "
                       f"from `{par[1]}` and this card owns it: port it, tag the engine's own version "
                       f"(`// C: {g[0]} {g[1]}`), or mark it with a later owner.")
        out.append("")
    return "\n".join(out)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--plan", help="a plan under docs/superpowers/plans/ (default: the latest)")
    ap.add_argument("--check", action="store_true", help="exit 1 when docs/parity/call-tree.md is stale")
    ap.add_argument("--owners", action="store_true", help="exit 1 when a function the plan's ports reach has no owner")
    ap.add_argument("--calls", action="store_true",
                    help="exit 1 when a ported root of a card of the plan misses an observable call no live owner excuses")
    ap.add_argument("--cards", help="comma-separated card ids: print their calls block for a brief")
    ap.add_argument("--seams", action="store_true",
                    help="print each card's calls into other lanes, the stubs they need and the done ports' calls into the cards")
    ap.add_argument("--seams-check", action="store_true",
                    help="exit 1 when a card's Calls line or the stub table disagrees with the call graph")
    a = ap.parse_args(argv)
    plan = Path(a.plan) if a.plan else max((ROOT / "docs" / "superpowers" / "plans").glob("*.md"))
    t = build(plan)
    if a.seams_check:
        bad = check_seams(t, card_meta(plan), plan)
        for b in bad:
            print(b)
        print(f"{plan.name}: {len(bad)} seams the plan does not name")
        return 1 if bad else 0
    if a.seams:
        print(render_seams(t, card_meta(plan)), end="")
        return 0
    if a.cards:
        print(card_block(t, [x.strip() for x in a.cards.split(",") if x.strip()]))
        return 0
    if a.calls:
        bad = t.open_calls()
        for card, k, g, how in bad:
            at = ", ".join(f"{k[0]}:{n}" for n in t.c.by_key[k].get("sites", {}).get(g[1], [])) or k[0]
            print(f"card {card}: `{k[1]}` calls `{g[1]}` ({how}, {at}): its Rust does not, and no live owner excuses it")
        done = board_done(t.plan_label)
        if done is not None:
            left = sorted(set(t.plan_tree()) - done)
            print(f"{len(left)} cards not done on the board (docs/status.md), not read: {', '.join(left) or 'none'}")
        print(f"{plan.name}: {len(bad)} observable missing calls without a live owner")
        return 1 if bad else 0
    if a.owners:
        roots = set().union(*t.plan_tree().values()) if t.card_ports else set()
        clo = t.closure(roots)
        bad = sorted(g for g in clo if t.owner(g) is None and (clo[g][1][1], g[1]) not in NO_CALL)
        for g in bad:
            d, par, how = clo[g]
            print(f"no owner: {g[0]} {g[1]} (depth {d}, from {par[1]}, {how})")
        print(f"{plan.name}: {len(clo)} unported functions reached, {len(bad)} without an owner")
        return 1 if bad else 0
    page = render_page(t)
    if a.check:
        if not PAGE.exists() or PAGE.read_text() != page:
            print(f"{PAGE.relative_to(ROOT)} is stale: run scripts/plan/call_tree.py")
            return 1
        print("call tree up to date")
        return 0
    PAGE.write_text(page)
    print(f"{PAGE.relative_to(ROOT)}: {page.count(chr(10))} lines")
    return 0


if __name__ == "__main__":
    sys.exit(main())
