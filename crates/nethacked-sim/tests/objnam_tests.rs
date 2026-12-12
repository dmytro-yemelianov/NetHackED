//! The names of the objects of a world (C `objnam.c`): the view the
//! simulation collects and what naming changes.
use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{create_item_record, ItemKindId as K, ObjIdx};
use nethacked_sim::{Buc, SimulationWorld};

fn world() -> SimulationWorld {
    SimulationWorld::new_with_seed(9)
}

/// An object the hero has not looked at, of a type nobody knows.
fn unknown(sim: &mut SimulationWorld, kind: K) -> ItemId {
    let id = known(sim, kind);
    sim.set_oc_name_known(kind, false);
    let o = &mut sim.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
    (o.rknown, o.cknown, o.lknown) = (false, false, false);
    id
}

/// A staged object: everything of it is known.
fn known(sim: &mut SimulationWorld, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(sim.player_id);
    let rec = create_item_record(kind, at, Buc::Uncursed);
    sim.arena.spawn_item(rec)
}

#[test]
fn unknown_ring_shows_its_look() {
    // Review Focus 1: the look is the one of this game's shuffle.
    let mut sim = world();
    let (a, b) = (K::RIN_PROTECTION, K::RIN_FREE_ACTION);
    let (da, db) = (sim.oc_descr_idx(a), sim.oc_descr_idx(b));
    let (look_a, look_b) = (sim.oc_descr(a).unwrap(), sim.oc_descr(b).unwrap());
    sim.set_oc_descr_idx(a, db);
    sim.set_oc_descr_idx(b, da);
    let ring = unknown(&mut sim, a);
    assert_eq!(sim.xname_observe(ring), format!("{look_b} ring"));
    let other = unknown(&mut sim, b);
    assert_eq!(sim.xname_observe(other), format!("{look_a} ring"));
    sim.set_oc_name_known(a, true);
    assert_eq!(sim.xname_observe(ring), "ring of protection");
}

#[test]
fn a_blind_hero_names_what_is_not_seen() {
    // C: objnam.c:627, observe_object only unless Blind.
    let mut sim = world();
    let ring = unknown(&mut sim, K::RIN_PROTECTION);
    assert!(sim.obj_view(ring).dknown, "the hero would see it");
    assert!(!sim.obj_view_unobserved(ring).dknown);
    sim.hero.afflictions.transient.blinded = 10;
    assert!(!sim.obj_view(ring).dknown);
    assert_eq!(sim.xname_observe(ring), "ring");
}

#[test]
fn pair_of_boots() {
    // Finding F58: C's "pair of" for boots, gloves and lenses.
    let mut sim = world();
    for (kind, want) in [
        (K::KICKING_BOOTS, "pair of kicking boots"),
        (K::LEATHER_GLOVES, "pair of leather gloves"),
        (K::LENSES, "pair of lenses"),
        (K::GRAY_DRAGON_SCALES, "set of gray dragon scales"),
        (K::HELMET, "helmet"),
    ] {
        let id = known(&mut sim, kind);
        assert_eq!(sim.xname_observe(id), want);
    }
    let boots = unknown(&mut sim, K::KICKING_BOOTS);
    let look = sim.oc_descr(K::KICKING_BOOTS).unwrap();
    assert_eq!(sim.xname_observe(boots), format!("pair of {look}"));
}

#[test]
fn called_type_shows_the_users_name() {
    let mut sim = world();
    let wand = unknown(&mut sim, K::WAN_STRIKING);
    sim.set_oc_uname(K::WAN_STRIKING, Some("bonk".into()));
    assert_eq!(sim.xname_observe(wand), "wand called bonk");
    // armor has the simple name of its category
    let gloves = unknown(&mut sim, K::GAUNTLETS_OF_POWER);
    sim.set_oc_uname(K::GAUNTLETS_OF_POWER, Some("strong".into()));
    let name = sim.xname_observe(gloves);
    assert!(name.ends_with(" called strong"), "{name}");
    assert!(name.starts_with("pair of g"), "{name}");
    // the type list adds the look
    let idx = K::WAN_STRIKING.obj_index();
    let look = sim.oc_descr(K::WAN_STRIKING).unwrap();
    assert_eq!(sim.obj_typename(idx), format!("wand called bonk ({look})"));
    assert_eq!(sim.simple_typename(idx), "wand");
    assert_eq!(sim.safe_typename(idx), "wand of striking");
    assert_eq!(sim.safe_typename(ObjIdx(9999)), "glorkum[9999]");
}

#[test]
fn every_type_has_cs_name_when_known() {
    // The engine's item names are C's `obj_typename` of a known type, so the
    // two ways to build them agree for every kind.
    let mut sim = world();
    for kind in K::all().filter(|k| !k.c_name().starts_with("ART_")) {
        let def = sim.ruleset.item_by_id(kind).unwrap().name.clone();
        let full = sim.simple_typename(kind.obj_index());
        let bare = full
            .trim_start_matches("pair of ")
            .trim_start_matches("set of ");
        let stone = format!("{def} stone");
        assert!(bare == def || bare == stone, "{kind:?}: {full} / {def}");
        let id = known(&mut sim, kind);
        assert!(!sim.xname_observe(id).is_empty());
    }
}

#[test]
fn naming_takes_a_unique_objects_known_away() {
    // C: objnam.c:625, after an amnesia forgot the type.
    let mut sim = world();
    let bell = known(&mut sim, K::BELL_OF_OPENING);
    assert_eq!(sim.xname_observe(bell), "Bell of Opening");
    sim.set_oc_name_known(K::BELL_OF_OPENING, false);
    let look = sim.oc_descr(K::BELL_OF_OPENING).unwrap().to_string();
    assert_eq!(sim.xname_observe(bell), look);
    assert!(!sim.arena.items[bell].obj.known);
}

#[test]
fn artifacts_and_monsters_of_objects() {
    let mut sim = world();
    let sword = known(&mut sim, K::ART_EXCALIBUR);
    assert_eq!(sim.xname_observe(sword), "Excalibur");
    sim.arena.items[sword].obj.bknown = false;
    assert_eq!(sim.xname_observe(sword), "long sword named Excalibur");
    let orb = known(&mut sim, K::ART_ORB_OF_FATE);
    assert_eq!(sim.xname_observe(orb), "Orb of Fate");

    let statue = known(&mut sim, K::STATUE);
    for (pm, want) in [
        ("GNOME", "statue of a gnome"),
        ("MEDUSA", "statue of Medusa"),
        ("ORACLE", "statue of the Oracle"),
    ] {
        sim.arena.items[statue].obj.corpsenm = Some(CorpseSpecies::Vanilla(pm.into()));
        assert_eq!(sim.xname_observe(statue), want);
    }
    // xname leaves a corpse's monster out
    let corpse = known(&mut sim, K::CORPSE);
    sim.arena.items[corpse].corpse_species = Some(CorpseSpecies::Vanilla("NEWT".into()));
    assert_eq!(sim.xname_observe(corpse), "corpse");
}

// not modelled: the Priest role (M7): the Cleric's bknown of objnam.c:629 has
// only its i18n test.
