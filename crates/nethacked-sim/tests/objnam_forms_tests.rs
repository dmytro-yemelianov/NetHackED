//! The forms of an object's name that C builds on `xname`: corpses, a name
//! from a distance, for a death and within a length (N3); whose it is, with a
//! verb, the simple names and the questions about it (E3).
use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{create_item_record, ItemKindId as K};
use nethacked_i18n::objnam::{self, Cxn};
use nethacked_i18n::Locale;
use nethacked_sim::{Buc, SimulationWorld};
use nethacked_types::{Coord, Tile};

fn world() -> SimulationWorld {
    SimulationWorld::new_with_seed(9)
}

/// A carried object of a known type, with every knowledge bit set.
fn known(sim: &mut SimulationWorld, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(sim.player_id);
    let rec = create_item_record(kind, at, Buc::Uncursed);
    sim.arena.spawn_item(rec)
}

/// A carried object nobody has looked at, of an unknown type.
fn unknown(sim: &mut SimulationWorld, kind: K) -> ItemId {
    let id = known(sim, kind);
    sim.set_oc_name_known(kind, false);
    let o = &mut sim.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
    (o.rknown, o.cknown, o.lknown) = (false, false, false);
    id
}

fn corpse(sim: &mut SimulationWorld, pm: &str, quan: u32) -> ItemId {
    let id = known(sim, K::CORPSE);
    let item = &mut sim.arena.items[id];
    item.corpse_species = Some(CorpseSpecies::Vanilla(pm.into()));
    item.quantity = quan;
    id
}

const ARTICLE: Cxn = Cxn {
    singular: false,
    no_pfx: false,
    pfx_the: false,
    article: true,
    nocorpse: false,
};

#[test]
fn corpse_names_its_monster() {
    let mut sim = world();
    let newts = corpse(&mut sim, "NEWT", 3);
    assert_eq!(sim.xname_observe(newts), "corpses");
    assert_eq!(sim.cxname_observe(newts), "newt corpses");
    assert_eq!(sim.cxname_singular_observe(newts), "newt corpse");
    // a count in the adjective, as doname has it, or a plural: no article
    let name = sim.corpse_xname(newts, "3 cursed ", ARTICLE);
    assert_eq!(name, "3 cursed newt corpses");
    assert_eq!(sim.corpse_xname(newts, "", ARTICLE), "newt corpses");

    // the two lines of tests/oracle/traces/names-pack.trace
    let kobold = corpse(&mut sim, "KOBOLD", 1);
    assert_eq!(sim.corpse_xname(kobold, "", ARTICLE), "a kobold corpse");
    let name = sim.corpse_xname(kobold, "uncursed ", ARTICLE);
    assert_eq!(name, "an uncursed kobold corpse");
    let the = Cxn {
        pfx_the: true,
        ..Cxn::default()
    };
    assert_eq!(sim.corpse_xname(kobold, "", the), "the kobold corpse");
    let bare = Cxn {
        nocorpse: true,
        ..ARTICLE
    };
    assert_eq!(sim.corpse_xname(kobold, "", bare), "a kobold");

    // anything but a corpse has its xname
    let dagger = known(&mut sim, K::DAGGER);
    assert_eq!(sim.cxname_observe(dagger), "dagger");
    sim.set_locale(Locale::Uk);
    assert_eq!(sim.cxname_observe(newts), "труп (тритон)");
}

#[test]
fn unique_monsters_own_their_corpses() {
    let mut sim = world();
    let medusa = corpse(&mut sim, "MEDUSA", 1);
    let oracle = corpse(&mut sim, "ORACLE", 1);
    assert_eq!(sim.cxname_observe(medusa), "Medusa's corpse");
    assert_eq!(sim.cxname_observe(oracle), "the Oracle's corpse");
    let name = sim.corpse_xname(medusa, "cursed partly eaten", ARTICLE);
    assert_eq!(name, "Medusa's cursed partly eaten corpse");
    let name = sim.corpse_xname(oracle, "cursed ", ARTICLE);
    assert_eq!(name, "the Oracle's cursed corpse");
    let no_pfx = Cxn {
        no_pfx: true,
        ..ARTICLE
    };
    assert_eq!(sim.corpse_xname(oracle, "", no_pfx), "Oracle's corpse");

    let thing = known(&mut sim, K::CORPSE);
    sim.arena.items[thing].corpse_species = Some(CorpseSpecies::Unspecified);
    assert_eq!(sim.cxname_observe(thing), "thing corpse");
    let glob = known(&mut sim, K::GLOB_OF_GRAY_OOZE);
    let name = sim.corpse_xname(glob, "", ARTICLE);
    assert_eq!(name, "a glob of gray ooze");
}

