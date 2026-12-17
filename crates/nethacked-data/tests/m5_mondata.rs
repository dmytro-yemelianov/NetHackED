//! M5a X0: the species data C keeps in `mons[]`, the macros of `mondata.h`, and C's monster tables.

use nethacked_data::monster_tables::{ShopClass, ShopItem, ARWEP, HWEP, PWEP, RWEP, SHTYPES};
use nethacked_data::ruleset::{MonsterDef, Ruleset};
use nethacked_data::{mflags, mondata, ItemKindId as K, MResist, MonsterSpeciesId as Pm, BESTIARY};
use nethacked_types::{ItemClass, CIRCLE_DATA, CIRCLE_START};

fn def(id: Pm) -> MonsterDef {
    Ruleset::vanilla()
        .monster_by_id(id)
        .expect("species")
        .clone()
}

#[test]
fn magic_resistance_is_c_mr() {
    // C monsters.h LVL(): titan 70, rock mole 20, grid bug 0.
    assert_eq!(def(Pm::TITAN).mr, 70);
    assert_eq!(def(Pm::ROCK_MOLE).mr, 20);
    assert_eq!(def(Pm::GRID_BUG).mr, 0);
}

#[test]
fn grid_bug_resists_shock_and_poison_only() {
    let bug = def(Pm::GRID_BUG);
    assert_eq!(bug.resists, MResist(MResist::ELEC.0 | MResist::POISON.0));
    assert!(bug.resists.intersects(MResist::ELEC));
    assert!(bug.resists.intersects(MResist::POISON));
    assert!(!bug.resists.intersects(MResist::FIRE));
    assert_eq!(bug.conveys, MResist::default());
}

#[test]
fn hands_and_picks() {
    assert!(mondata::nohands(&def(Pm::JACKAL)));
    assert!(!mondata::nohands(&def(Pm::HILL_ORC)));
    // a dwarf digs with a pick, a rock mole with its own claws
    let (dwarf, mole) = (def(Pm::DWARF), def(Pm::ROCK_MOLE));
    assert!(mondata::tunnels(&dwarf) && mondata::needspick(&dwarf));
    assert!(mondata::tunnels(&mole) && !mondata::needspick(&mole));
}

#[test]
fn predicates_that_read_more_than_a_flag() {
    assert_eq!(mondata::eyecount(&def(Pm::FLOATING_EYE)), 1);
    assert_eq!(mondata::eyecount(&def(Pm::JACKAL)), 2);
    assert!(mondata::digests(&def(Pm::PURPLE_WORM)));
    assert!(mondata::enfolds(&def(Pm::TRAPPER)));
    assert!(mondata::is_mplayer(&def(Pm::ARCHEOLOGIST)));
    assert!(!mondata::is_mplayer(&def(Pm::JACKAL)));
    assert!(mondata::is_rider(&def(Pm::DEATH)));
    assert!(mondata::unique_corpstat(&def(Pm::MEDUSA)));
    assert!(mondata::bigmonst(&def(Pm::TITAN)) && mondata::verysmall(&def(Pm::GRID_BUG)));
    assert!(mondata::is_floater(&def(Pm::FLOATING_EYE)));
    assert_eq!(mondata::emits_light(&def(Pm::YELLOW_LIGHT)), 1);
    assert_eq!(mondata::emits_light(&def(Pm::JACKAL)), 0);
    assert!(mondata::could_twoweap(&def(Pm::MARILITH)));
    assert!(!mondata::could_twoweap(&def(Pm::JACKAL)));
}

