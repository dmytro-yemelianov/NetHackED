#!/usr/bin/env python3
"""Oracle kit, O1 (M6b): write the scenarios of the level families from the C tree's
level files and themerms.lua: splev-*, rogue, maze-*, level-real-*, themed-*, zoo-*.
Run it again after the C tree changes; it rewrites only those families.

usage: gen_levels.py
"""
import re
import sys
from pathlib import Path

KIT = Path(__file__).resolve().parent
sys.path.insert(0, str(KIT.parent))
import nhversion as nhv  # noqa: E402

DAT = nhv.tree(KIT.parent.parent) / "dat"
SCENARIOS = KIT / "scenarios"
NOT_LEVELS = {"dungeon", "nhcore", "nhlib", "quest", "themerms", "tut-1", "tut-2"}
# quest files are named <filecode>-<what>: role, align, gender the game accepts
QUEST = {"Arc": ("Archeologist", "lawful", "female"), "Bar": ("Barbarian", "neutral", "female"),
         "Cav": ("Caveman", "neutral", "female"), "Hea": ("Healer", "neutral", "female"),
         "Kni": ("Knight", "lawful", "female"), "Mon": ("Monk", "neutral", "male"),
         "Pri": ("Priest", "neutral", "female"), "Ran": ("Ranger", "neutral", "female"),
         "Rog": ("Rogue", "chaotic", "female"), "Sam": ("Samurai", "lawful", "female"),
         "Tou": ("Tourist", "neutral", "female"), "Val": ("Valkyrie", "neutral", "female"),
         "Wiz": ("Wizard", "neutral", "female")}
# levels with variants `<proto>-<n>`, picked by SPLEVTYPE
VARIANTS = {"bigrm", "medusa", "minetn", "minend", "soko1", "soko2", "soko3", "soko4"}
FLIPPED = {"soko1-1": (1, 2, 3), "minetn-1": (1, 2, 3), "medusa-1": (1, 2, 3),
           "bigrm-7": (1, 2, 3), "castle": (2,)}
DOOM = "The_Dungeons_of_Doom"
# do_mkroom's types (mkroom.h) and a level of the Dungeons deep enough (mklev.c:1345)
ZOOS = {"shop": (r"(?:1[4-9]|2\d)", 4), "court": (2, 8), "leprehall": (11, 9),
        "zoo": (8, 10), "temple": (10, 12), "beehive": (5, 13), "morgue": (6, 14),
        "anthole": (13, 16), "barracks": (7, 18), "swamp": (3, 19), "cocknest": (12, 20)}
FLIP_DRAW = r"rng rn2\(2\)=%d @flip_level_rnd \S+\n"
ORDINARY = r"\A(?!.*^level mark enter)(?=.*^level mark end)"


def write(name, comment, meta, items):
    lines = [f"; {name}: {comment}", "@levels", "@nodebug", "@state", "@lua -"]
    lines += [f"@{k} {v}".rstrip() for k, v in meta.items()]
    lines += ["@cap 170", "@reseed", "@timeout 60", "probe", "log on"] + items
    (SCENARIOS / f"{name}.script").write_text("\n".join(lines) + "\n")


def place(stem):
    """(mklv arguments, SPLEVTYPE, meta) of a level file."""
    head = stem.split("-")[0]
    if head in QUEST:
        role, align, gender = QUEST[head]
        what = stem.split("-")[1]
        spot = {"fila": f"{head}-loca -1", "filb": f"{head}-loca 1"}.get(what, stem)
        return spot, "", {"role": role, "align": align, "gender": gender}
    if head in VARIANTS:
        return head, stem, {}
    if stem == "minefill":
        return "The_Gnomish_Mines 1", "", {}
    if stem == "hellfill":
        return "valley 1", "", {}
    return stem, "", {}


def flip_want(stem, c):
    """The draws of flip_level_rnd that give the flip `c` (1 up-down, 2 left-right);
    castle has `noflipy`, so it draws only for the second."""
    draws = [(c >> 1) & 1] if stem == "castle" else [c & 1, (c >> 1) & 1]
    return "".join(FLIP_DRAW % d for d in draws)


