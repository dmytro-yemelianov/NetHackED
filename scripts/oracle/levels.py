"""Oracle kit, O1 (M6b): what the traces of the dungeon and the levels add to
record.py: their folder, the kit switches, the compaction of a long one and the
dungeon table. Formats: tests/oracle/README.md."""

FOLDER = "levels"  # under tests/oracle/traces
# `@<key>` -> the variable the patched C reads under the kit switch
ENV = {"splevtype": "SPLEVTYPE", "themerm": "THEMERM", "themermfill": "THEMERMFILL"}
SEEDS = 50  # the games of the dungeon table


def folder(meta, traces):
    return traces / FOLDER if meta["levels"] else traces


def env(meta):
    out = {var: meta[key] for key, var in ENV.items() if meta[key]}
    if meta["nodebug"]:
        out["NH_ORACLE_NODEBUG"] = "1"
    return out


def fnv(text):
    """FNV-1a 64 of the bytes of `text`."""
    h = 0xcbf29ce484222325
    for c in text.encode():
        h = ((h ^ c) * 0x100000001b3) & 0xffffffffffffffff
    return h


# the digits of `each=`: two for one draw's hash modulo 4093 (its top bits
# hardly change with a line's last characters, so they would not do)
DIGITS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+/"


def short(line):
    h = fnv(line) % 4093
    return DIGITS[h >> 6] + DIGITS[h & 63]


# draws a scenario's `@want` reads, kept as lines in a compacted trace
KEPT = ("@flip_level_rnd ", "@create_maze ")
# `getbones` is the first draw of a level: the draws before it are the game's (a
# replay leaves them out), so no hashed run may hold both
FIRST = "@getbones "


def compact(text, cap):
    """A trace over `cap` bytes keeps, for each hundred draws in a run, one
    `level drawhash` line over their `fn(args)=result` lines, with `each=`, a
    short hash of every draw, so that a replay names the first that differs. A
    run ends at
    any other line, so messages and marks keep their places, and at a draw of
    flip_level_rnd or create_maze (`KEPT`), which stays."""
    if len(text.encode()) <= cap:
        return text
    out, run = [], []

    def flush():
        if run:
            out.append(f"level drawhash n={len(run)} "
                       f"hash=0x{fnv(''.join(run)):016x} "
                       f"each={''.join(map(short, run))}")
            run.clear()

    for ln in text.splitlines():
        if ln.startswith("rng ") and FIRST in ln:
            flush()
            out.append(ln)
        elif ln.startswith("rng ") and not any(k in ln for k in KEPT):
            # rn2 through a pointer is logged as RND: the replay reads rn2
            run.append(ln.split()[1].replace("RND(", "rn2(") + "\n")
            if len(run) == 100:
                flush()
        else:
            flush()
            out.append(ln)
    flush()
    return "\n".join(out) + "\n"


def dungeon_table(record, name, meta, items):
    """`@table dungeon`: SEEDS games, each to its `log on`; the header of the
    first, then `level dgn seed <n>` and the block of each."""
    out = []
    for i in range(SEEDS):
        seed = record.name_seed(f"{name}-{i}")
        lines = record.run_driver(name, name, meta, items, seed)
        if not out:
            head = record.build_trace(name, name, meta, lines, seed)
            out = [ln for ln in head.splitlines() if ln.startswith("# ")]
        out.append(f"level dgn seed {seed}")
        out += [ln for ln in lines if ln.startswith("level dgn ")]
    dest = record.TRACES / FOLDER
    dest.mkdir(parents=True, exist_ok=True)
    text = "\n".join(out) + "\n"
    (dest / f"{name}.trace").write_text(text)
    print(f"{FOLDER}/{name}.trace {len(text.encode())} bytes")