#[test]
fn words_follow_the_text_flags() {
    for arch in BESTIARY {
        let def = def(arch.id);
        // C's words of `mons[]`, extracted apart from the text
        let bits = mflags::SPECIES_BITS[arch.id.index()];
        let (f1, f2, f3) = (bits.flags1, bits.flags2, bits.flags3);
        assert_eq!(
            (def.flags1.0, def.flags2.0, def.flags3.0),
            (f1, f2, f3),
            "{}",
            def.name
        );
    }
    // a pack gives the text; `set_flags` derives the words from it
    let mut jackal = def(Pm::JACKAL);
    let words = (jackal.flags1.0, jackal.flags2.0, jackal.flags3.0);
    (jackal.flags1.0, jackal.flags2.0, jackal.flags3.0) = (0, 0, 0);
    jackal.set_flags(jackal.flags.clone());
    assert_eq!((jackal.flags1.0, jackal.flags2.0, jackal.flags3.0), words);
    jackal.set_flags(vec!["fly".into(), "nasty".into(), "no such flag".into()]);
    assert_eq!(jackal.flags1.0, mflags::M1_FLY);
    assert_eq!(jackal.flags2.0, mflags::M2_NASTY);
}

#[test]
fn the_text_of_a_definition_survives_json() {
    let jackal = def(Pm::JACKAL);
    let mut again: MonsterDef =
        serde_json::from_value(serde_json::to_value(&jackal).unwrap()).unwrap();
    again.sync_flag_words(); // the words are not serialized
    assert_eq!(again, jackal);
    // an old definition has none of the new fields
    let mut old = serde_json::to_value(&jackal).unwrap();
    for key in [
        "mr", "resists", "conveys", "color", "flags1", "flags2", "flags3",
    ] {
        old.as_object_mut().unwrap().remove(key);
    }
    let old: MonsterDef = serde_json::from_value(old).unwrap();
    assert_eq!(
        (old.mr, old.flags1.0, old.color),
        (0, 0, nethacked_data::NO_COLOR)
    );
}

#[test]
fn weapon_tables_are_c_order() {
    // C weapon.c hwep[]: a cockatrice corpse first, a worm tooth last
    assert_eq!(HWEP.first(), Some(&K::CORPSE));
    assert_eq!(HWEP.last(), Some(&K::WORM_TOOTH));
    assert_eq!(RWEP.first(), Some(&K::DWARVISH_SPEAR));
    assert_eq!(RWEP.last(), Some(&K::CREAM_PIE));
    assert_eq!(
        (PWEP.first(), PWEP.last()),
        (Some(&K::HALBERD), Some(&K::LANCE))
    );
    // AKLYS_LIM = BOLT_LIM / 2, squared
    assert_eq!(ARWEP.len(), 1);
    assert_eq!(
        (ARWEP[0].otyp, ARWEP[0].range, ARWEP[0].tethered),
        (K::AKLYS, 16, true)
    );
}

#[test]
fn shop_types_are_c_order() {
    let general = &SHTYPES[0];
    assert_eq!((general.name, general.annotation), ("general store", None));
    assert_eq!((general.class, general.share), (ShopClass::Random, 42));
    assert_eq!(general.goods, &[(100, ShopItem::Class(ShopClass::Random))]);
    assert_eq!(SHTYPES.iter().map(|s| s.share).sum::<u32>(), 100);
    let food = SHTYPES
        .iter()
        .find(|s| s.name == "health food store")
        .unwrap();
    assert_eq!(food.goods[0], (70, ShopItem::Class(ShopClass::Vegetarian)));
    assert_eq!(food.goods[1], (20, ShopItem::Object(K::POT_FRUIT_JUICE)));
    assert_eq!(SHTYPES.last().unwrap().name, "lighting store");
    assert_eq!(
        SHTYPES.last().unwrap().class,
        ShopClass::Class(ItemClass::Tool)
    );
}

#[test]
fn mimic_tables_are_c_order() {
    use nethacked_data::monster_tables::{MimicSym, FURNSYMS, GHOSTNAMES, MIMIC_SYMS};
    assert_eq!(MIMIC_SYMS.len(), 17);
    assert_eq!(MIMIC_SYMS[0], MimicSym::Furniture);
    assert_eq!(MIMIC_SYMS[2], MimicSym::Class(ItemClass::Ring));
    assert_eq!(MIMIC_SYMS[16], MimicSym::MimicDef);
    assert_eq!(FURNSYMS.len(), 8);
    assert_eq!(FURNSYMS[0], nethacked_data::symbols::cmap::S_upstair);
    assert_eq!(FURNSYMS[7], nethacked_data::symbols::cmap::S_sink);
    assert_eq!(
        (GHOSTNAMES.len(), GHOSTNAMES[0], GHOSTNAMES[33]),
        (34, "Adri", "Murphy")
    );
}

