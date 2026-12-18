//! M5a X3: every predicate of `nethacked_data::mondata` equals what C's own
//! macro answered for each of the 383 species (`tests/oracle/mondata/mondata.tsv`,
//! recorded by `scripts/oracle/record.py mondata`).

use nethacked_data::mondata;
use nethacked_data::ruleset::{MonsterDef, Ruleset};
use nethacked_data::MonsterSpeciesId;

/// A predicate's answer as a number: `true` is 1.
trait Raw {
    fn raw(self) -> i64;
    /// Whether C's value is a count (`eyecount`, `emits_light`) and not a test.
    const COUNT: bool;
}

impl Raw for bool {
    fn raw(self) -> i64 {
        self as i64
    }
    const COUNT: bool = false;
}

impl Raw for i32 {
    fn raw(self) -> i64 {
        self as i64
    }
    const COUNT: bool = true;
}

/// The answer of a predicate and whether it is a count.
fn answer<R: Raw>(v: R) -> (i64, bool) {
    (v.raw(), R::COUNT)
}

macro_rules! predicates {
    ($($p:ident),* $(,)?) => {
        /// The predicate `name` of `mondata` on `m`; `None` for a name it does not have.
        fn ask(name: &str, m: &MonsterDef) -> Option<(i64, bool)> {
            match name {
                $(stringify!($p) => Some(answer(mondata::$p(m))),)*
                _ => None,
            }
        }
    };
}

predicates!(
    verysmall,
    bigmonst,
    immune_poisongas,
    is_flyer,
    is_floater,
    is_clinger,
    is_swimmer,
    breathless,
    amphibious,
    cant_drown,
    passes_walls,
    amorphous,
    noncorporeal,
    tunnels,
    needspick,
    hides_under,
    is_hider,
    ceiling_hider,
    haseyes,
    eyecount,
    nohands,
    nolimbs,
    notake,
    has_head,
    is_whirly,
    flaming,
    is_silent,
    unsolid,
    mindless,
    humanoid,
    is_animal,
    slithy,
    is_wooden,
    thick_skinned,
    hug_throttles,
    digests,
    enfolds,
    slimeproof,
    lays_eggs,
    eggs_in_water,
    regenerates,
    perceives,
    can_teleport,
    control_teleport,
    telepathic,
    is_armed,
    acidic,
    poisonous,
    carnivorous,
    herbivorous,
    metallivorous,
    polyok,
    is_shapeshifter,
    is_undead,
    is_were,
    is_elf,
    is_dwarf,
    is_gnome,
    is_orc,
    is_human,
    is_bat,
    is_bird,
    is_giant,
    is_golem,
    is_domestic,
    is_demon,
    is_mercenary,
    is_male,
    is_female,
    is_neuter,
    is_wanderer,
    always_hostile,
    always_peaceful,
    extra_nasty,
    strongmonst,
    can_breathe,
    cantwield,
    could_twoweap,
    throws_rocks,
    type_is_pname,
    is_lord,
    is_prince,
    is_ndemon,
    is_dlord,
    is_dprince,
    is_minion,
    likes_gold,
    likes_gems,
    likes_objs,
    likes_magic,
    webmaker,
    is_unicorn,
    is_longworm,
    is_covetous,
    infravision,
    infravisible,
    is_displacer,
    is_mplayer,
    is_watch,
    is_rider,
    is_placeholder,
    is_reviver,
    unique_corpstat,
    emits_light,
    likes_lava,
    pm_invisible,
    likes_fire,
    touch_petrifies,
    flesh_petrifies,
    passes_rocks,
    is_mind_flayer,
    is_vampire,
    hates_light,
    weirdnonliving,
    nonliving,
    completelyburns,
    completelyrots,
    completelyrusts,
    vegan,
    vegetarian,
    corpse_eater
);

#[test]
fn every_predicate_of_x0_equals_the_c_macro_for_all_species() {
    let text = include_str!("../../../tests/oracle/mondata/mondata.tsv");
    let mut rows = text.lines();
    let header: Vec<&str> = rows.next().expect("a header").split('\t').collect();
    assert_eq!(&header[..2], ["species", "name"]);
    let rules = Ruleset::vanilla();
    let (mut checked, mut wrong) = (0, Vec::new());
    for row in rows {
        let cells: Vec<&str> = row.split('\t').collect();
        assert_eq!(cells.len(), header.len(), "{row}");
        let species: u16 = cells[0].parse().expect("a species number");
        let def = rules
            .monster_by_id(MonsterSpeciesId(species))
            .expect("a species of the ruleset");
        for (name, cell) in header.iter().zip(&cells).skip(2) {
            let c: i64 = cell.parse().expect("a number");
            let (rust, count) =
                ask(name, def).unwrap_or_else(|| panic!("mondata::{name} does not exist"));
            let c = if count { c } else { (c != 0) as i64 };
            if rust != c {
                wrong.push(format!(
                    "{} (species {species}): {name}: C {c}, Rust {rust}",
                    cells[1]
                ));
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 383 * (header.len() - 2));
    assert!(
        wrong.is_empty(),
        "{} predicates differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn the_table_names_every_predicate_of_mondata() {
    // the header of the table is the list of predicates C was asked about; the predicates of
    // mondata.rs are its `pub fn`s: the two sets must be the same, both ways
    let text = include_str!("../../../tests/oracle/mondata/mondata.tsv");
    let header: std::collections::BTreeSet<&str> = text
        .lines()
        .next()
        .expect("a header")
        .split('\t')
        .skip(2)
        .collect();
    let source = include_str!("../src/mondata.rs");
    let functions: std::collections::BTreeSet<&str> = source
        .lines()
        .filter_map(|l| l.strip_prefix("pub fn "))
        .filter_map(|l| l.split('(').next())
        .collect();
    let missing_in_rust: Vec<_> = header.difference(&functions).collect();
    let missing_in_table: Vec<_> = functions.difference(&header).collect();
    assert!(
        missing_in_rust.is_empty() && missing_in_table.is_empty(),
        "in the table, not in mondata.rs: {missing_in_rust:?}; in mondata.rs, not in the table: {missing_in_table:?}"
    );
    assert_eq!(header.len(), 121);
}
