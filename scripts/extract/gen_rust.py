#!/usr/bin/env python3
"""Generate the Rust static tables from data/nethack-5.0/*.toml.

The TOML is the extracted C data (scripts/extract/c_tables.py); this step only
maps C vocabulary onto the engine's Rust types. Every mapping is exhaustive:
an unknown value aborts. Needs no C tree, so CI runs `--check` on every push.

Usage: gen_rust.py [--check]
"""
import re
import sys
try:
    import tomllib
except ImportError:
    import tomli as tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402  (the one place that names the C version)
DATA = nhv.data_dir(ROOT)
OUT = ROOT / "crates" / "nethacked-data" / "src" / "generated"
TYPES_OUT = ROOT / "crates" / "nethacked-types" / "src" / "generated"
CORE_OUT = ROOT / "crates" / "nethacked-core" / "src" / "generated"


def die(msg):
    sys.exit(f"gen_rust: {msg}")


def load(name, table):
    return tomllib.loads((DATA / name).read_text())[table]


def camel(name):
    name = re.sub(r"^the ", "", name, flags=re.I)
    return "".join(w[:1].upper() + w[1:] for w in re.split(r"[^A-Za-z0-9]+", name) if w)


def rs(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def pick(table, key, where):
    if key not in table:
        die(f"{where}: no mapping for {key!r}")
    return table[key]


# ----------------------------------------------------------------- monsters

AT = {"none": "Passive", "claw": "Claw", "bite": "Bite", "kick": "Kick", "butt": "Butt", "tuch": "Touch",
      "stng": "Sting", "hugs": "Hug", "spit": "Spit", "engl": "Engulf", "brea": "Breath", "expl": "Explode",
      "boom": "Boom", "gaze": "Gaze", "tent": "Tentacle", "weap": "Weapon", "magc": "Magic"}
AD = {"phys": "Phys", "magm": "MagicMissile", "fire": "Fire", "cold": "Cold", "slee": "Sleep",
      "disn": "Disintegrate", "elec": "Elec", "drst": "DrainStr", "acid": "Acid", "blnd": "Blind", "stun": "Stun",
      "slow": "Slow", "plys": "Paralyze", "drli": "DrainLife", "dren": "DrainEnergy", "legs": "Legs",
      "ston": "Stone", "stck": "Sticky", "sgld": "StealGold", "sitm": "StealItem", "sedu": "Seduce",
      "tlpt": "Teleport", "rust": "Rust", "conf": "Confuse", "dgst": "Digest", "heal": "Heal", "wrap": "Wrap",
      "were": "Lycanthropy", "drdx": "DrainDex", "drco": "DrainCon", "drin": "DrainInt", "dise": "Disease",
      "dcay": "Decay", "ssex": "SeduceSex", "halu": "Hallucinate", "deth": "Death", "pest": "Pestilence",
      "famn": "Famine", "slim": "Slime", "ench": "Disenchant", "corr": "Corrode", "poly": "Polymorph",
      "clrc": "Clerical", "spel": "Spell", "rbre": "RandomBreath", "samu": "StealAmulet", "curs": "Curse",
      "cncl": "Cancel"}
SIZE = {"tiny": "Tiny", "small": "Small", "medium": "Medium", "human": "Medium", "large": "Large",
        "huge": "Huge", "gigantic": "Gigantic"}
RESIST = {"fire": "fire_resistance", "cold": "cold_resistance", "sleep": "sleep_resistance",
          "poison": "poison_resistance", "elec": "shock_resistance", "disint": "disintegration_resistance",
          "acid": "acid_resistance", "stone": None}
RACE = ["elf", "dwarf", "gnome", "orc", "human"]  # C race flag precedence (M2_*)
SOUND = {n: n.capitalize() for n in (
    "silent bark mew roar bellow growl sqeek sqawk chirp hiss buzz grunt neigh moo wail gurgle burble trumpet "
    "shriek bones laugh mumble imitate were orc humanoid arrest soldier guard djinni nurse seduce vampire bribe "
    "cuss rider leader nemesis guardian sell oracle priest spell boast groan").split()}  # C MS_*, monflag.h:10
BREATH = {"fire": "Fire", "cold": "Cold", "elec": "Shock", "slee": "Sleep", "drst": "Poison",
          "disn": "Disintegration"}
GAZE = {"plys": "Paralysis", "ston": "Petrification", "conf": "Confusion"}


def monster_names(mons):
    """Unique display names; C names repeat (were-creatures, player monsters)."""
    # Gendered species (NAMS) display their male name, as C does for a male
    # monster; when that name is already taken (player-monster "priest" after
    # the temple priest) the neutral C name is used instead.
    used, out = set(), {}
    for m in mons:
        name = m.get("name_male") or m["name"]
        if name.lower() in used:
            name = m["name"] if m.get("name_male") else f"human {name}"
        if name.lower() in used:
            die(f"{m['src']}: duplicate monster name {name}")
        used.add(name.lower())
        out[m["id"]] = name
    return out


def monster_entry(m, name):
    w = m["src"]
    res = sorted(r for r in (pick(RESIST, x, w) for x in m.get("resists", [])) if r)
    if "see_invis" in m.get("flags1", []):
        res.append("see_invisible")
    intr = ("Intrinsics::empty()" if not res else
            "Intrinsics { " + "".join(f"{r}: true, " for r in sorted(set(res))) + "..Intrinsics::empty() }")
    attacks, abilities = [], []
    for a in m.get("attacks", []):
        attacks.append(f"Attack {{ at: AttackType::{pick(AT, a['at'], w)}, "
                       f"ad: DamageType::{pick(AD, a['ad'], w)}, n: {a['n']}, d: {a['d']} }}")
        if a["at"] == "brea" and a["ad"] in BREATH:
            abilities.append(f"MonsterAbility::Breath {{ breath: BreathType::{BREATH[a['ad']]} }}")
        if a["at"] == "magc" and a["ad"] in ("spel", "clrc"):
            # Engine approximation of C castmu() until it is ported: the strongest
            # spell the caster's level reaches in C's spell table, every 8 turns.
            spell = ("SummonMonsters" if a["ad"] == "spel" and m["level"] >= 18
                     else "CurseItems" if m["level"] >= (13 if a["ad"] == "spel" else 8)
                     else "CauseWounds")
            abilities.append(f"MonsterAbility::Spellcaster {{ spell: MonsterSpell::{spell}, cooldown_turns: 8 }}")
        if a["at"] == "gaze" and a["ad"] in GAZE:
            abilities.append(f"MonsterAbility::Gaze {{ gaze: GazeType::{GAZE[a['ad']]} }}")
    f1, f2 = m.get("flags1", []), m.get("flags2", [])
    aln = m["alignment"]
    alignment = ("Unaligned" if aln == -128 else "Lawful" if aln > 0 else "Chaotic" if aln < 0 else "Neutral")
    race = next((r for r in RACE if r in f2), None)
    level = m["level"]
    hp = 3 if level == 0 else (9 * level + 1) // 2
    # M3_WAITFORU / M3_CLOSE set STRAT_WAITMASK: the monster does not move (monmove.c:717)
    waits = {"waitforu", "close"} & set(m.get("flags3", []))
    ai = ("Stationary" if m["speed"] == 0 or waits else "Shopkeeper" if m["id"] == "SHOPKEEPER"
          else "CompanionPet" if "domestic" in f2 else "MeleeHunter")
    glyph = m["glyph"].replace("\\", "\\\\").replace("'", "\\'")
    return f"""    MonsterArchetype {{
        // {w}
        id: MonsterSpeciesId::{m['id']},
        name: {rs(name)},
        glyph: '{glyph}',
        corpse_timeout_policy: CorpseTimeoutPolicy::{pick({"ordinary": "Ordinary", "never": "Never", "rider": "Rider"}, m["corpse_timeout_policy"], w)},
        corpse_thaw_policy: CorpseThawPolicy::{pick({"ordinary": "Ordinary", "ice_troll": "IceTroll"}, m["corpse_thaw_policy"], w)},
        base_hp: {hp},
        max_hp: {hp},
        ac: {m['ac']},
        level: {level},
        speed: {m['speed']},
        alignment: Alignment::{alignment},
        intrinsics: {intr},
        attacks: &[{", ".join(attacks)}],
        size: MonsterSize::{pick(SIZE, m['size'], w)},
        body_weight: {m['weight']},
        corpse_nutrition: {m['nutrition']},
        peaceful_by_default: {str('peaceful' in f2).lower()},
        always_hostile: {str('hostile' in f2).lower()},
        maligntyp: {max(-128, min(127, aln))},
        msound: MonsterSound::{SOUND.get(m.get('sound'), 'Other')},
        m2_race: {f'Some(RaceId::{race.capitalize()})' if race else 'None'},
        is_human: {str('human' in f2).lower()},
        is_unique: {str('uniq' in m.get('gen', [])).lower()},
        mindless: {str('mindless' in f1).lower()},
        ai_behavior: AiBehavior::{ai},
        abilities: &[{", ".join(abilities)}],
        difficulty: {m['difficulty']},
        frequency: {m.get('frequency', 0)},
        gen_flags: &[{", ".join(rs(g) for g in m.get('gen', []))}],
        flags: &[{", ".join(rs(g) for g in m.get('flags1', []) + m.get('flags2', []) + m.get('flags3', []))}],
    }},
"""


def id_table(ty, doc, ids):
    """Index newtype constants named exactly as the C enum, plus the C names by index."""
    return (f"c_id!({ty}, {len(ids)});\n\n"
            f"/// {doc}\n#[allow(missing_docs)]\nimpl {ty} {{\n"
            + "".join(f"    pub const {c}: Self = Self({i});\n" for i, c in enumerate(ids))
            + "    /// C enum name of every id, by index.\n"
            "    pub const C_NAMES: &'static [&'static str] = &[\n"
            + "".join(f"        {rs(c)},\n" for c in ids) + "    ];\n}\n\n")


def render_monsters(mons, colors):
    names = monster_names(mons)
    return (HEADER + id_table("MonsterSpeciesId", "Monster species ids: C `PM_*` names (prefix dropped), `mons[]` order.",
                              [m["id"] for m in mons])
            + "/// The bestiary, generated from `data/" + nhv.data_name() + "/monsters.toml`; index = id.\n"
            "pub static BESTIARY: &[MonsterArchetype] = &[\n"
            + "".join(monster_entry(m, names[m["id"]]) for m in mons) + "];\n"
            + color_table("MONSTER_COLORS", "C `mons[].mcolor`", mons, colors)
            + pmnames_table(mons))


def pmnames_table(mons):
    """C `mons[].pmnames[MALE|FEMALE|NEUTRAL]` (monsters.h NAM/NAMS/NAMF), by species id."""
    opt = lambda v: f"Some({rs(v)})" if v else "None"
    rows = "".join(f"    [{opt(m.get('name_male'))}, {opt(m.get('name_female'))}, {opt(m.get('name'))}],\n"
                   for m in mons)
    return ("\n/// C `mons[].pmnames`, by species id: `[MALE, FEMALE, NEUTRAL]`; a null name is `None`\n"
            "/// (`pmname()` falls back to NEUTRAL, see `pmname`).\n"
            f"pub static PMNAMES: [[Option<&str>; 3]; {len(mons)}] = [\n{rows}];\n")


# -------------------------------------------------------------------- items

CLASS = {"illobj": "Illegal", "weapon": "Weapon", "armor": "Armor", "ring": "Ring", "amulet": "Amulet", "tool": "Tool",
         "food": "Food", "potion": "Potion", "scroll": "Scroll", "spbook": "Spellbook", "wand": "Wand",
         "coin": "Coin", "gem": "Gem", "rock": "Rock", "ball": "Ball", "chain": "Chain", "venom": "Venom"}
PREFIX = {"wand": "wand of ", "ring": "ring of ", "potion": "potion of ", "scroll": "scroll of ",
          "spbook": "spellbook of "}
NO_PREFIX = {"SPE_NOVEL", "SPE_BOOK_OF_THE_DEAD"}  # objnam.c obj_typename() exceptions
SLOT = {"suit": "Suit", "cloak": "Cloak", "helm": "Helmet", "shield": "Shield", "gloves": "Gloves",
        "boots": "Boots", "shirt": "Shirt"}
WDIR = {"nodir": "NoDir", "immediate": "Immediate", "ray": "Ray"}


def object_name(o):
    """Identified singular name, as objnam.c obj_typename() builds it."""
    prefix = "" if o["id"] in NO_PREFIX else PREFIX.get(o["class"], "")
    return prefix + o["name"]


def item_entry(variant, name, o, artifact=None):
    w = o["src"]
    cls = pick(CLASS, o["class"], w)
    flags = o.get("flags", [])
    sdam, ldam = o.get("damage_small", 0), o.get("damage_large", 0)
    armor = o["class"] == "armor"
    wdir = pick(WDIR, o["dir"][0], w) if o["class"] == "wand" and o.get("dir") else None
    if o["class"] == "wand" and wdir is None:
        die(f"{w}: wand without direction")
    src = artifact["src"] if artifact else w
    return f"""    ItemArchetype {{
        // {src}
        id: ItemKindId::{variant},
        name: {rs(name)},
        class: ItemClass::{cls},
        weight: {o['weight']},
        cost: {artifact['cost'] if artifact else o['cost']},
        damage_small: ({1 if sdam else 0}, {sdam}),
        damage_large: ({1 if ldam else 0}, {ldam}),
        ac_bonus: {o['oc1'] if armor else 0},
        is_container: {str('container' in flags).lower()},
        is_bag_of_holding: {str(o['id'] == 'BAG_OF_HOLDING').lower()},
        oc_magic: {str('magic' in flags or artifact is not None).lower()},
        wand_dir: {f'Some(WandDir::{wdir})' if wdir else 'None'},
        nutrition: {o['nutrition']},
        prob: {0 if artifact else o['prob']},
        oc_delay: {o['delay']},
        oprop: {f"Some(Prop::{camel_c(o['property'])})" if o.get('property') else 'None'},
        material: {rs(o.get('material', 'none'))},
        magic_cancellation: {o['oc2'] if armor else 0},
        armor_slot: {f"Some(ArmorSlot::{pick(SLOT, o['armor_slot'], w)})" if armor else 'None'},
        artifact: {str(artifact is not None).lower()},
        unique: {str("unique" in flags).lower()},
    }},
"""


def render_items(objs, arts, colors, skill_vars):
    by_id = {o["id"]: o for o in objs}
    rows = [(o["id"], object_name(o), o, None) for o in objs if "name" in o]  # unnamed = extra scroll labels
    rows += [("ART_" + a["id"], a["name"], by_id[a["base"]], a) for a in arts]
    return (HEADER + id_table("ItemKindId", "Item kind ids: C `objects[]` names, then artifacts as C `ART_*`.",
                              [r[0] for r in rows])
            + "/// The item catalog, generated from `data/" + nhv.data_name() + "/{objects,artifacts}.toml`; index = id.\n"
            "pub static ITEM_CATALOG: &[ItemArchetype] = &[\n"
            + "".join(item_entry(*r) for r in rows) + "];\n"
            + "\n/// C `objects[].oc_skill` by id: the `P_*` name (prefix dropped, lower case)\n"
            "/// and whether C negates it (ammunition and missiles); `None` is `P_NONE`.\n"
            "pub static ITEM_SKILLS: &[Option<(&str, bool)>] = &[\n"
            + "".join(item_skill(r[2]) for r in rows) + "];\n"
            + "\n/// C `objects[].oc_skill` by id as a [`Skill`] and whether C\n"
            "/// negates it (ammunition and missiles); `None` is `P_NONE`.\n"
            "pub static ITEM_SKILL_IDS: &[Option<(nethacked_types::Skill, bool)>] = &[\n"
            + "".join(item_skill_id(r[2], skill_vars) for r in rows) + "];\n"
            + "\n/// C `objects[].oc_big` by id (an artifact: its base object's): `oc_bimanual`\n"
            "/// for weapons and tools, `oc_bulky` for armor (objclass.h).\n"
            "pub static ITEM_BIG: &[bool] = &[\n"
            + "".join(f"    {str('bimanual' in r[2].get('flags', [])).lower()},\n" for r in rows) + "];\n"
            + "\n/// C `objects[].oc_oc1` by id (an artifact: its base object's): `oc_hitbon`\n"
            "/// for weapons (objclass.h:100), `a_ac` for armor.\n"
            "pub static ITEM_OC1: &[i8] = &[\n"
            + "".join(f"    {r[2]['oc1']},\n" for r in rows) + "];\n"
            + "\n/// C `OBJ_DESCR(objects[])` by id before o_init's shuffle (an artifact: its base\n"
            "/// object's); `None` when C has no description.\n"
            "pub static ITEM_DESCRS: &[Option<&str>] = &[\n"
            + "".join(f"    {opt(r[2].get('appearance'))},\n" for r in rows) + "];\n"
            + "\n/// C `objects[].oc_material` by id (objclass.h:82; an artifact: its base object's).\n"
            "pub static ITEM_MATERIALS: &[Material] = &[\n"
            + "".join(f"    Material::{camel_c(r[2]['material'])},\n" for r in rows) + "];\n"
            + color_table("ITEM_COLORS", "C `objects[].oc_color` (an artifact: its base object's)",
                          [r[2] for r in rows], colors))


def item_skill_id(o, skill_vars):
    if "skill" not in o:
        return "    None,\n"
    var = pick(skill_vars, o["skill"].upper(), o["src"])
    return f"    Some((nethacked_types::Skill::{var}, {str(o.get('skill_is_ammo', False)).lower()})),\n"


def item_skill(o):
    if "skill" not in o:
        return "    None,\n"
    return f"    Some(({rs(o['skill'])}, {str(o.get('skill_is_ammo', False)).lower()})),\n"


# C: artifact.c set_artifact_intrinsic: `defn.adtyp` and each `spfx` with its property
ARTI_DEFN = {"fire": "FireRes", "cold": "ColdRes", "elec": "ShockRes", "magm": "Antimagic", "disn": "DisintRes",
             "drst": "PoisonRes", "drli": "DrainRes"}
ARTI_SPFX = {"search": "Searching", "esp": "Telepat", "stlth": "Stealth", "regen": "Regeneration",
             "tctrl": "TeleportControl", "eregen": "EnergyRegeneration", "hspdam": "HalfSpdam", "hphdam": "HalfPhdam",
             "reflect": "Reflecting", "protect": "Protection"}


def artifact_worn_props(a):
    ad = a.get("defense", {}).get("ad")
    out = [ARTI_DEFN[ad]] if ad in ARTI_DEFN else []
    out += [ARTI_SPFX[s] for s in a["spfx"] if s in ARTI_SPFX]
    if "warn" in a["spfx"]:  # spec_m2: SPFX_DFLAG2 warns of one kind only
        out.append("WarnOfMon" if "dflag2" in a["spfx"] else "Warning")
    if a["id"] == "SUNSWORD":
        out.append("BlndRes")
    return out


# C: include/artifact.h SPFX_*: each `spfx` word's bit
SPFX_BIT = {"nogen": 0x1, "restr": 0x2, "intel": 0x4, "speak": 0x8, "seek": 0x10, "warn": 0x20, "attk": 0x40,
            "defn": 0x80, "drli": 0x100, "search": 0x200, "behead": 0x400, "halres": 0x800, "esp": 0x1000,
            "stlth": 0x2000, "regen": 0x4000, "eregen": 0x8000, "hspdam": 0x10000, "hphdam": 0x20000,
            "tctrl": 0x40000, "luck": 0x80000, "dmons": 0x100000, "dclas": 0x200000, "dflag1": 0x400000,
            "dflag2": 0x800000, "dalign": 0x1000000, "xray": 0x2000000, "reflect": 0x4000000, "protect": 0x8000000}
ARTI_ALIGN = {1: "Lawful", 0: "Neutral", -1: "Chaotic", -128: "Unaligned"}


# C `AD_*` of artilist[]'s attacks, as `DamageType` names them
ARTI_AD = {"phys": "Phys", "fire": "Fire", "cold": "Cold", "elec": "Elec", "drli": "DrainLife", "stun": "Stun",
           "drst": "DrainStr", "blnd": "Blind", "magm": "MagicMissile", "were": "Lycanthropy"}


def render_artifact_powers(arts):
    """The rest of C's artilist[] row of each artifact."""
    def attack(a):
        return f"Some(ArtiAttack {{ ad: DamageType::{ARTI_AD[a['ad']]}, n: {a['n']}, d: {a['d']} }})" if a else "None"

    def word(s):
        return f"Some({rs(s)}.to_owned())" if s else "None"
    arms = ""
    for a in arts:
        targets = a.get("targets", [])
        assert len(targets) <= 1, a["id"]
        arms += (f"        {rs('ART_' + a['id'])} => ArtifactPowers {{ attack: {attack(a.get('attack'))}, "
                 f"defense: {attack(a.get('defense'))}, carried: {attack(a.get('carried'))}, "
                 f"cspfx: {sum(SPFX_BIT[x] for x in a.get('cspfx', [])):#x}, targets: {word(targets[0] if targets else None)}, "
                 f"invoke: {word(a.get('invoke'))}, cost: {a['cost']}, color: {word(a.get('color'))} }},\n")
    return ("\n/// The rest of C `artilist[]`'s row of the artifact `id`.\n// C: artilist.h artilist\n"
            "pub fn artifact_powers(id: &str) -> ArtifactPowers {\n    match id {\n" + arms
            + "        _ => ArtifactPowers::default(),\n    }\n}\n")


def render_artifacts(arts):
    rows = []
    for a in arts:
        role = "Some(" + rs(a["role"]) + ")" if a.get("role") else "None"
        rows.append(f"    ({rs('ART_' + a['id'])}, ItemKindId::ART_{a['id']}, ItemKindId::{a['base']}, {str('nogen' in a['spfx']).lower()}, {a['gen_spe']}, {a['gift_value']}, {role}, {str(a['id'] == 'GRIMTOOTH').lower()}),\n")
    worn = ("\n/// The properties an artifact confers in its slot by `defn` and `spfx`\n"
            "/// (C: part of `set_artifact_intrinsic` (artifact.c), a mask other than `W_ART`).\n"
            "pub const ARTIFACT_WORN_PROPS: &[(&str, &[Prop])] = &[\n"
            + "".join(f"    ({rs('ART_' + a['id'])}, &[{', '.join('Prop::' + x for x in props)}]),\n"
                      for a in arts if (props := artifact_worn_props(a))) + "];\n")
    marks = ("\n/// C `artilist[]`'s `spfx`, `alignment` and `race`.\n"
             "pub const ARTIFACT_MARKS: &[(&str, u64, Alignment, Option<&str>)] = &[\n"
             + "".join(f"    ({rs('ART_' + a['id'])}, {sum(SPFX_BIT[x] for x in a['spfx']):#x}, "
                       f"Alignment::{ARTI_ALIGN[a['alignment']]}, {opt(a.get('race'))}),\n" for a in arts) + "];\n")
    return HEADER + "pub const ARTIFACT_ROWS: &[ArtifactRow] = &[\n" + "".join(rows) + "];\n" + worn + marks + render_artifact_powers(arts)


def render_class_probs(tables):
    out = ""
    for t in tables:
        rows = "".join(f"    ({e['prob']}, ItemClass::{pick(CLASS, e['class'], t['src'])}),\n" for e in t["entries"])
        out += (f"\n/// C `{t['id']}[]` ({t['src']}): `(percent, class)`, rolled with `rnd(100)`.\n"
                f"pub static {t['id'].upper()}: &[(u32, ItemClass)] = &[\n{rows}];\n")
    return out


STATS = ["str", "int", "wis", "dex", "con", "cha"]


def advance(a):
    return ("Advance { " + ", ".join(f"{k}: {a[k]}" for k in ["infix", "inrnd", "lofix", "lornd", "hifix", "hirnd"])
            + " }")


def opt(s):
    return f"Some({rs(s)})" if s else "None"


def abilities(r):
    """C `*_abil[]` (attrib.c) rows: level, property (C `H<name>`, lower case), gain and lose words."""
    return "&[" + ", ".join(f"LevelAbility {{ level: {a['level']}, property: {rs(a['property'])}, "
                            f"gain: {rs(a['gain'])}, lose: {rs(a['lose'])} }}" for a in r.get("abilities", [])) + "]"


def role_spells(r):
    """C `spelbase` .. `spelsbon` of `struct Role` (include/you.h)."""
    stat = pick({"int": "Int", "wis": "Wis"}, r["spell_stat"], r["src"])
    return (f"RoleSpells {{ spelbase: {r['spell_base']}, spelheal: {r['spell_heal']}, spelshld: {r['spell_shield']}, "
            f"spelarmr: {r['spell_armor']}, spelstat: SpellStat::{stat}, "
            f"spelspec: Some(ItemKindId::{r['spell_special']}), spelsbon: {r['spell_special_bonus']} }}")


# The Rust spelling of a role's variant where it differs from C's `name.m`.
ROLE_VARIANT = {"Archeologist": "Archaeologist"}
RACE_ALLOW = {"mh_human": "Human", "mh_elf": "Elf", "mh_dwarf": "Dwarf", "mh_gnome": "Gnome", "mh_orc": "Orc"}
GENDER_ALLOW = {"role_male": "Male", "role_female": "Female"}
ALIGN_ALLOW = {"role_lawful": "Lawful", "role_neutral": "Neutral", "role_chaotic": "Chaotic"}


def role_variant(r):
    return ROLE_VARIANT.get(r["name"], r["name"].replace(" ", ""))


def allow_lists(entry):
    def pick_of(table, ty):
        return "&[" + ", ".join(f"{ty}::{v}" for k, v in table.items() if k in entry["allow"]) + "]"

    return (f"Allowed {{ races: {pick_of(RACE_ALLOW, 'RaceId')}, genders: {pick_of(GENDER_ALLOW, 'Gender')}, "
            f"aligns: {pick_of(ALIGN_ALLOW, 'Alignment')} }}")


def render_role_ids(roles, races):
    """`RoleId` in C's `roles[]` order and each role's and race's `allow` mask."""
    ids = [role_variant(r) for r in roles]
    out = HEADER + "\n/// NetHack's player roles, in C's `roles[]` order.\n"
    out += "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]\n"
    out += '#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]\npub enum RoleId {\n'
    out += "".join(f"    {i},\n" for i in ids) + "}\n\n"
    out += "impl RoleId {\n    /// Every role, in C's order.\n"
    out += f"    pub const ALL: [RoleId; {len(ids)}] = [\n" + "".join(f"        RoleId::{i},\n" for i in ids) + "    ];\n\n"
    out += "    /// C `roles[].allow`.\n    pub fn allowed(self) -> Allowed {\n        match self {\n"
    out += "".join(f"            RoleId::{i} => {allow_lists(r)},\n" for i, r in zip(ids, roles))
    out += "        }\n    }\n}\n\n"
    out += "impl RaceId {\n    /// C `races[].allow`.\n    pub fn allowed(self) -> Allowed {\n        match self {\n"
    out += "".join(f"            RaceId::{r['id'].title()} => {allow_lists(r)},\n" for r in races)
    out += "        }\n    }\n}\n\n"
    out += "/// C `urole.mnum`: the monster that stands for a hero of the role.\n// C: role.c roles\n"
    out += "pub fn role_monster(role: RoleId) -> crate::monsters::MonsterSpeciesId {\n"
    out += "    use crate::monsters::MonsterSpeciesId as M;\n    match role {\n"
    out += "".join(f"        RoleId::{i} => M::{r['monster']},\n" for i, r in zip(ids, roles))
    return out + "    }\n}\n"


def render_quest_table(roles, arts, monsters):
    """What each role's quest names: its leader, nemesis, guardian and artifact."""
    art = {a["id"]: a["name"] for a in arts}
    mon = {m["id"]: m.get("name") or m["names"]["neutral"] for m in monsters}
    out = HEADER + "\n/// C `roles[]`: (role, leader, nemesis, artifact, homebase, intermed, guardian).\n"
    out += "pub(super) static QUEST_TABLE: &[[&str; 7]] = &[\n"
    for r in roles:
        cells = [role_variant(r), mon[r["leader"]], mon[r["nemesis"]], art[r["quest_artifact"]],
                 r["homebase"], r["intermed"], mon[r["guardian"]]]
        out += "    [" + ", ".join(rs(c) for c in cells) + "],\n"
    return out + "];\n"


def render_pantheons(roles):
    """C `roles[]`'s gods; a leading `_` marks a goddess. The Priest has none."""
    out = HEADER + "\nuse crate::roles::RoleId;\n\n/// C `lgod`, `ngod`, `cgod` of each role that has them.\n"
    out += "pub(super) fn god_names(role: RoleId) -> Option<[&'static str; 3]> {\n    match role {\n"
    for r in roles:
        gods = [g.removeprefix("_") for g in r["gods"]]
        value = "None" if not any(gods) else "Some([" + ", ".join(rs(g) for g in gods) + "])"
        out += f"        RoleId::{role_variant(r)} => {value},\n"
    out += "    }\n}\n\n/// Which of them has C's leading `_`, a goddess: lawful, neutral, chaotic.\n"
    out += "pub(super) fn goddesses(role: RoleId) -> [bool; 3] {\n    match role {\n"
    for r in roles:
        if any(g.startswith("_") for g in r["gods"]):
            flags = ", ".join("true" if g.startswith("_") else "false" for g in r["gods"])
            out += f"        RoleId::{role_variant(r)} => [{flags}],\n"
    return out + "        _ => [false; 3],\n    }\n}\n"


def render_roles(roles, races):
    arr = lambda d: "[" + ", ".join(str(d[k]) for k in STATS) + "]"
    out = HEADER + "\n/// C `roles[]` (src/role.c): attribute and advancement tables.\npub static ROLE_STATS: &[RoleStats] = &[\n"
    for r in roles:
        if len(r["ranks"]) != 9:
            die(f"{r['src']}: {r['name']} has {len(r['ranks'])} ranks")
        ranks = ", ".join(f"Rank {{ male: {rs(k['male'])}, female: {opt(k.get('female'))} }}" for k in r["ranks"])
        both = "role_male" in r["allow"] and "role_female" in r["allow"]
        pet = f"Some(MonsterSpeciesId::{r['pet']})" if r.get("pet") else "None"
        out += (f"    RoleStats {{ name: {rs(r['name'])}, name_female: {opt(r.get('name_female'))}, "
                f"both_genders: {str(both).lower()}, ranks: [{ranks}], abilities: {abilities(r)}, "
                f"attr_base: {arr(r['attr_base'])}, attr_dist: {arr(r['attr_dist'])}, "
                f"hp: {advance(r['hp_advance'])}, energy: {advance(r['energy_advance'])}, xlev: {r['xlev']}, "
                f"initial_record: {r['initial_record']}, spells: {role_spells(r)}, pet: {pet} }},\n")
    out += "];\n\n/// C `races[]` (src/role.c): attribute limits and advancement.\npub static RACE_STATS: &[RaceStats] = &[\n"
    for r in races:
        out += (f"    RaceStats {{ noun: {rs(r['noun'])}, adjective: {rs(r['adjective'])}, abilities: {abilities(r)}, "
                f"attr_min: {arr(r['attr_min'])}, attr_max: {arr(r['attr_max'])}, "
                f"hp: {advance(r['hp_advance'])}, energy: {advance(r['energy_advance'])} }},\n")
    return out + "];\n"


# ------------------------------------------------------ properties and skills

def camel_c(c_name):
    """A C enum name (`FIRE_RES`, `fire_res`) -> its Rust variant (`FireRes`)."""
    return "".join(w[:1].upper() + w[1:].lower() for w in c_name.split("_") if w)


# Rust names that differ from the C name: `SkillClass`'s old spelling, kept for saves.
SKILL_VARIANT = {"BARE_HANDED_COMBAT": "BareHanded"}
LEVEL_VARIANT = {"ISRESTRICTED": "Restricted"}


def skill_variants(skills):
    return {s["id"]: SKILL_VARIANT.get(s["id"], camel_c(s["id"])) for s in skills}


def render_skills(skills, levels, aliases):
    """C `enum p_skills` and `enum skill_levels` (include/skills.h) for nethacked-types."""
    var = skill_variants(skills)
    lv = {x["id"]: LEVEL_VARIANT.get(x["id"], camel_c(x["id"])) for x in levels}
    derive = ("#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]\n"
              "#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema))]\n#[repr(u8)]\n")
    out = HEADER + "\nuse serde::{Deserialize, Serialize};\n\n"
    out += ("/// C `enum p_skills` (include/skills.h), with C's values; C's `P_NONE` is `None`.\n" + derive
            + "pub enum Skill {\n" + "".join(f"    /// C `P_{s['id']}` ({s['src']}).\n    {var[s['id']]} = {s['value']},\n"
                                            for s in skills) + "}\n\n")
    out += ("/// C `enum skill_levels` (include/skills.h), with C's values.\n" + derive + "pub enum SkillLevel {\n"
            + "".join(f"    /// C `P_{x['id']}` ({x['src']}).\n    {lv[x['id']]} = {x['value']},\n" for x in levels)
            + "}\n\n")
    out += "impl Skill {\n    /// Every skill, in C order.\n"
    out += f"    pub const ALL: [Skill; {len(skills)}] = [\n" + "".join(f"        Skill::{var[s['id']]},\n" for s in skills) + "    ];\n"
    for a in aliases:
        if "target" in a:
            out += f"    /// C `P_{a['id']}` ({a['src']}).\n    pub const {a['id']}: Skill = Skill::{var[a['target']]};\n"
        else:
            out += f"    /// C `P_{a['id']}` ({a['src']}).\n    pub const {a['id']}: u32 = {a['value']};\n"
    out += ("\n    /// C's enum name (`P_DAGGER`).\n    pub const fn c_name(self) -> &'static str {\n        match self {\n"
            + "".join(f"            Skill::{var[s['id']]} => \"P_{s['id']}\",\n" for s in skills) + "        }\n    }\n")
    out += ("\n    /// C `P_NAME` (src/weapon.c): the skill's name; bare hands are \"martial arts\"\n"
            "    /// for a hero with C's `martial_bonus()`.\n"
            "    pub const fn name(self, martial: bool) -> &'static str {\n        match self {\n")
    for s in skills:
        if "martial_name" in s:
            out += (f"            Skill::{var[s['id']]} if martial => {rs(s['martial_name'])},\n")
        out += f"            Skill::{var[s['id']]} => {rs(s['name'])},\n"
    out += "        }\n    }\n\n    /// The skill with C value `v`.\n    pub fn from_c(v: u8) -> Option<Skill> {\n"
    out += "        Skill::ALL.into_iter().find(|s| *s as u8 == v)\n    }\n}\n"
    return out


def render_props(props, masks):
    """C `enum prop_types`, `propertynames[]` and the `W_*` and intrinsic masks."""
    out = HEADER + "//! C's properties (include/prop.h, src/timeout.c `propertynames[]`).\n\n"
    out += "use serde::{Deserialize, Serialize};\n\n"
    out += ("/// C `enum prop_types` (include/prop.h), with C's values. A C `*_RES` serializes as\n"
            "/// `*_resistance` (the old pack spelling `fire_resistance`) and reads the plain name too.\n"
            "#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]\n"
            "#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema))]\n"
            "#[serde(rename_all = \"snake_case\")]\n#[repr(u8)]\npub enum Prop {\n")
    for x in props:
        out += f"    /// C `{x['id']}` ({x['src']}).\n"
        if x["id"].endswith("_RES"):
            out += f"    #[serde(rename = {rs(x['id'][:-4].lower() + '_resistance')}, alias = {rs(x['id'].lower())})]\n"
        out += f"    {camel_c(x['id'])} = {x['value']},\n"
    out += "}\n\nimpl Prop {\n    /// Every property, in C order.\n"
    out += f"    pub const ALL: [Prop; {len(props)}] = [\n" + "".join(f"        Prop::{camel_c(x['id'])},\n" for x in props) + "    ];\n\n"
    out += ("    /// C `propertynames[]` (src/timeout.c): the property's English name.\n"
            "    pub const fn name(self) -> &'static str {\n        match self {\n"
            + "".join(f"            Prop::{camel_c(x['id'])} => {rs(x['name'])}, // {x['name_src']}\n" for x in props)
            + "        }\n    }\n\n    /// The property with C value `v`.\n    pub fn from_c(v: u8) -> Option<Prop> {\n"
            "        Prop::ALL.into_iter().find(|p| *p as u8 == v)\n    }\n}\n\n")
    out += ("/// C `W_*` masks (include/prop.h): where an object is worn or wielded.\n"
            "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]\n"
            "#[serde(transparent)]\npub struct WornMask(pub u32);\n\nimpl WornMask {\n")
    for m in masks:
        if m["kind"] == "worn":
            out += f"    /// C `{m['id']}` ({m['src']}).\n    pub const {m['id']}: Self = Self(0x{m['value']:08x});\n"
    out += ("\n    /// The mask's bits.\n    pub const fn bits(self) -> u32 {\n        self.0\n    }\n\n"
            "    /// Every bit of `other` is set.\n    pub const fn contains(self, other: Self) -> bool {\n"
            "        self.0 & other.0 == other.0\n    }\n\n    /// A bit of `other` is set.\n"
            "    pub const fn intersects(self, other: Self) -> bool {\n        self.0 & other.0 != 0\n    }\n}\n\n"
            "impl std::ops::BitOr for WornMask {\n    type Output = Self;\n\n    fn bitor(self, rhs: Self) -> Self {\n"
            "        Self(self.0 | rhs.0)\n    }\n}\n\n"
            "/// C `struct prop` `intrinsic` bits (include/prop.h): the timeout and the sources.\npub mod intrinsic {\n")
    for m in masks:
        if m["kind"] == "intrinsic":
            out += f"    /// C `{m['id']}` ({m['src']}).\n    pub const {m['id']}: u32 = 0x{m['value']:08x};\n"
    return out + "}\n"


def render_u_init(kits, choices, subs, macros, role_skills, skills, levels):
    """C's starting kits, `inv_subs[]` and `Skill_*[]` tables (src/u_init.c)."""
    var = skill_variants(skills)
    lv = {x["id"]: LEVEL_VARIANT.get(x["id"], camel_c(x["id"])) for x in levels}
    mac = {m["id"]: m["value"] for m in macros}
    out = HEADER + "//! C's starting inventories and role skill tables (src/u_init.c).\n\n"
    out += "use crate::items::ItemKindId;\nuse crate::roles::RaceId;\nuse nethacked_types::{ItemClass, Skill, SkillLevel};\n\n"
    out += ("/// C `struct trobj` (src/u_init.c:8-15): one entry of a starting kit.\n"
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct KitItem {\n"
            "    /// C `trotyp`; `None` is C's `UNDEF_TYP`: an object of `trclass` made at random.\n"
            "    pub trotyp: Option<ItemKindId>,\n"
            "    /// C `trspe`; [`KitItem::UNDEF_SPE`] keeps the made object's own.\n    pub trspe: i8,\n"
            "    /// C `trclass`.\n    pub trclass: ItemClass,\n"
            "    /// C `trquan_min` and `trquan_max`: `trquan` draws the quantity between them.\n"
            "    pub trquan_min: u8,\n    pub trquan_max: u8,\n"
            "    /// C `trbless`; [`KitItem::UNDEF_BLESS`] keeps the made object's own.\n    pub trbless: u8,\n}\n\n"
            f"impl KitItem {{\n    /// C `UNDEF_SPE` (src/u_init.c).\n    pub const UNDEF_SPE: i8 = {mac['UNDEF_SPE']};\n"
            f"    /// C `UNDEF_BLESS` (src/u_init.c).\n    pub const UNDEF_BLESS: u8 = {mac['UNDEF_BLESS']};\n}}\n")
    static = lambda k: k.upper()
    for k in kits:
        rows = ""
        for i in k["items"]:
            w = f"{k['src']} {k['id']}"
            otyp = f"Some(ItemKindId::{i['otyp']})" if "otyp" in i else "None"
            spe = "KitItem::UNDEF_SPE" if i["spe"] == "UNDEF_SPE" else i["spe"]
            bless = "KitItem::UNDEF_BLESS" if i["bless"] == "UNDEF_BLESS" else i["bless"]
            rows += (f"    KitItem {{ trotyp: {otyp}, trspe: {spe}, trclass: ItemClass::{pick(CLASS, i['class'], w)}, "
                     f"trquan_min: {i['quan_min']}, trquan_max: {i['quan_max']}, trbless: {bless} }},\n")
        out += f"\n/// C `{k['id']}[]` ({k['src']}).\npub static {static(k['id'])}: &[KitItem] = &[\n{rows}];\n"
    roles = []
    for k in kits:
        if "role" in k:
            if not roles or roles[-1][0] != k["role"]:
                roles.append((k["role"], []))
            roles[-1][1].append(static(k["id"]))
    out += ("\n/// Each role's kits by C role name (`roles[].name.m`), as `u_init_role` gives them;\n"
            "/// a Barbarian has two, of which C picks one with `rn2(100)`.\n"
            "pub static ROLE_KITS: &[(&str, &[&[KitItem]])] = &[\n"
            + "".join(f"    ({rs(r)}, &[{', '.join(ks)}]),\n" for r, ks in roles) + "];\n")
    for c in choices:
        if "kits" in c:
            out += (f"\n/// C `{c['id']}[]` ({c['src']}): the Monk's spellbook, picked with `rn2(90) / 30`.\n"
                    f"pub static M_SPELL: &[&[KitItem]] = &[{', '.join(static(k) for k in c['kits'])}];\n")
        else:
            out += (f"\n/// C `{c['id']}[]` ({c['src']}): `u_init_race`'s instrument for an elven cleric or wizard.\n"
                    "pub static ELF_INSTRUMENTS: &[ItemKindId] = &[\n"
                    + "".join(f"    ItemKindId::{o},\n" for o in c["objects"]) + "];\n")
    out += ("\n/// C `inv_subs[]` (src/u_init.c): `(race, kit object, the race's object)`.\n"
            "pub static INV_SUBS: &[(RaceId, ItemKindId, ItemKindId)] = &[\n"
            + "".join(f"    (RaceId::{s['race'].capitalize()}, ItemKindId::{s['item']}, ItemKindId::{s['subs']}), // {s['src']}\n"
                      for s in subs) + "];\n")
    out += ("\n/// C `Skill_*[]` (src/u_init.c) by C role name: each skill's maximum; a skill the\n"
            "/// table lacks is restricted.\npub static ROLE_SKILLS: &[(&str, &[(Skill, SkillLevel)])] = &[\n")
    for r in role_skills:
        out += (f"    // {r['src']} {r['table']}\n    ({rs(r['id'])}, &[\n"
                + "".join(f"        (Skill::{var[x['skill']]}, SkillLevel::{lv[x['max']]}),\n" for x in r["skills"])
                + "    ]),\n")
    return out + "];\n"


# ------------------------------------------------- M4: per-object rows and tables

DIR_VALUE = {"nodir": 1, "immediate": 2, "ray": 3, "pierce": 1, "slash": 2, "whack": 4}  # objclass.h NODIR.., PIERCE..


def obj_dir(o):
    """C `oc_dir`: the zap style of a wand or spell, or the strike-mode mask of a weapon."""
    value = 0
    for name in o.get("dir", []):
        value |= pick(DIR_VALUE, name, o["src"])
    return value


def render_objclass(objs, arts):
    """The 463 `objects[]` rows by `ObjIdx` (C index minus 18) and each item kind's row (`ItemKindId::obj_index`)."""
    index = {o["id"]: i for i, o in enumerate(objs)}
    named = [o["id"] for o in objs if "name" in o]
    kind_rows = [index[i] for i in named] + [index[a["base"]] for a in arts]
    rows = ""
    for o in objs:
        f = o.get("flags", [])
        b = lambda n: str(n in f).lower()
        rows += (f"    ObjClass {{ class: ItemClass::{pick(CLASS, o['class'], o['src'])}, descr: {opt(o.get('appearance'))}, name_known: {b('name_known')}, merge: {b('mergeable')}, "
                 f"uses_known: {b('uses_known')}, charged: {b('charged')}, nowish: {b('no_wish')}, tough: {b('tough')}, "
                 f"unique: {b('unique')}, magic: {b('magic')}, color: {color_index(COLORS, o.get('color'), o['src'])}, "
                 f"material: Material::{camel_c(o['material'])}, prob: {o['prob']}, dir: {obj_dir(o)}, "
                 f"level: {o['oc2'] if o['class'] == 'spbook' else 0} }},\n")
    return (HEADER + f"\n/// C `objects[]` before o_init, by `ObjIdx` (C's index minus 18: slots 0 to 17 are the strange and generic\n/// objects); the order of `objects.toml`.\n"
            f"pub static OBJCLASSES: [ObjClass; {len(objs)}] = [\n{rows}];\n"
            f"\n/// `ObjIdx` (C's `objects[]` index minus 18) of each item kind (an artifact: its base object's).\n"
            f"pub static ITEM_OBJ_INDEX: [ObjIdx; {len(kind_rows)}] = [\n"
            + "".join(f"    ObjIdx({i}),\n" for i in kind_rows) + "];\n")


def tup(vals):
    return "(" + ", ".join(vals) + ")"


def slice_of(name, doc, ty, items):
    return (f"/// {doc}\npub static {name}: &[{ty}] = &[\n" + "".join(f"    {i},\n" for i in items) + "];\n\n")


def render_grammar(g):
    """C's word lists, for `nethacked-types` (the i18n crate depends on nothing else)."""
    where = lambda k: g[k][0]["src"]
    out = HEADER + "//! C's word lists of naming and grammar, each named after its C array.\n\n"
    for k in ("special_subjs", "as_is", "already_plural", "ch_k", "no_men", "no_man", "compounds",
              "sir_terry_novels", "candy_wrappers", "disco_orders_descr",
              "shirt_msgs", "hawaiian_motifs", "apron_msgs"):
        out += slice_of(k.upper(), f"C `{k}[]` ({where(k)}).", "&str", [rs(r["value"]) for r in g[k]])
    out += slice_of("ONE_OFF", f"C `one_off[]` ({where('one_off')}): `(singular, plural)`.", "(&str, &str)",
                    [tup([rs(r["sing"]), rs(r["plur"])]) for r in g["one_off"]])
    out += ("/// C `tintxts[]` row (eat.c:143), the empty last row included.\n"
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct Tintxt {\n    /// Description.\n"
            "    pub txt: &'static str,\n    /// Nutrition.\n    pub nut: i32,\n"
            "    /// Stocked by health food shops.\n    pub fodder: bool,\n"
            "    /// Causes slippery fingers.\n    pub greasy: bool,\n}\n\n")
    out += slice_of("TINTXTS", f"C `tintxts[]` ({where('tintxts')}), by `tin_variety`.", "Tintxt",
                    [f"Tintxt {{ txt: {rs(r['txt'])}, nut: {r['nut']}, fodder: {str(r['fodder']).lower()}, "
                     f"greasy: {str(r['greasy']).lower()} }}" for r in g["tintxts"]])
    out += slice_of("NAMES", f"C `names[]` ({where('names')}): the class names of the inventory, by class.",
                    "Option<&str>", [f"Some({rs(r['value'])})" if "value" in r else "None" for r in g["names"]])
    out += slice_of("CAPITAL_MONS", "The `mons[]` half of C's `CapMons` (`init_CapMons`, rumors.c:836, pass 1): "
                    "a capitalized `pmnames` entry, skipping a unique that `the_unique_pm` rejects. "
                    "The bogusmon half is not modelled (rumors, M8).",
                    "&str", [rs(r["value"]) for r in g["capital_mons"]])
    return out.rstrip("\n") + "\n"


def render_object_tables(t, objs):
    """The object tables of naming and o_init, named after their C arrays."""
    index = {o["id"]: i for i, o in enumerate(objs)}
    kind = lambda n: f"ItemKindId::{n}"
    idx = lambda n: f"ObjIdx({index[n]})"
    cls = lambda n: f"ItemClass::{pick(CLASS, n, 'object_tables')}"
    where = lambda k: t[k][0]["src"]
    out = (HEADER + "use nethacked_types::ItemClass;\n\nuse crate::{ItemKindId, Material, MonsterSpeciesId, ObjIdx};\n\n"
           "/// C `struct o_range` (objnam.c:3338): a wishable subrange of objects, by `ObjIdx` (C's index minus 18).\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct ORange {\n    /// Name.\n"
           "    pub name: &'static str,\n    /// Object class.\n    pub oclass: ItemClass,\n"
           "    /// First object of the range.\n    pub first: ObjIdx,\n    /// Last object of the range.\n"
           "    pub last: ObjIdx,\n}\n\n"
           "/// C's `enum mgender` (monflag.h:214): the gender a spelling of a monster name hints at.\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum GenderHint {\n    /// `MALE`.\n    Male,\n"
           "    /// `FEMALE`.\n    Female,\n    /// `NEUTRAL`: no hint.\n    Neutral,\n}\n\n"
           "/// C `struct alt_spl` (mondata.c:874): an alternate name of a monster.\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct AltSpl {\n    /// The spelling.\n"
           "    pub name: &'static str,\n    /// The species it names.\n    pub species: MonsterSpeciesId,\n"
           "    /// The gender it hints at.\n    pub gender: GenderHint,\n}\n\n")
    out += slice_of("JAPANESE_ITEMS", f"C `Japanese_items[]` ({where('japanese_items')}).", "(ItemKindId, &str)",
                    [tup([kind(r["obj"]), rs(r["name"])]) for r in t["japanese_items"]])
    out += slice_of("WRP", f"C `wrp[]` ({where('wrp')}); `WRPSYM` is its class by index.", "&str",
                    [rs(r["value"]) for r in t["wrp"]])
    out += slice_of("WRPSYM", f"C `wrpsym[]` ({where('wrpsym')}).", "ItemClass", [cls(r["class"]) for r in t["wrpsym"]])
    out += slice_of("O_RANGES", f"C `o_ranges[]` ({where('o_ranges')}).", "ORange",
                    [f"ORange {{ name: {rs(r['name'])}, oclass: {cls(r['class'])}, first: {idx(r['first'])}, "
                     f"last: {idx(r['last'])} }}" for r in t["o_ranges"]])
    out += slice_of("SPELLINGS", f"C `spellings[]` ({where('spellings')}): `(spelling, object)`.", "(&str, ItemKindId)",
                    [tup([rs(r["sp"]), kind(r["ob"])]) for r in t["spellings"]])
    out += slice_of("SHUFFLE_CLASSES", f"C `shuffle_classes[]` ({where('shuffle_classes')}).", "ItemClass",
                    [cls(r["class"]) for r in t["shuffle_classes"]])
    out += slice_of("SHUFFLE_TYPES", f"C `shuffle_types[]` ({where('shuffle_types')}).", "ObjIdx",
                    [idx(r["obj"]) for r in t["shuffle_types"]])
    out += slice_of("UNIQ_OBJS", f"C `uniq_objs[]` ({where('uniq_objs')}).", "ItemKindId",
                    [kind(r["obj"]) for r in t["uniq_objs"]])
    out += slice_of("DEF_INV_ORDER", f"C `def_inv_order[]` ({where('def_inv_order')}), without its 0 terminator.",
                    "ItemClass", [cls(r["class"]) for r in t["def_inv_order"]])
    out += slice_of("DKNOWNS", f"C `dknowns[]` ({where('dknowns')}).", "ItemClass", [cls(r["class"]) for r in t["dknowns"]])
    out += slice_of("GROWNUPS", f"C `grownups[][2]` ({where('grownups')}), in C order without the `NON_PM` "
                    "terminator: `(little, big)`. Some species appear in two rows; C's loops take the first match.",
                    "(MonsterSpeciesId, MonsterSpeciesId)",
                    [tup([f"MonsterSpeciesId::{r['little']}", f"MonsterSpeciesId::{r['big']}"]) for r in t["grownups"]])
    out += slice_of("ALT_NAMES", f"C `names[]` of `name_to_monplus` ({where('alt_names')}), in C order without its "
                    "terminator: the alternate spellings, outdated names and irregular plurals of monsters. "
                    "C takes the first row whose name starts the string.", "AltSpl",
                    [f"AltSpl {{ name: {rs(r['name'])}, species: MonsterSpeciesId::{r['species']}, "
                     f"gender: GenderHint::{r['gender'].capitalize()} }}" for r in t["alt_names"]])
    out += slice_of("MATERIALNM", f"C `materialnm[]` ({where('materialnm')}), by `enum obj_material_types`.", "&str",
                    [rs(r["value"]) for r in t["materialnm"]])
    out += ("impl Material {\n    /// C `materialnm[material]` (decl.c:90): the material's word.\n"
            "    pub const fn name(self) -> &'static str {\n        MATERIALNM[self as usize]\n    }\n}\n")
    return out.rstrip("\n") + "\n"


# ------------------------------------------------------- M5a: species bits, tables, circles

def render_mflags(flags, mons):
    """C's `M1_*`/`M2_*`/`M3_*`/`MR_*` bits (monflag.h) and each species' words of them."""
    by = {g: [f for f in flags if f["group"] == g] for g in ("m1", "m2", "m3", "mr")}
    names = [f["name"] for g in ("m1", "m2", "m3") for f in by[g]]
    if len(names) != len(set(names)):
        die("monster_flags.toml: one flag name in two groups")
    out = HEADER + "\nuse nethacked_types::MResist;\n\n"
    for g in ("m1", "m2", "m3"):
        for f in by[g]:
            out += f"/// C `{g.upper()}_{f['name'].upper()}` ({f['src']}).\npub const {g.upper()}_{f['name'].upper()}: u32 = {f['bit']:#010x};\n"
        out += "\n" + slice_of(f"{g.upper()}_NAMES", f"The `{g.upper()}_*` flags by their text names (the packs').", "(&str, u32)",
                               [tup([rs(f["name"]), f"{g.upper()}_{f['name'].upper()}"]) for f in by[g]])
    out += ("/// The `mflags1..3` words of text flags (the packs' form, `fly`, `nasty`, ...); a name that is no C flag adds nothing.\n"
            "pub fn flag_words<S: AsRef<str>>(flags: &[S]) -> [u32; 3] {\n    let mut words = [0u32; 3];\n"
            "    for flag in flags {\n        for (word, table) in words.iter_mut().zip([M1_NAMES, M2_NAMES, M3_NAMES]) {\n"
            "            if let Some((_, bit)) = table.iter().find(|(name, _)| *name == flag.as_ref()) {\n"
            "                *word |= bit;\n            }\n        }\n    }\n    words\n}\n\n"
            "/// C `mons[i]`: magic resistance, `mresists`, `mconveys` and `mflags1..3` of one species.\n"
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct SpeciesBits {\n"
            "    /// C `mr` (`LVL()`'s 4th value).\n    pub mr: u8,\n    /// C `mresists`.\n    pub resists: MResist,\n"
            "    /// C `mconveys`.\n    pub conveys: MResist,\n    /// C `mflags1`.\n    pub flags1: u32,\n"
            "    /// C `mflags2`.\n    pub flags2: u32,\n    /// C `mflags3`.\n    pub flags3: u32,\n}\n\n")
    mr_names = {f["name"] for f in by["mr"]}

    def word(m, g):
        known = {f["name"] for f in by[g]}
        return " | ".join(f"{g.upper()}_{pick({n: n for n in known}, n, m['src']).upper()}"
                          for n in m.get(f"flags{g[1]}", [])) or "0"

    def res(m, key):
        return " | ".join(f"MResist::{pick({n: n for n in mr_names}, n, m['src']).upper()}.0"
                          for n in m.get(key, [])) or "0"

    rows = "".join(
        f"    SpeciesBits {{ mr: {m['mr']}, resists: MResist({res(m, 'resists')}), conveys: MResist({res(m, 'conveys')}), "
        f"flags1: {word(m, 'm1')}, flags2: {word(m, 'm2')}, flags3: {word(m, 'm3')} }}, // {m['id']}\n" for m in mons)
    return (out + "/// C's `mons[]` bits, by `MonsterSpeciesId` index.\npub static SPECIES_BITS: &[SpeciesBits] = &[\n"
            + rows + "];\n")


def render_mresist(flags):
    """C's `MR_*` and `MR2_*` (monflag.h:62-83) as one `u16`, for `nethacked-types` (the arena reads it)."""
    out = (HEADER + "\nuse serde::{Deserialize, Serialize};\n\n"
           "/// C `mresists` and `mconveys` (`MR_*`, include/monflag.h:62-69), with the individual resistances `MR2_*`\n"
           "/// (:72-78) in the upper byte.\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]\n"
           "#[cfg_attr(feature = \"schema\", derive(schemars::JsonSchema))]\n#[serde(transparent)]\n"
           "pub struct MResist(pub u16);\n\n#[allow(missing_docs)]\nimpl MResist {\n")
    for f in (f for f in flags if f["group"] == "mr"):
        out += f"    /// C `{f['c']}` ({f['src']}).\n    pub const {f['name'].upper()}: Self = Self({f['bit']:#06x});\n"
    return (out + "    /// Does it have any of the bits of `other` (C `pm_resistance`: `(mresists & typ) != 0`)?\n"
            "    pub const fn intersects(self, other: Self) -> bool {\n        self.0 & other.0 != 0\n    }\n}\n")


def render_monster_tables(t, objs, maps):
    """The weapon, mimic, ghost and shop tables, named after their C arrays."""
    kind = lambda n: f"ItemKindId::{n}"
    cls = lambda n: f"ItemClass::{pick(CLASS, n, 'monster_tables')}"
    where = lambda k: t[k][0]["src"]
    shop = lambda n: ("ShopClass::Random" if n == "random" else "ShopClass::Vegetarian" if n == "vegetarian"
                      else f"ShopClass::Class({cls(n)})")
    out = (HEADER + "use nethacked_types::ItemClass;\n\nuse crate::symbols::cmap;\nuse crate::{ItemKindId, MonsterSpeciesId};\n\n"
           "/// C `struct throw_and_return_weapon` (include/hack.h:864).\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n"
           "pub struct ThrowAndReturn {\n    /// `otyp`.\n    pub otyp: ItemKindId,\n    /// `range`.\n    pub range: i32,\n"
           "    /// `tethered`.\n    pub tethered: bool,\n}\n\n"
           "/// An entry of C `syms[]` (makemon.c:2385), which mixes object classes with two markers.\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum MimicSym {\n"
           "    /// `MAXOCLASSES`: a piece of furniture (`furnsyms[]`).\n    Furniture,\n    /// An object class.\n"
           "    Class(ItemClass),\n    /// `S_MIMIC_DEF`: a strange object.\n    MimicDef,\n}\n\n"
           "/// A class of goods of C `struct shclass` (include/mkroom.h:27).\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n"
           "pub enum ShopClass {\n    /// `RANDOM_CLASS`.\n    Random,\n    /// `VEGETARIAN_CLASS` (shknam.c:19), `MAXOCLASSES + 1`.\n"
           "    Vegetarian,\n    /// An object class.\n    Class(ItemClass),\n}\n\n"
           "/// A kind of goods: a class, or one object (C's negative `itype`).\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n"
           "pub enum ShopItem {\n    /// `itype >= 0`.\n    Class(ShopClass),\n    /// `itype < 0`: `-OBJECT`.\n"
           "    Object(ItemKindId),\n}\n\n"
           "/// C `struct shclass` (include/mkroom.h:27) without the unused `shdist` and the shopkeeper names.\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct ShClass {\n    /// `name`.\n    pub name: &'static str,\n"
           "    /// `annotation`: the shorter name of `#overview`; `None` if the same.\n    pub annotation: Option<&'static str>,\n"
           "    /// `symb`: the class of the shop.\n    pub class: ShopClass,\n    /// `prob`: the share of shops in percent.\n"
           "    pub share: u32,\n    /// `iprobs[]` without its `{ 0, 0 }` fillers: `(percent, goods)`.\n"
           "    pub goods: &'static [(u32, ShopItem)],\n}\n\n"
           "/// `mndx` and `mlet` of C `struct qmchoices` (dogmove.c:1429): which pets a row is for.\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum QuickMimicPet {\n    /// `mndx`.\n"
           "    Species(MonsterSpeciesId),\n    /// `mlet`, as the letter of `MonsterDef.glyph`.\n    Class(char),\n"
           "    /// Both 0.\n    Any,\n}\n\n"
           "/// `m_ap_type` and `mappearance` of C `struct qmchoices` (dogmove.c:1429).\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum QuickMimicShape {\n    /// `M_AP_MONSTER`.\n"
           "    Monster(MonsterSpeciesId),\n    /// `M_AP_FURNITURE`, by `cmap` index.\n    Furniture(usize),\n"
           "    /// `M_AP_OBJECT`.\n    Object(ItemKindId),\n}\n\n")
    out += slice_of("RWEP", f"C `rwep[]` ({where('rwep')}): what a monster throws, in order of preference.", "ItemKindId",
                    [kind(r["obj"]) for r in t["rwep"]])
    out += slice_of("PWEP", f"C `pwep[]` ({where('pwep')}): polearms.", "ItemKindId", [kind(r["obj"]) for r in t["pwep"]])
    out += slice_of("ARWEP", f"C `arwep[]` ({where('arwep')}): throw-and-return weapons.", "ThrowAndReturn",
                    [f"ThrowAndReturn {{ otyp: {kind(r['obj'])}, range: {r['range']}, tethered: {str(bool(r['tethered'])).lower()} }}"
                     for r in t["arwep"]])
    out += slice_of("HWEP", f"C `hwep[]` ({where('hwep')}): hand-to-hand weapons, in order of preference.", "ItemKindId",
                    [kind(r["obj"]) for r in t["hwep"]])

    def mimic(r):
        v = r["value"]
        return ("MimicSym::Furniture" if v == "MAXOCLASSES" else "MimicSym::MimicDef" if v == "S_MIMIC_DEF"
                else f"MimicSym::Class({cls(v[:-6].lower())})")

    out += slice_of("MIMIC_SYMS", f"C `syms[]` ({where('mimic_syms')}): what a mimic may look like.", "MimicSym",
                    [mimic(r) for r in t["mimic_syms"]])
    out += slice_of("FURNSYMS", f"C `furnsyms[]` ({where('furnsyms')}): the furniture a mimic may look like, by `cmap` index.",
                    "usize", [f"cmap::{r['value']}" for r in t["furnsyms"]])
    out += slice_of("NASTIES", f"C `nasties[]` ({where('nasties')}): what `pick_nasty` chooses from, in C order: "
                    "20 neutral, 14 chaotic, 10 lawful.", "MonsterSpeciesId",
                    [f"MonsterSpeciesId::{r['pm']}" for r in t["nasties"]])
    out += slice_of("GHOSTNAMES", f"C `ghostnames[]` ({where('ghostnames')}).", "&str", [rs(r["value"]) for r in t["ghostnames"]])

    def goods(g):
        item = f"ShopItem::Object({kind(g['obj'])})" if "obj" in g else f"ShopItem::Class({shop(g['class'])})"
        return f"({g['prob']}, {item})"

    out += slice_of("SHTYPES", f"C `shtypes[]` ({where('shtype')}) without its sentinel, in C order.", "ShClass",
                    [f"ShClass {{ name: {rs(s['name'])}, annotation: "
                     f"{'Some(' + rs(s['annotation']) + ')' if 'annotation' in s else 'None'}, class: {shop(s['class'])}, "
                     f"share: {s['share']}, goods: &[{', '.join(goods(g) for g in s['goods'])}] }}" for s in t["shtype"]])

    def quick(r):
        pm = lambda n: f"MonsterSpeciesId::{n}"
        pet = (f"Species({pm(r['species'])})" if "species" in r else f"Class({r['class']!r})" if "class" in r else "Any")
        shape = {"monster": f"Monster({pm(r['shape'])})", "furniture": f"Furniture(cmap::{r['shape']})",
                 "object": f"Object({kind(r['shape'])})"}[r["as"]]
        return f"(QuickMimicPet::{pet}, QuickMimicShape::{shape})"

    out += slice_of("QM", f"C `qm[]` ({where('quick_mimic')}): what a pet that ate a mimic may look like; the last row fits any.",
                    "(QuickMimicPet, QuickMimicShape)", [quick(r) for r in t["quick_mimic"]])
    return out.rstrip("\n") + "\n"


def render_circles(c):
    """C `circle_data[]` and `circle_start[]` (vision.c), for the dungeon crate, which reads no `nethacked-data`."""
    row = lambda k: [str(r["value"]) for r in c[k]]
    return (HEADER + "\n/// C `circle_data[]` (src/vision.c:27): the limit offsets of one quadrant of each circle, radius 0 to\n"
            "/// `MAX_RADIUS`; a circle of radius r has r + 1 of them; `MAX_RADIUS + 1` ends the table.\n"
            f"pub static CIRCLE_DATA: [i16; {len(c['circle_data'])}] = [{', '.join(row('circle_data'))}];\n\n"
            "/// C `circle_start[]` (src/vision.c:53): the index into `CIRCLE_DATA` of each radius.\n"
            f"pub static CIRCLE_START: [i16; {len(c['circle_start'])}] = [{', '.join(row('circle_start'))}];\n")


# ------------------------------------------------------------------ colours

def color_index(colors, name, where):
    """A C colour name from the TOML (absent: `NO_COLOR`) -> its `include/color.h` index."""
    return pick(colors, name or "no_color", where)


def color_table(name, doc, records, colors):
    rows = "".join(f"    {color_index(colors, r.get('color'), r['src'])},\n" for r in records)
    return f"\n/// {doc} by id, as a C colour index (`include/color.h`).\npub static {name}: &[u8] = &[\n{rows}];\n"


# ------------------------------------------------------------------ symbols

def rs_char(c):
    return "'" + {"\\": "\\\\", "'": "\\'"}.get(c, c) + "'"


def render_symbols(ocs, mcs, maps, altars, colors):
    """C `def_oc_syms[]`, `def_monsyms[]` and `defsyms[]` (src/drawing.c)."""
    out = HEADER + f"\n/// C `NO_COLOR` (include/color.h): the terminal's default colour.\npub const NO_COLOR: u8 = {colors['no_color']};\n"
    out += "\n/// C `def_oc_syms[]` (src/drawing.c) without its placeholder row 0.\npub static OBJECT_CLASS_SYMS: &[ObjectClassSym] = &[\n"
    for o in ocs:
        out += (f"    ObjectClassSym {{ class: ItemClass::{pick(CLASS, o['id'], o['src'])}, symbol: {rs_char(o['symbol'])}, "
                f"rogue_symbol: {rs_char(o['rogue_symbol'])}, name: {rs(o['name'])}, explain: {rs(o['explanation'])} }},\n")
    out += "];\n\n/// C `def_monsyms[]` (src/drawing.c) without its placeholder row 0.\npub static MONSTER_CLASS_SYMS: &[MonsterClassSym] = &[\n"
    for m in mcs:
        out += f"    MonsterClassSym {{ class: {rs(m['id'])}, symbol: {rs_char(m['symbol'])}, explain: {rs(m['explanation'])} }},\n"
    out += "];\n\n/// C `defsyms[]` (src/drawing.c): every `PCHAR` of include/defsym.h; index = C `S_*`.\npub static MAP_SYMS: &[MapSym] = &[\n"
    for p in maps:
        out += (f"    MapSym {{ name: {rs(p['id'])}, symbol: {rs_char(p['symbol'])}, "
                f"rogue_symbol: {rs_char(p.get('rogue_symbol', p['symbol']))}, explain: {rs(p['explanation'])}, "
                f"color: {color_index(colors, p.get('color'), p['src'])} }},\n")
    out += "];\n\n/// C `enum altar_colors` (include/display.h): unaligned, chaotic, neutral, lawful, other.\n"
    out += f"pub const ALTAR_COLORS: [u8; {len(altars)}] = [{', '.join(str(color_index(colors, a['color'], a['src'])) for a in altars)}];\n"
    out += "\n/// C `enum cmap_symbols` (include/defsym.h): the `MAP_SYMS` index of each `S_*`.\n#[allow(non_upper_case_globals)]\npub mod cmap {\n"
    out += "".join(f"    pub const {p['id']}: usize = {i};\n" for i, p in enumerate(maps))
    return out + "}\n"


# ----------------------------------------------------------------- commands

DIRS = {"w": "West", "nw": "NorthWest", "n": "North", "ne": "NorthEast", "e": "East",
        "se": "SouthEast", "s": "South", "sw": "SouthWest", "down": "Down", "up": "Up"}


def rs_byte(k):
    c = chr(k)
    if 0x20 < k < 0x7F:
        return "b'" + {"\\": "\\\\", "'": "\\'"}.get(c, c) + "'"
    return f"0x{k:02x}"


def render_commands(cmds, dirs):
    rows = "".join(
        f"    ExtCommand {{ key: {'Some(' + rs_byte(c['key']) + ')' if 'key' in c else 'None'}, "
        f"name: {rs(c['name'])}, description: {rs(c.get('description', ''))} }},\n" for c in cmds)
    keys = "".join(f"    ('{d['key']}', Direction::{pick(DIRS, d['dir'], d['src'])}),\n"
                   for d in dirs if d["dir"] != "self")
    own = "".join(f"    ('{d['key']}', Direction::None),\n" for d in dirs if d["dir"] == "self")
    return (HEADER + "\n/// C `extcmdlist[]` (src/cmd.c), in C order.\npub static EXT_COMMANDS: &[ExtCommand] = &[\n"
            + rows + "];\n\n/// C `sdir` (src/cmd.c `reset_commands`, number_pad off) in `enum movementdirs` order.\n"
            "pub static DIRECTION_KEYS: &[(char, Direction)] = &[\n" + keys + "];\n\n"
            "/// C `spkeys[NHKF_GETDIR_SELF]` and `[NHKF_GETDIR_SELF2]` (src/cmd.c): the `getdir`\n"
            "/// keys for the hero's own spot.\npub static SELF_DIRECTION_KEYS: &[(char, Direction)] = &[\n" + own + "];\n")


HEADER = ("// GENERATED by scripts/extract/gen_rust.py from data/" + nhv.data_name() + "/*.toml.\n"
          "// Do not edit: change the data or the generator.\n")


ATTACK_TABLES = ["mcf", "mcast_data", "mon_cleric_spells", "mon_wizard_spells", "elementals", "random_insult",
                 "random_malediction", "hallublasts", "flash_types", "destroy_strings", "explosion", "zt", "expl", "worm"]


def render_attack_tables(t):
    """The tables of the monsters' attacks (M5b), named after their C arrays and defines."""
    where = lambda k: t[k][0]["src"]
    out = (HEADER + "use crate::symbols::cmap;\nuse crate::MonsterSpeciesId;\n\n"
           "/// C `struct _mcast_data` (mcastu.c:14): a spell's level and flags (`MCF_*`).\n"
           "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct McastData {\n    /// `level`.\n    pub level: i32,\n"
           "    /// `flags`.\n    pub flags: u32,\n}\n\n")
    for r in t["mcf"]:
        out += f"pub const {r['name']}: u32 = {r['value']:#06x};\n"
    out += "\n"
    for i, r in enumerate(t["mcast_data"]):
        out += f"/// C `MCAST_{r['name']}` ({r['src']}).\npub const MCAST_{r['name']}: usize = {i};\n"
    out += "\n"
    out += slice_of("MCAST_DATA", f"C `mcast_data[]` ({where('mcast_data')}), by `MCAST_*`.", "McastData",
                    [f"McastData {{ level: {r['level']}, flags: {r['flags']} }}" for r in t["mcast_data"]])
    for k, c in (("mon_cleric_spells", "MON_CLERIC_SPELLS"), ("mon_wizard_spells", "MON_WIZARD_SPELLS")):
        out += slice_of(c, f"C `{k}[]` ({where(k)}), in C order, as `MCAST_*`.", "usize",
                        [f"MCAST_{r['spell']}" for r in t[k]])
    out += slice_of("ELEMENTALS", f"C `elementals[4]` ({where('elementals')}).", "MonsterSpeciesId",
                    [f"MonsterSpeciesId::{r['pm']}" for r in t["elementals"]])
    for k in ("random_insult", "random_malediction", "hallublasts", "flash_types"):
        out += slice_of(k.upper(), f"C `{k}[]` ({where(k)}).", "&str", [rs(r["value"]) for r in t[k]])
    out += slice_of("DESTROY_STRINGS", f"C `destroy_strings[][3]` ({where('destroy_strings')}): one item, several, the killer.",
                    "[&str; 3]", ["[" + ", ".join(rs(r[c]) for c in ("one", "plural", "killer")) + "]" for r in t["destroy_strings"]])
    grid = {(r["row"], r["col"]): r["value"] for r in t["explosion"]}
    out += (f"/// C `explosion[3][3]` ({where('explosion')}): columns first, as C has it.\npub static EXPLOSION: [[usize; 3]; 3] = [\n"
            + "".join("    [" + ", ".join(f"cmap::{grid[i, j]}" for j in range(3)) + "],\n" for i in range(3)) + "];\n\n")
    for k in ("zt", "expl", "worm"):
        for r in t[k]:
            out += f"/// C `{r['name']}` ({r['src']}).\npub const {r['name']}: i32 = {r['value']};\n"
        out += "\n"
    return out.rstrip("\n") + "\n"


def render_wizard_tables(t):
    """The tables of wizard.c: `wizapp[]`, the forms the Wizard's clone seems to be."""
    out = HEADER + "use crate::MonsterSpeciesId;\n\n"
    out += slice_of("WIZAPP", f"C `wizapp[]` ({t['wizapp'][0]['src']}), in C order.", "MonsterSpeciesId",
                    [f"MonsterSpeciesId::{r['pm']}" for r in t["wizapp"]])
    return out.rstrip("\n") + "\n"


def render_mplayer_tables(t):
    """The tables of mplayer.c: `developers[]`, the names of the rival adventurers."""
    out = HEADER + "\n"
    out += slice_of("DEVELOPERS", f"C `developers[]` ({t['developers'][0]['src']}), in C order, its last \"\" included.",
                    "&str", [rs(r["value"]) for r in t["developers"]])
    return out.rstrip("\n") + "\n"


def render_engrave_tables(t):
    """The tables of engrave.c: `rubouts[]`, what a worn character turns into."""
    out = HEADER + "\n"
    out += slice_of("RUBOUTS", f"C `rubouts[]` ({t['rubouts'][0]['src']}), in C order: a character and what it may turn into.",
                    "(char, &str)", [f"({rs_char(r['from'])}, {rs(r['to'])})" for r in t["rubouts"]])
    return out.rstrip("\n") + "\n"


def render_epitaphs(t):
    """The file C's `get_rnd_text(EPITAPHFILE)` seeks in (engrave.c make_grave)."""
    out = HEADER + "\n"
    size = sum(len(r["value"].encode()) + 1 for r in t["epitaphs"])
    out += f"/// The bytes C draws `rn2` over: every line with its newline.\npub const FILECHUNKSIZE: u32 = {size};\n\n"
    out += slice_of("EPITAPHS", "The lines of the file, in its order, padded as makedefs pads them; the first is makedefs' default.",
                    "&str", [rs(r["value"]) for r in t["epitaphs"]])
    return out.rstrip("\n") + "\n"


def render_rumors(t):
    """The files C's `getrumor` and `get_rnd_text(ENGRAVEFILE)` seek in."""
    out = HEADER + "\n"
    for k, what in (("true_rumors", "The true rumors"), ("false_rumors", "The false rumors"),
                    ("engravings", "The random engravings, makedefs' default first")):
        size = sum(len(r["value"].encode()) + 1 for r in t[k])
        out += f"/// The bytes of [`{k.upper()}`]: every line with its newline.\npub const {k.upper()}_SIZE: u32 = {size};\n\n"
        out += slice_of(k.upper(), f"{what}, in the order of the file, padded as makedefs pads them.",
                        "&str", [rs(r["value"]) for r in t[k]])
    return out.rstrip("\n") + "\n"


def render_shop_tables(t):
    """The shopkeepers' names and the level's sound texts, each array as C has it (prefix characters kept)."""
    out = HEADER + "\n"
    for name in t:
        out += slice_of(name.upper(), f"C `{name}[]` ({t[name][0]['src']}), in C order.", "&str", [rs(r["value"]) for r in t[name]])
    return out.rstrip("\n") + "\n"


GRAMMAR_TABLES = ["special_subjs", "one_off", "as_is", "already_plural", "ch_k", "no_men", "no_man", "compounds",
                  "sir_terry_novels", "candy_wrappers", "tintxts", "names", "disco_orders_descr", "capital_mons",
                  "shirt_msgs", "hawaiian_motifs", "apron_msgs"]
OBJECT_TABLES = ["japanese_items", "wrp", "wrpsym", "o_ranges", "spellings", "shuffle_classes", "shuffle_types",
                 "uniq_objs", "def_inv_order", "dknowns", "grownups", "alt_names", "materialnm"]
MONSTER_TABLES = ["nasties", "rwep", "pwep", "arwep", "hwep", "mimic_syms", "furnsyms", "ghostnames", "shtype", "quick_mimic"]
COLORS = {}  # set by main(): C colour name -> index


def main():
    colors = {c["id"]: c["index"] for c in load("colors.toml", "color")}
    COLORS.update(colors)
    objs = load("objects.toml", "object")
    arts = load("artifacts.toml", "artifact")
    grammar = {t: load("grammar.toml", t) for t in GRAMMAR_TABLES}
    tables = {t: load("object_tables.toml", t) for t in OBJECT_TABLES}
    skills = load("skills.toml", "skill")
    levels = load("skills.toml", "skill_level")
    files = {
        "artifacts.rs": render_artifacts(load("artifacts.toml", "artifact")),
        "monsters.rs": render_monsters(load("monsters.toml", "monster"), colors),
        "commands.rs": render_commands(load("commands.toml", "command"), load("directions.toml", "direction")),
        "roles.rs": render_roles(load("roles.toml", "role"), load("races.toml", "race")),
        "role_ids.rs": render_role_ids(load("roles.toml", "role"), load("races.toml", "race")),
        "pantheons.rs": render_pantheons(load("roles.toml", "role")),
        CORE_OUT / "quest_table.rs": render_quest_table(load("roles.toml", "role"), arts, load("monsters.toml", "monster")),
        "items.rs": render_items(load("objects.toml", "object"), load("artifacts.toml", "artifact"), colors,
                                 {s["id"]: v for s, v in zip(skills, skill_variants(skills).values())})
        + render_class_probs(load("class_probs.toml", "class_probs")),
        "objclass.rs": render_objclass(objs, arts),
        TYPES_OUT / "mresist.rs": render_mresist(load("monster_flags.toml", "flag")),
        "mflags.rs": render_mflags(load("monster_flags.toml", "flag"), load("monsters.toml", "monster")),
        "monster_tables.rs": render_monster_tables({k: load("monster_tables.toml", k) for k in MONSTER_TABLES}, objs, None),
        "attack_tables.rs": render_attack_tables({k: load("attack_tables.toml", k) for k in ATTACK_TABLES}),
        "mplayer_tables.rs": render_mplayer_tables({"developers": load("mplayer_tables.toml", "developers")}),
        "engrave_tables.rs": render_engrave_tables({"rubouts": load("engrave_tables.toml", "rubouts")}),
        "wizard_tables.rs": render_wizard_tables({"wizapp": load("wizard_tables.toml", "wizapp")}),
        "shop_tables.rs": render_shop_tables(tomllib.loads((DATA / "shop_tables.toml").read_text())),
        "epitaphs.rs": render_epitaphs({"epitaphs": load("epitaphs.toml", "epitaphs")}),
        "rumors.rs": render_rumors({k: load("rumors.toml", k) for k in ("true_rumors", "false_rumors", "engravings")}),
        TYPES_OUT / "circles.rs": render_circles({k: load("circles.toml", k) for k in ("circle_data", "circle_start")}),
        "object_tables.rs": render_object_tables(tables, objs),
        TYPES_OUT / "grammar.rs": render_grammar(grammar),
        "symbols.rs": render_symbols(load("object_classes.toml", "object_class"),
                                     load("monster_classes.toml", "monster_class"),
                                     load("map_symbols.toml", "map_symbol"),
                                     load("map_symbols.toml", "altar_color"), colors),
        "props.rs": render_props(load("properties.toml", "property"), load("properties.toml", "mask")),
        "u_init.rs": render_u_init(load("kits.toml", "kit"), load("kits.toml", "kit_choice"),
                                   load("kits.toml", "inv_sub"), load("kits.toml", "kit_macro"),
                                   load("skills.toml", "role_skills"), skills, levels),
        TYPES_OUT / "skills.rs": render_skills(skills, levels, load("skills.toml", "skill_alias")),
    }
    stale = []
    for name, text in files.items():
        p = OUT / name  # an absolute key (TYPES_OUT / ...) stays as it is
        if "--check" in sys.argv:
            if not p.exists() or p.read_text() != text:
                stale.append(name)
        else:
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text)
    if stale:
        die("stale: " + ", ".join(map(str, stale)) + " (run scripts/extract/gen_rust.py)")
    print("generated:", ", ".join(Path(n).name for n in files))


if __name__ == "__main__":
    main()