def splev(stem):
    spot, variant, meta = place(stem)
    file = re.escape(stem)
    for c in (0,) + FLIPPED.get(stem, ()):
        m = dict(meta)
        if variant:
            m["splevtype"] = variant
        want = rf"^level mark leave file={file}\.lua "
        if stem in FLIPPED:
            want = rf"\A(?=.*^level mark leave file={file}\.lua )(?=.*{flip_want(stem, c)})"
        m.update(want=want, retry=60)
        name = f"splev-{stem}" + (f"-flip{c}" if c else "")
        flip = f", flip {c}" if c else (", not flipped" if stem in FLIPPED else "")
        write(name, f"{stem}.lua made at its place by mklev (mklv {spot}){flip}", m,
              [f"mklv {spot}"])


def mazes():
    # create_maze(-1, -1, !rn2(5)) draws its width (rnd(4)); (1, 1) does not
    wide, narrow = r"(?=.*@create_maze)", r"(?!.*@create_maze)"
    for n, (corr, width) in enumerate([(c, w) for c in (0, 1) for w in (wide, narrow)] * 2, 1):
        want = rf"\A(?=.*^level mark enter file=- )(?=.*^level flags2 [^\n]*corrmaze={corr} ){width}"
        write(f"maze-{n:02d}", "a maze without a file between Medusa and the Castle "
              f"(corrmaze={corr}, {'wide' if width == wide else 'narrow'})",
              {"want": want, "retry": 200}, ["mklv medusa 1"])


def real():
    depths = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21]
    for n, d in enumerate(depths, 1):
        write(f"level-real-{n:02d}", f"an ordinary level {d} of the Dungeons, C's themes",
              {"want": ORDINARY, "retry": 60}, [f"mklv {DOOM} {d}"])
    write("level-real-second", "a second level of the Dungeons after the first",
          {"want": ORDINARY, "retry": 60}, [f"mklv {DOOM} 6", f"mklv {DOOM} 8"])
    write("level-real-branch", "an ordinary level with a branch",
          {"want": ORDINARY + r"(?=.*^level stair \S+ up=\d ladder=\d to=[1-9])",
           "retry": 100}, [f"mklv {DOOM} 3"])
    write("level-real-vault", "an ordinary level with a vault",
          {"want": ORDINARY + r'(?=.*"has_vault":1)', "retry": 60}, [f"mklv {DOOM} 6"])


def themed_names():
    """[(is a fill, name)] of themerms.lua, in its order."""
    out, fills = [], None
    for ln in (DAT / "themerms.lua").read_text().splitlines():
        if ln.startswith("themeroom_fills = {"):
            fills = True
        elif ln.startswith("themerooms = {"):
            fills = False
        elif ln.startswith("}"):
            fills = None
        elif fills is not None and (m := re.match(r"      name = (['\"])(.*)\1,", ln)):
            out.append((fills, m.group(2)))
    return out


def made_want(fill):
    """An ordinary level of which C ran the forced room or fill: the kit's patch of themerms.lua
    says so, and record.py refuses a trace without it."""
    kind = "fill" if fill else "room"
    return ORDINARY + rf"(?=.*^msg oracle kit: themed {kind} made$)"


def themed():
    for fill, name in themed_names():
        slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
        key = "themermfill" if fill else "themerm"
        stem = f"themed-fill-{slug}" if fill else f"themed-{slug}"
        write(stem, f"{'fill' if fill else 'room'} '{name}' of themerms.lua (nh.debug_themerm)",
              {key: name, "want": made_want(fill), "retry": 60}, [f"mklv {DOOM} 6"])


def zoos():
    for name, (rtype, depth) in ZOOS.items():
        want = ORDINARY + rf"(?=.*^level room [^\n]*orig_rtype={rtype} )"
        write(f"zoo-{name}", f"a {name} made by makelevel, rooms as `@plainlevel fill`",
              {"plainlevel": "fill", "want": want, "retry": 200}, [f"mklv {DOOM} {depth}"])


def main():
    for stem in sorted(p.stem for p in DAT.glob("*.lua") if p.stem not in NOT_LEVELS):
        splev(stem)
    write("rogue", "the Rogue level (no file)", {"runs": 3, "want": r"^level mark end"},
          ["mklv rogue"])
    mazes()
    real()
    themed()
    zoos()


if __name__ == "__main__":
    main()
