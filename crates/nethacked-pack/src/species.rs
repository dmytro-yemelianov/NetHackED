//! The facts of a species that C keeps in one word, and the pack fields that name them.
//!
//! The flag words (`flags` text, from which `mflags1..3` come) and `resists` are what the engine
//! reads. A pack may also write the booleans of a definition (`always_hostile`, `mindless`, ...) and
//! `intrinsics`: [`reconcile`] makes them end up in the words, and the other way round, so that one
//! definition gives one answer. If the pack writes two fields that say different things, it is an
//! error that names both.

use nethacked_data::ruleset::MonsterDef;
use nethacked_data::RaceId;
use nethacked_types::{Intrinsics, MResist};

use crate::format::MonsterPatch;
use crate::{Diagnostic, PackError};

/// The `MR_*` and `MR2_*` bits of C (`include/monflag.h`) by the lowercase names a pack uses.
pub const RESIST_NAMES: &[(&str, MResist)] = &[
    ("fire", MResist::FIRE),
    ("cold", MResist::COLD),
    ("sleep", MResist::SLEEP),
    ("disint", MResist::DISINT),
    ("elec", MResist::ELEC),
    ("poison", MResist::POISON),
    ("acid", MResist::ACID),
    ("stone", MResist::STONE),
    ("see_invis", MResist::SEE_INVIS),
    ("levitate", MResist::LEVITATE),
    ("waterwalk", MResist::WATERWALK),
    ("magbreath", MResist::MAGBREATH),
    ("displaced", MResist::DISPLACED),
    ("strength", MResist::STRENGTH),
    ("fumbling", MResist::FUMBLING),
];

/// The colours of C (`include/color.h`, the names of `data/nethack-5.0/colors.toml`) by index.
pub const COLOR_NAMES: &[&str] = &[
    "black",
    "red",
    "green",
    "brown",
    "blue",
    "magenta",
    "cyan",
    "gray",
    "no_color",
    "orange",
    "bright_green",
    "yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "white",
];

/// The names of the bits of `bits`, in the order of [`RESIST_NAMES`].
pub fn resist_names(bits: MResist) -> Vec<String> {
    RESIST_NAMES
        .iter()
        .filter(|(_, bit)| bits.intersects(*bit))
        .map(|(name, _)| (*name).to_string())
        .collect()
}

/// The bits of a list of names; the error is the first name that is no resistance.
pub fn resist_from_names(names: &[String]) -> Result<MResist, String> {
    let mut bits = 0;
    for name in names {
        match RESIST_NAMES.iter().find(|(n, _)| n == name) {
            Some((_, bit)) => bits |= bit.0,
            None => return Err(name.clone()),
        }
    }
    Ok(MResist(bits))
}

/// The name of a C colour index.
pub fn color_name(index: u8) -> &'static str {
    COLOR_NAMES
        .get(index as usize)
        .copied()
        .unwrap_or("no_color")
}

/// The C colour index of a name.
pub fn color_from_name(name: &str) -> Option<u8> {
    COLOR_NAMES.iter().position(|n| *n == name).map(|i| i as u8)
}

const RACE_FLAGS: [(&str, RaceId); 5] = [
    ("human", RaceId::Human),
    ("elf", RaceId::Elf),
    ("dwarf", RaceId::Dwarf),
    ("gnome", RaceId::Gnome),
    ("orc", RaceId::Orc),
];