#[test]
fn distant_name_observes_a_near_visible_object_and_not_a_far_one() {
    let mut sim = world();
    for x in 0..80 {
        for y in 0..21 {
            sim.level.set_tile(Coord::new(x, y).unwrap(), Tile::Room);
        }
    }
    sim.level.rooms.clear();
    sim.level.is_dark = false;
    let here = Coord::new(10, 10).unwrap();
    sim.arena.actors.get_mut(sim.player_id).unwrap().coord = here;
    let ring = unknown(&mut sim, K::RIN_PROTECTION);
    let look = format!("{} ring", sim.oc_descr(K::RIN_PROTECTION).unwrap());
    let at = |sim: &mut SimulationWorld, dx: usize, dy: usize| {
        let spot = Coord::new(10 + dx, 10 + dy).unwrap();
        sim.arena.items[ring].location = ItemLocation::Floor(spot);
        sim.distant_name(ring, objnam::xname)
    };
    // C: neardist is 6, a knight's jump
    assert_eq!(at(&mut sim, 2, 2), "ring");
    assert_eq!(at(&mut sim, 3, 0), "ring");
    assert!(!sim.arena.items[ring].obj.dknown, "a far one is not seen");
    assert_eq!(at(&mut sim, 2, 1), look);
    sim.hero.afflictions.transient.blinded = 10;
    assert_eq!(at(&mut sim, 1, 0), "ring");
    sim.hero.afflictions.transient.blinded = 0;

    // an artifact in sight is seen from anywhere
    let orb = unknown(&mut sim, K::ART_ORB_OF_FATE);
    sim.set_oc_name_known(K::CRYSTAL_BALL, false);
    let spot = Coord::new(15, 10).unwrap();
    sim.arena.items[orb].location = ItemLocation::Floor(spot);
    let name = sim.distant_name(orb, objnam::xname);
    assert!(name.ends_with(" named the Orb of Fate"), "{name}");
    // nothing in a container is
    let sack = known(&mut sim, K::SACK);
    sim.arena.items[orb].location = ItemLocation::InContainer(sack);
    let name = sim.distant_name(orb, objnam::xname);
    assert!(!name.contains("named"), "{name}");
}

#[test]
fn killer_name_for_a_poisoned_named_cursed_and_called_object() {
    let mut sim = world();
    let arrow = unknown(&mut sim, K::ORCISH_ARROW);
    sim.set_oc_uname(K::ORCISH_ARROW, Some("bad".into()));
    let item = &mut sim.arena.items[arrow];
    (item.poisoned, item.buc) = (true, Buc::Cursed);
    (item.obj.greased, item.obj.bknown) = (true, true);
    item.obj.oname = Some("Pointy".into());
    let before = item.clone();
    let look = sim.oc_descr(K::ORCISH_ARROW).unwrap();
    let name = format!("poisoned {look} called bad named Pointy");
    assert_eq!(objnam::xname(&sim.obj_view(arrow), Locale::En), name);

    assert_eq!(sim.killer_xname_observe(arrow), "an orcish arrow");
    assert_eq!(sim.arena.items[arrow], before, "the object is put back");
    assert!(!sim.oc_name_known(K::ORCISH_ARROW));
    assert_eq!(sim.oc_uname(K::ORCISH_ARROW), Some("bad"));
    sim.arena.items[arrow].quantity = 2;
    assert_eq!(sim.killer_xname_observe(arrow), "orcish arrows");
}

#[test]
fn killer_names_of_the_special_cases() {
    let mut sim = world();
    // the blessing of water is told, known or not
    let water = unknown(&mut sim, K::POT_WATER);
    for (buc, want) in [
        (Buc::Cursed, "a potion of unholy water"),
        (Buc::Blessed, "a potion of holy water"),
        (Buc::Uncursed, "a potion of water"),
    ] {
        sim.arena.items[water].buc = buc;
        assert_eq!(sim.killer_xname_observe(water), want);
    }
    let mold = known(&mut sim, K::SLIME_MOLD);
    assert_eq!(sim.killer_xname_observe(mold), "a deadly slime mold");
    sim.arena.items[mold].quantity = 2;
    assert_eq!(sim.killer_xname_observe(mold), "deadly slime molds");
    for (pm, want) in [
        ("COCKATRICE", "a cockatrice corpse"),
        ("MEDUSA", "Medusa's corpse"),
        ("ORACLE", "the Oracle's corpse"),
    ] {
        let id = corpse(&mut sim, pm, 1);
        assert_eq!(sim.killer_xname_observe(id), want);
    }
    for (kind, want) in [
        // an artifact keeps its name, however little is known of it
        (K::ART_EXCALIBUR, "Excalibur"),
        (K::ART_ORB_OF_FATE, "the Orb of Fate"),
        (K::BELL_OF_OPENING, "the Bell of Opening"),
        (K::AMULET_OF_YENDOR, "the Amulet of Yendor"),
        (
            K::FAKE_AMULET_OF_YENDOR,
            "a cheap plastic imitation of the Amulet of Yendor",
        ),
        (K::KICKING_BOOTS, "a pair of kicking boots"),
    ] {
        let id = unknown(&mut sim, kind);
        assert_eq!(sim.killer_xname_observe(id), want);
    }
}

