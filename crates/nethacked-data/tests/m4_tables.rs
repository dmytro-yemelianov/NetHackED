//! M4's generated C tables (card X0): the `objects[]` rows by `ObjIdx`, the
//! word lists of naming and grammar, and the o_init tables.
use std::collections::HashSet;

use nethacked_data::object_tables::{SHUFFLE_CLASSES, SHUFFLE_TYPES, SPELLINGS};
use nethacked_data::{objclass, objclass_of, ItemKindId, ObjIdx};
use nethacked_types::generated::grammar::{AS_IS, CAPITAL_MONS, ONE_OFF};

#[test]
fn objclass_rows_are_the_463_c_objects() {
    // include/objects.h: 463 objects; 324 have a description, 139 have none.
    assert_eq!(ObjIdx::COUNT, 463);
    let rows: Vec<_> = ObjIdx::all().map(objclass).collect();
    assert_eq!(rows.len(), 463);
    assert_eq!(rows.iter().filter(|r| r.descr.is_some()).count(), 324);
    // objects.h `nmkn` (BITS, objclass.h:42): set on exactly the objects without a description.
    assert_eq!(rows.iter().filter(|r| r.name_known).count(), 139);
    assert!(rows.iter().all(|r| r.descr.is_some() != r.name_known));
}

#[test]
fn every_kind_maps_to_a_row_and_unnamed_rows_have_no_kind() {
    assert_eq!(ItemKindId::COUNT, 473);
    let reached: HashSet<ObjIdx> = ItemKindId::all().map(ItemKindId::obj_index).collect();
    assert!(ItemKindId::all().all(|k| k.obj_index().index() < ObjIdx::COUNT));
    assert_eq!(reached.len(), 440);
    // objects.h: the 23 unnamed objects are the scroll labels (SC01..SC20, C's indices
    // 344..=363, ObjIdx 326..=345) and the wand looks (WAN1..WAN3, C 435..=437,
    // ObjIdx 417..=419).
    let unnamed: Vec<_> = ObjIdx::all().filter(|i| !reached.contains(i)).collect();
    assert_eq!(unnamed.len(), 23);
    assert_eq!(unnamed.first(), Some(&ObjIdx(326)));
    assert!(unnamed.iter().all(|i| i.kind().is_none()));
    // an artifact has its base object's row
    assert_eq!(
        ItemKindId::ART_EXCALIBUR.obj_index(),
        ItemKindId::LONG_SWORD.obj_index()
    );
    assert_eq!(objclass_of(ItemKindId::LONG_SWORD).descr, None);
}

#[test]
fn capital_mons_are_the_capitalized_mons_names() {
    // rumors.c:836 init_CapMons, pass 1.
    for name in ["Elvenking", "Kop Sergeant", "Green-elf"] {
        assert!(CAPITAL_MONS.contains(&name), "{name}");
    }
    assert!(CAPITAL_MONS
        .iter()
        .all(|n| !n.starts_with(|c: char| c.is_lowercase())));
    // Medusa has a personal name (`the_unique_pm` rejects it).
    assert!(!CAPITAL_MONS.contains(&"Medusa"));
}

#[test]
fn objnam_word_lists_are_cs() {
    // objnam.c:2662 one_off[]; objnam.c:2689 as_is[].
    assert!(ONE_OFF.contains(&("knife", "knives")));
    assert!(AS_IS.contains(&"boots"));
    // objnam.c:3377 spellings[]: the first entry.
    assert_eq!(SPELLINGS[0], ("pickax", ItemKindId::PICK_AXE));
}

#[test]
fn shuffle_tables_are_cs() {
    // o_init.c:325 shuffle_all: seven classes and four types.
    assert_eq!(SHUFFLE_CLASSES.len(), 7);
    assert_eq!(SHUFFLE_TYPES.len(), 4);
    assert_eq!(SHUFFLE_TYPES[0], ItemKindId::HELMET.obj_index());
}

#[test]
fn grownups_are_cs() {
    use nethacked_data::object_tables::GROWNUPS;
    use nethacked_data::MonsterSpeciesId as M;
    // mondata.c:1228 grownups[][2]: 67 rows at extraction, without the NON_PM terminator
    // and the `#if 0` shimmering dragon row.
    assert_eq!(GROWNUPS.len(), 67);
    assert_eq!(GROWNUPS[0], (M::CHICKATRICE, M::COCKATRICE));
    // dog is the big form of little dog and the little form of large dog.
    assert!(GROWNUPS.contains(&(M::LITTLE_DOG, M::DOG)));
    assert!(GROWNUPS.contains(&(M::DOG, M::LARGE_DOG)));
}