#[test]
fn circles_of_sight_are_c_tables() {
    // the circle of radius 1 is 1, 1 (vision.c: `/* 1*/ 1, 1,`)
    let start = CIRCLE_START[1] as usize;
    assert_eq!(&CIRCLE_DATA[start..start + 2], &[1, 1]);
    assert_eq!(CIRCLE_START.len(), 16);
    // MAX_RADIUS + 1 ends the table
    assert_eq!(*CIRCLE_DATA.last().unwrap(), 16);
}

#[test]
fn sounds_are_c_ms() {
    // C monsters.h: jackal MS_BARK, shrieker MS_SHRIEK, lichen MS_SILENT, kitten MS_MEW.
    use nethacked_data::MonsterSound as Ms;
    assert_eq!(def(Pm::JACKAL).msound, Ms::Bark);
    assert_eq!(def(Pm::SHRIEKER).msound, Ms::Shriek);
    assert_eq!(def(Pm::KITTEN).msound, Ms::Mew);
    assert!(mondata::is_silent(&def(Pm::LICHEN)));
    assert!(!mondata::is_silent(&def(Pm::JACKAL)));
    assert!(Ms::Trumpet.is_animal_noise() && !Ms::Shriek.is_animal_noise());
}

#[test]
fn a_pet_that_ate_a_mimic_has_c_shapes() {
    use nethacked_data::monster_tables::{QuickMimicPet as Pet, QuickMimicShape as Shape, QM};
    use nethacked_data::symbols::cmap;
    // C dogmove.c qm[]: nine rows, two of them for a housecat, the last for any pet
    assert_eq!(QM.len(), 9);
    assert_eq!(
        QM[0],
        (Pet::Species(Pm::LITTLE_DOG), Shape::Monster(Pm::KITTEN))
    );
    assert_eq!(QM[7], (Pet::Class('d'), Shape::Furniture(cmap::S_sink)));
    assert_eq!(QM[8], (Pet::Any, Shape::Object(K::TRIPE_RATION)));
}

#[test]
fn flag_words_are_compared() {
    // GR4-4: FlagWord's equality used to be `true` always
    let jackal = def(Pm::JACKAL);
    let titan = def(Pm::TITAN);
    assert_ne!(jackal.flags1, titan.flags1);
    let mut stale: MonsterDef =
        serde_json::from_value(serde_json::to_value(&jackal).unwrap()).unwrap();
    // the words are not serialized: until they are derived again, the copy answers wrongly
    assert_ne!(stale, jackal);
    assert!(mondata::nohands(&jackal) && !mondata::nohands(&stale));
    stale.sync_flag_words();
    assert_eq!(stale, jackal);
}

#[test]
fn nasties_are_c_order() {
    // wizard.c nasties[]: 20 neutral, then 14 chaotic, then 10 lawful, in C's order
    use nethacked_data::monster_tables::NASTIES;
    use nethacked_data::MonsterSpeciesId as M;
    assert_eq!(NASTIES.len(), 44);
    assert_eq!(
        (NASTIES[0], NASTIES[19]),
        (M::COCKATRICE, M::GENETIC_ENGINEER)
    );
    assert_eq!((NASTIES[20], NASTIES[22]), (M::BLACK_DRAGON, M::ARCH_LICH));
    assert_eq!((NASTIES[33], NASTIES[34]), (M::GREMLIN, M::SILVER_DRAGON));
    assert_eq!(NASTIES[43], M::BARBED_DEVIL);
}