/// The intrinsics that have a bit in `resists`.
fn intrinsic_bits(i: &Intrinsics) -> [(&'static str, bool, MResist); 8] {
    [
        ("fire_resistance", i.fire_resistance, MResist::FIRE),
        ("cold_resistance", i.cold_resistance, MResist::COLD),
        ("shock_resistance", i.shock_resistance, MResist::ELEC),
        ("sleep_resistance", i.sleep_resistance, MResist::SLEEP),
        ("poison_resistance", i.poison_resistance, MResist::POISON),
        ("acid_resistance", i.acid_resistance, MResist::ACID),
        (
            "disintegration_resistance",
            i.disintegration_resistance,
            MResist::DISINT,
        ),
        ("levitation", i.levitation, MResist::LEVITATE),
    ]
}

fn conflict(species: &str, a: &str, b: &str, what: &str) -> PackError {
    PackError::Resolve(Diagnostic {
        file: "monsters.toml".into(),
        entry: species.to_string(),
        field: Some(format!("{a} and {b}")),
        message: format!("{species}: the fields `{a}` and `{b}` contradict each other: {what}"),
    })
}

fn has(list: &[String], name: &str) -> bool {
    list.iter().any(|f| f == name)
}

fn set(list: &mut Vec<String>, name: &str, on: bool) {
    // the order of the others is kept: the text is part of the hash of a pack
    if on && !has(list, name) {
        list.push(name.to_string());
    } else if !on {
        list.retain(|f| f != name);
    }
}

/// One boolean of a definition and the text flag that holds it.
struct Mapped {
    field: &'static str,
    given: Option<bool>,
    flag: &'static str,
}

/// Brings one text list (`flags` or `gen_flags`) and the booleans that name its entries together.
fn reconcile_list(
    species: &str,
    list_field: &str,
    list: &mut Vec<String>,
    list_given: bool,
    mapped: &[Mapped],
) -> Result<Vec<bool>, PackError> {
    let mut result = Vec::new();
    for m in mapped {
        let on = has(list, m.flag);
        match m.given {
            Some(b) => {
                if list_given && b != on {
                    return Err(conflict(
                        species,
                        list_field,
                        m.field,
                        &format!(
                            "`{list_field}` {} `{}` but `{} = {b}`",
                            if on { "has" } else { "lacks" },
                            m.flag,
                            m.field
                        ),
                    ));
                }
                set(list, m.flag, b);
                result.push(b);
            }
            None => result.push(on),
        }
    }
    Ok(result)
}

/// After a monster patch (or the build of a new species) has written its fields into `def`: make
/// the flag words, `resists` and the booleans of the definition one answer.
pub fn reconcile(def: &mut MonsterDef, patch: &MonsterPatch) -> Result<(), PackError> {
    reconcile_flags(def, patch)?;
    reconcile_unique(def, patch)?;
    reconcile_facts(def, patch)?;
    reconcile_resists(def, patch)
}

/// The M1/M2 flags, the booleans that name them and the race (`m2_race`).
fn reconcile_flags(def: &mut MonsterDef, patch: &MonsterPatch) -> Result<(), PackError> {
    let species = &patch.name;
    let mut flags = def.flags.clone();
    let flags_given = patch.flags.is_some();
    let mapped = [
        Mapped {
            field: "mindless",
            given: patch.mindless,
            flag: "mindless",
        },
        Mapped {
            field: "always_hostile",
            given: patch.always_hostile,
            flag: "hostile",
        },
        Mapped {
            field: "peaceful_by_default",
            given: patch.peaceful_by_default,
            flag: "peaceful",
        },
        Mapped {
            field: "is_human",
            given: patch.is_human,
            flag: "human",
        },
        Mapped {
            field: "intrinsics.see_invisible",
            given: patch.intrinsics.map(|i| i.see_invisible),
            flag: "see_invis",
        },
    ];
    let got = reconcile_list(species, "flags", &mut flags, flags_given, &mapped)?;
    def.mindless = got[0];
    def.always_hostile = got[1];
    def.peaceful_by_default = got[2];
    def.is_human = got[3];
    def.intrinsics.see_invisible = got[4];
    reconcile_race(def, patch, &mut flags)?;
    def.set_flags(flags);
    Ok(())
}

/// `m2_race` and the race flags (`is_human` writes the flag `human` too).
fn reconcile_race(
    def: &mut MonsterDef,
    patch: &MonsterPatch,
    flags: &mut Vec<String>,
) -> Result<(), PackError> {
    let species = &patch.name;
    let flags_given = patch.flags.is_some();
    match patch.m2_race {
        Some(race) => {
            for (name, r) in RACE_FLAGS {
                let on = Some(r) == race;
                // `is_human` and `m2_race` both write the flag `human`
                if name == "human" && patch.is_human.is_some_and(|h| h != on) {
                    return Err(conflict(
                        species,
                        "is_human",
                        "m2_race",
                        &format!("`is_human = {}` but `m2_race` says {race:?}", !on),
                    ));
                }
                if flags_given && has(patch.flags.as_deref().unwrap_or(&[]), name) != on {
                    return Err(conflict(
                        species,
                        "flags",
                        "m2_race",
                        &format!("`{name}` is not what `m2_race` says ({race:?})"),
                    ));
                }
                set(flags, name, on);
            }
            def.m2_race = race;
            def.is_human = has(flags, "human");
        }
        None => {
            def.m2_race = RACE_FLAGS
                .iter()
                .find(|(name, _)| has(flags, name))
                .map(|(_, r)| *r);
        }
    }
    Ok(())
}

/// The G flag `uniq` and `is_unique`.
fn reconcile_unique(def: &mut MonsterDef, patch: &MonsterPatch) -> Result<(), PackError> {
    let mut gen = def.gen_flags.clone();
    let mapped = [Mapped {
        field: "is_unique",
        given: patch.is_unique,
        flag: "uniq",
    }];
    let got = reconcile_list(
        &patch.name,
        "gen_flags",
        &mut gen,
        patch.gen_flags.is_some(),
        &mapped,
    )?;
    def.is_unique = got[0];
    def.gen_flags = gen;
    Ok(())
}

fn bad_name(species: &str, field: &str, bad: &str, what: &str) -> PackError {
    PackError::Resolve(Diagnostic {
        file: "monsters.toml".into(),
        entry: species.to_string(),
        field: Some(field.into()),
        message: format!("{species}: `{bad}` is no {what} of C"),
    })
}

fn parse_resists(species: &str, field: &str, names: &[String]) -> Result<MResist, PackError> {
    resist_from_names(names)
        .map_err(|bad| bad_name(species, field, &bad, "resistance (MR_*, MR2_*)"))
}

/// The new facts, in words: `mr`, `conveys`, `color`.
fn reconcile_facts(def: &mut MonsterDef, patch: &MonsterPatch) -> Result<(), PackError> {
    if let Some(v) = patch.mr {
        def.mr = v;
    }
    if let Some(names) = &patch.conveys {
        def.conveys = parse_resists(&patch.name, "conveys", names)?;
    }
    if let Some(name) = &patch.color {
        def.color = color_from_name(name)
            .ok_or_else(|| bad_name(&patch.name, "color", name, "colour (CLR_*)"))?;
    }
    Ok(())
}

/// `resists` and `intrinsics`: the bits are the truth, the intrinsics follow.
fn reconcile_resists(def: &mut MonsterDef, patch: &MonsterPatch) -> Result<(), PackError> {
    let species = &patch.name;
    let given = match &patch.resists {
        Some(names) => Some(parse_resists(species, "resists", names)?),
        None => None,
    };
    let mut bits = given.unwrap_or(def.resists);
    if let Some(i) = patch.intrinsics {
        for (field, on, bit) in intrinsic_bits(&i) {
            if given.is_some_and(|g| g.intersects(bit) != on) {
                return Err(conflict(
                    species,
                    "intrinsics",
                    "resists",
                    &format!(
                        "`intrinsics.{field} = {on}` but `resists` {} it",
                        if on { "lacks" } else { "has" }
                    ),
                ));
            }
            bits = MResist(if on { bits.0 | bit.0 } else { bits.0 & !bit.0 });
        }
    }
    def.resists = bits;
    let i = &mut def.intrinsics;
    i.fire_resistance = bits.intersects(MResist::FIRE);
    i.cold_resistance = bits.intersects(MResist::COLD);
    i.shock_resistance = bits.intersects(MResist::ELEC);
    i.sleep_resistance = bits.intersects(MResist::SLEEP);
    i.poison_resistance = bits.intersects(MResist::POISON);
    i.acid_resistance = bits.intersects(MResist::ACID);
    i.disintegration_resistance = bits.intersects(MResist::DISINT);
    i.levitation = bits.intersects(MResist::LEVITATE);
    Ok(())
}