#[test]
fn pmnames_follow_c_pmname() {
    use nethacked_data::{pmname, MonGender, MonsterSpeciesId as M};
    // monsters.h NAMS(lord, lady, leader) etc.; the BESTIARY display names stay as they were.
    assert_eq!(pmname(M::GNOME_LEADER, MonGender::Neutral), "gnome leader");
    assert_eq!(pmname(M::ELVEN_MONARCH, MonGender::Female), "Elvenqueen");
    assert_eq!(pmname(M::ELVEN_MONARCH, MonGender::Male), "Elvenking");
    // a null gendered name falls back to NEUTRAL (do_name.c:1305)
    assert_eq!(pmname(M::GIANT_ANT, MonGender::Female), "giant ant");
    assert_eq!(pmname(M::GIANT_ANT, MonGender::Male), "giant ant");
    // 17 species display a name other than pmnames[NEUTRAL]
    let differ = M::all()
        .filter(|m| nethacked_data::get_monster_species(*m).name != pmname(*m, MonGender::Neutral))
        .count();
    assert_eq!(differ, 17);
}

#[test]
fn worn_text_lists_match_the_c_row_counts() {
    use nethacked_types::generated::grammar::{APRON_MSGS, HAWAIIAN_MOTIFS, SHIRT_MSGS};
    // read.c:102 shirt_msgs, :192 hawaiian_motifs, :256 apron_msgs
    assert_eq!(SHIRT_MSGS.len(), 70);
    assert_eq!(HAWAIIAN_MOTIFS.len(), 16);
    assert_eq!(APRON_MSGS.len(), 10);
    assert_eq!(HAWAIIAN_MOTIFS[1], "parrot");
    assert_eq!(
        SHIRT_MSGS[0],
        "I explored the Dungeons of Doom and all I got was this lousy T-shirt!"
    );
}

#[test]
fn c_otyp_is_the_object_index_plus_18() {
    // objects.h:86-108: slots 0 to 17 are the strange and generic objects; the
    // startup-valkyrie trace prints name="spear" otyp=27.
    let spear = ItemKindId::SPEAR.obj_index();
    assert_eq!(spear.c_otyp(), 27);
    assert_eq!(ObjIdx::from_c_otyp(27), Some(spear));
    assert_eq!(ItemKindId::ARROW.obj_index().c_otyp(), 18);
    assert_eq!(ObjIdx::from_c_otyp(17), None);
    assert_eq!(ObjIdx::from_c_otyp(480).map(ObjIdx::c_otyp), Some(480));
    assert_eq!(ObjIdx::from_c_otyp(481), None);
    assert!(ObjIdx::all().all(|i| ObjIdx::from_c_otyp(i.c_otyp()) == Some(i)));
}

#[test]
fn alternate_monster_names_are_cs() {
    use nethacked_data::object_tables::{GenderHint, ALT_NAMES};
    use nethacked_data::MonsterSpeciesId as M;
    // mondata.c:946 names[]: 55 rows, without the `{ 0, NON_PM, NEUTRAL }` terminator.
    assert_eq!(ALT_NAMES.len(), 55);
    let first = ALT_NAMES[0];
    assert_eq!(
        (first.name, first.species, first.gender),
        ("grey dragon", M::GRAY_DRAGON, GenderHint::Neutral)
    );
    let find = |name: &str| ALT_NAMES.iter().find(|r| r.name == name).unwrap();
    assert_eq!(find("high priestess").gender, GenderHint::Female);
    assert_eq!(find("high priest").species, M::HIGH_CLERIC);
    assert_eq!(find("incubi").gender, GenderHint::Male);
    assert_eq!(ALT_NAMES.last().unwrap().name, "erinyes");
}

#[test]
fn undead_and_demons_are_cs_flags() {
    // mondata.h is_undead, is_demon: the flag decides, never the name
    let rules = nethacked_data::Ruleset::vanilla();
    let of = |name: &str| rules.monsters.iter().find(|m| m.name == name).unwrap();
    for name in [
        "kobold zombie",
        "human mummy",
        "arch-lich",
        "vampire lord",
        "ghoul",
        "ghost",
    ] {
        assert!(of(name).is_undead() && !of(name).is_demon(), "{name}");
    }
    for name in ["balrog", "Orcus", "marilith", "ice devil", "incubus"] {
        assert!(of(name).is_demon() && !of(name).is_undead(), "{name}");
    }
    for name in ["human", "jackal", "priest", "ki-rin"] {
        assert!(!of(name).is_demon_or_undead(), "{name}");
    }
}