#[test]
fn minimal_name_is_the_object_at_a_glance() {
    // C's examples (objnam.c:1030), with this game's look
    let mut sim = world();
    let kind = K::POT_OBJECT_DETECTION;
    let potion = unknown(&mut sim, kind);
    sim.set_oc_uname(kind, Some("finder".into()));
    sim.arena.items[potion].quantity = 3;
    sim.arena.items[potion].obj.odiluted = true;
    sim.arena.items[potion].obj.oname = Some("Fred".into());
    assert_eq!(sim.minimal_xname(potion), "potion");
    // the true name stays back while the look is not known
    sim.set_oc_name_known(kind, true);
    assert_eq!(sim.minimal_xname(potion), "potion");
    sim.arena.items[potion].obj.dknown = true;
    assert_eq!(sim.minimal_xname(potion), "potion of object detection");
    sim.set_oc_name_known(kind, false);
    let look = sim.oc_descr(kind).unwrap();
    assert_eq!(sim.minimal_xname(potion), format!("{look} potion"));

    let statue = known(&mut sim, K::STATUE);
    sim.arena.items[statue].obj.corpsenm = Some(CorpseSpecies::Vanilla("GNOME".into()));
    assert_eq!(sim.minimal_xname(statue), "statue");
    let newt = corpse(&mut sim, "NEWT", 1);
    assert_eq!(sim.minimal_xname(newt), "corpse");
}

#[test]
fn a_volley_counts_its_missiles() {
    let mut sim = world();
    let arrow = known(&mut sim, K::ARROW);
    let view = sim.obj_view(arrow);
    let name = |shot| objnam::mshot_xname(&view, shot, Locale::En);
    assert_eq!(name(None), "arrow");
    assert_eq!(name(Some(1)), "the 1st arrow");
    assert_eq!(name(Some(2)), "the 2nd arrow");
    assert_eq!(name(Some(11)), "the 11th arrow");
}

#[test]
fn short_name_fits_the_limit() {
    let mut sim = world();
    let wand = unknown(&mut sim, K::WAN_STRIKING);
    sim.set_oc_uname(K::WAN_STRIKING, Some("abcdefghijklmnop".into()));
    sim.arena.items[wand].obj.oname = Some("ABCDEFGHIJKLMNOPQRST".into());
    let look = sim.oc_descr(K::WAN_STRIKING).unwrap().to_string();
    let mut short = |limit, alt: bool| {
        let alt: Option<objnam::NameFn> = alt.then_some(&objnam::minimal_xname);
        sim.short_oname_observe(wand, &objnam::xname, alt, limit)
    };
    let full = "wand called abcdefghijklmnop named ABCDEFGHIJKLMNOPQRST";
    let called = "wand called abcdefgh... named ABCDEFGHIJKLMNOPQRST";
    let named = "wand called abcdefghijklmnop named ABCDEFGH...";
    let both = "wand called abcdefgh... named ABCDEFGH...";
    for (limit, want) in [(55, full), (54, called), (50, called), (49, named)] {
        assert_eq!(short(limit, true), want, "{limit}");
    }
    assert_eq!(short(45, true), both);
    assert_eq!(short(40, true), format!("{look} wand"));
    // C gives what it has, too long or not
    assert_eq!(short(40, false), both);

    // a name of 11 characters is not cut; one long name alone is whole again
    sim.arena.items[wand].obj.oname = Some("ABCDEFGHIJK".into());
    let name = sim.short_oname_observe(wand, &objnam::xname, None, 10);
    assert_eq!(name, "wand called abcdefghijklmnop named ABCDEFGHIJK");

    // the blessing goes before the name does
    let water = known(&mut sim, K::POT_WATER);
    sim.arena.items[water].buc = Buc::Cursed;
    let mut short = |limit| sim.short_oname_observe(water, &objnam::xname, None, limit);
    assert_eq!(short(22), "potion of unholy water");
    assert_eq!(short(21), "potion of water");
}