#[test]
fn light_and_meat_are_cs_kinds_not_words_in_a_name() {
    // timeout.c begin_burn: lamps and lantern 3, oil 1; light.c candle_light_range
    let rules = nethacked_data::Ruleset::vanilla();
    let of = |id: ItemKindId| rules.item_by_id(id).unwrap();
    for id in [
        ItemKindId::OIL_LAMP,
        ItemKindId::MAGIC_LAMP,
        ItemKindId::BRASS_LANTERN,
    ] {
        assert!(of(id).is_light_source());
        assert_eq!(of(id).light_radius(1, 0), 3, "{id:?}");
    }
    assert_eq!(of(ItemKindId::POT_OIL).light_radius(1, 0), 1);
    // one candle has range 2, 4 have 3, 9 have 4: the old word test said 1
    let candle = of(ItemKindId::WAX_CANDLE);
    let ranges: Vec<_> = [1, 3, 4, 8, 9, 15, 16]
        .map(|n| candle.light_radius(n, 0))
        .into();
    assert_eq!(ranges, [2, 2, 3, 3, 4, 4, 5]);
    // the candelabrum is a light source (its name has no "candle" in it)
    let candelabrum = of(ItemKindId::CANDELABRUM_OF_INVOCATION);
    assert!(candelabrum.is_light_source());
    assert_eq!(
        [0, 3, 4, 6, 7].map(|n| candelabrum.light_radius(1, n)),
        [2, 2, 3, 3, 4]
    );
    assert!(!of(ItemKindId::TIN_WHISTLE).is_light_source());
    assert_eq!(of(ItemKindId::TIN_WHISTLE).light_radius(1, 0), 0);
    // eat.c: FLESH food breaks vegetarian conduct, an egg does not
    for id in [
        ItemKindId::CORPSE,
        ItemKindId::TRIPE_RATION,
        ItemKindId::MEATBALL,
        ItemKindId::MEAT_STICK,
    ] {
        assert!(of(id).is_meat(), "{id:?}");
    }
    for id in [
        ItemKindId::EGG,
        ItemKindId::APPLE,
        ItemKindId::FOOD_RATION,
        ItemKindId::TIN,
    ] {
        assert!(!of(id).is_meat(), "{id:?}");
    }
}

#[test]
fn alchemy_and_wand_explosions_ask_the_kind() {
    use nethacked_data::{mix_alchemy, wand_explode_die_size};
    use ItemKindId as K;
    // potion.c mixtype: only POT_HEALING with POT_SPEED makes extra healing, in either order;
    // the old word test took "extra healing" and "full healing" for "healing" too
    assert_eq!(
        mix_alchemy(Some(K::POT_HEALING), Some(K::POT_SPEED)),
        Some(K::POT_EXTRA_HEALING)
    );
    assert_eq!(
        mix_alchemy(Some(K::POT_SPEED), Some(K::POT_HEALING)),
        Some(K::POT_EXTRA_HEALING)
    );
    assert_eq!(
        mix_alchemy(Some(K::POT_EXTRA_HEALING), Some(K::POT_SPEED)),
        None
    );
    assert_eq!(
        mix_alchemy(Some(K::POT_FULL_HEALING), Some(K::POT_SPEED)),
        None
    );
    assert_eq!(
        mix_alchemy(Some(K::POT_SPEED), Some(K::POT_WATER)),
        Some(K::POT_WATER)
    );
    assert_eq!(mix_alchemy(None, Some(K::POT_WATER)), None);
    // read.c wand_explode: the die size by otyp
    assert_eq!(wand_explode_die_size(Some(K::WAN_WISHING)), 12);
    assert_eq!(wand_explode_die_size(Some(K::WAN_DEATH)), 10);
    assert_eq!(wand_explode_die_size(Some(K::WAN_FIRE)), 8);
    assert_eq!(wand_explode_die_size(Some(K::WAN_NOTHING)), 4);
    assert_eq!(wand_explode_die_size(Some(K::WAN_DIGGING)), 6);
    assert_eq!(wand_explode_die_size(None), 6);
}

#[test]
fn magical_armor_is_cs_oc_magic() {
    // read.c seffect_enchant_armor asks `objects[otyp].oc_magic`; the old name table said
    // "The Mitre of Holiness" (a helm of ...) was not magical
    let rules = nethacked_data::Ruleset::vanilla();
    let magic = |name: &str| {
        rules
            .items
            .iter()
            .find(|d| d.name == name)
            .unwrap()
            .oc_magic
    };
    assert!(magic("The Mitre of Holiness"));
    for name in [
        "cornuthaum",
        "dunce cap",
        "cloak of magic resistance",
        "elven cloak",
        "robe",
        "speed boots",
    ] {
        assert!(magic(name), "{name}");
    }
    for name in [
        "plate mail",
        "leather armor",
        "elven mithril-coat",
        "silver dragon scales",
    ] {
        assert!(!magic(name), "{name}");
    }
}
