//! The forms of an object's name that C builds on `xname`: corpses, a name
//! from a distance, for a death and within a length (N3); whose it is, with a
//! verb, the simple names and the questions about it (E3).
use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{create_item_record, ItemKindId as K};
use nethacked_i18n::objnam::{self, Cxn};
use nethacked_i18n::Locale;
use nethacked_sim::{Buc, SimulationWorld};
use nethacked_types::{Coord, Tile};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    one_hero::new(9)
}

/// A carried object of a known type, with every knowledge bit set.
fn known(sim: &mut SimulationWorld, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(sim.player_id);
    let rec = create_item_record(kind, at, Buc::Uncursed);
    if let Some(art) = rec.artifact_id.as_deref() {
        sim.arena.artiexist.discover(art);
    }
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
    sim.level.lit = None; // no grid of light: the rooms answer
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
    // the near sight above set `dknown`, and xname reads it (objnam.c:638):
    // the blind hero starts from a ring she has not seen
    sim.arena.items[ring].obj.dknown = false;
    sim.hero.afflictions.transient.blinded = 10;
    assert_eq!(at(&mut sim, 1, 0), "ring");
    assert!(
        !sim.arena.items[ring].obj.dknown,
        "a blind hero sees nothing"
    );
    sim.hero.afflictions.transient.blinded = 0;

    // an artifact in sight is seen from anywhere
    let orb = unknown(&mut sim, K::ART_ORB_OF_FATE);
    sim.set_oc_name_known(K::CRYSTAL_BALL, false);
    let spot = Coord::new(15, 10).unwrap();
    sim.arena.items[orb].location = ItemLocation::Floor(spot);
    let name = sim.distant_name(orb, objnam::xname);
    assert!(name.ends_with(" named the Orb of Fate"), "{name}");
    // nothing in a container is: the orb starts again unseen (the sight above
    // set its `dknown`, which xname reads)
    let sack = known(&mut sim, K::SACK);
    sim.arena.items[orb].obj.dknown = false;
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

// C: objnam.c:1057 `bareobj = cg.zeroobj`, and no line copies `globby`, which
// xname_flags (:783) asks for before it gives the size.
#[test]
fn minimal_name_of_a_glob_has_no_size() {
    let mut sim = world();
    let glob = known(&mut sim, K::GLOB_OF_GRAY_OOZE);
    sim.arena.items[glob].weight = 600;
    assert_eq!(sim.xname_observe(glob), "very large glob of gray ooze");
    assert_eq!(sim.minimal_xname(glob), "glob of gray ooze");
    assert_eq!(sim.simpleonames(glob), "glob of gray ooze");
    assert_eq!(sim.ansimpleoname(glob), "a glob of gray ooze");
    assert_eq!(sim.ysimple_name(glob), "your glob of gray ooze");
    sim.locale = Locale::Uk;
    let uk = sim.minimal_xname(glob);
    sim.arena.items[glob].weight = 20;
    assert_eq!(sim.minimal_xname(glob), uk, "one name for every size");
}

// C: objnam.c xname_flags observes the object (:628) before it asks
// obj_is_pname (:663), which needs not_fully_identified's `dknown`.
#[test]
fn a_look_names_an_identified_artifact() {
    let mut sim = world();
    let at = ItemLocation::CarriedBy(sim.player_id);
    let rec = create_item_record(K::ART_EXCALIBUR, at, Buc::Blessed);
    let sword = sim.arena.spawn_item(rec);
    sim.fully_identify_obj(sword);
    assert_eq!(sim.xname(sword), "Excalibur");
    sim.arena.items[sword].obj.dknown = false;
    assert_eq!(sim.xname(sword), "Excalibur");
    assert!(!sim.arena.items[sword].obj.dknown, "xname stores nothing");
    assert_eq!(sim.xname_observe(sword), "Excalibur");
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
    // water is "clear potion" until the hero knows its name (objects.h)
    sim.set_oc_name_known(K::POT_WATER, true);
    let water = known(&mut sim, K::POT_WATER);
    sim.arena.items[water].buc = Buc::Cursed;
    let mut short = |limit| sim.short_oname_observe(water, &objnam::xname, None, limit);
    assert_eq!(short(22), "potion of unholy water");
    assert_eq!(short(21), "potion of water");
}

/// `id` lies beside the hero.
fn drop_it(sim: &mut SimulationWorld, id: ItemId) {
    let here = sim.hero_coord();
    sim.arena.items[id].location = ItemLocation::Floor(here);
}

#[test]
fn aobjnam_counts_and_agrees() {
    let mut sim = world();
    let daggers = known(&mut sim, K::DAGGER);
    assert_eq!(sim.aobjnam_observe(daggers, Some("are")), "dagger is");
    sim.arena.items[daggers].quantity = 3;
    assert_eq!(sim.aobjnam_observe(daggers, None), "3 daggers");
    assert_eq!(sim.aobjnam_observe(daggers, Some("are")), "3 daggers are");
    let name = sim.yobjnam_observe(daggers, Some("glow"));
    assert_eq!(name, "your 3 daggers glow");
    let name = sim.yobjnam2_observe(daggers, Some("glow"));
    assert_eq!(name, "Your 3 daggers glow");
    assert_eq!(
        sim.tobjnam_observe(daggers, Some("glow")),
        "The daggers glow"
    );
    // cxname, but Tobjnam has xname
    let newt = corpse(&mut sim, "NEWT", 1);
    assert_eq!(sim.aobjnam_observe(newt, Some("rot")), "newt corpse rots");
    assert_eq!(sim.tobjnam_observe(newt, Some("rot")), "The corpse rots");

    // the Eyes of the Overworld are plural once she knows of them, whatever
    // name they have (obj.h is_plural)
    let eyes = known(&mut sim, K::ART_EYES_OF_THE_OVERWORLD);
    let name = sim.tobjnam_observe(eyes, Some("are"));
    assert_eq!(name, "The Eyes of the Overworld are");
    sim.arena.items[eyes].obj.bknown = false;
    let name = sim.tobjnam_observe(eyes, Some("are"));
    assert_eq!(
        name,
        "The pair of lenses named the Eyes of the Overworld are"
    );
}

#[test]
fn yname_of_a_carried_stack() {
    let mut sim = world();
    let daggers = known(&mut sim, K::DAGGER);
    sim.arena.items[daggers].quantity = 3;
    assert_eq!(sim.yname_observe(daggers), "your daggers");
    assert_eq!(sim.yname2_observe(daggers), "Your daggers");
    assert_eq!(sim.ysimple_name(daggers), "your dagger");
    let one = sim.singular_observe(daggers, &objnam::cxname);
    assert_eq!(one, "dagger");
    sim.set_locale(Locale::Uk);
    assert_eq!(sim.yname2_observe(daggers), "Кинджал");
    sim.set_locale(Locale::En);
    drop_it(&mut sim, daggers);
    assert_eq!(sim.yname_observe(daggers), "the daggers");
    assert_eq!(sim.ysimple_name2(daggers), "The dagger");
    // a corpse: cxname stands in for xname
    let newts = corpse(&mut sim, "NEWT", 2);
    let one = sim.singular_observe(newts, &objnam::cxname);
    assert_eq!(one, "newt corpse");
}

#[test]
fn yname_leaves_your_off_most_artifacts() {
    let mut sim = world();
    // an artifact is its own name only when the hero knows all of it
    // (obj_is_pname, objnam.c:333): the type of the orb is named by its look
    // until she knows it; the long sword has no look
    sim.set_oc_name_known(K::CRYSTAL_BALL, true);
    let sword = known(&mut sim, K::ART_EXCALIBUR);
    let orb = known(&mut sim, K::ART_ORB_OF_FATE);
    assert_eq!(sim.yname_observe(sword), "Excalibur");
    assert_eq!(sim.yobjnam_observe(sword, Some("glow")), "Excalibur glows");
    assert_eq!(sim.yname_observe(orb), "your Orb of Fate");
    // not wholly known: "your long sword named Excalibur"
    sim.arena.items[sword].obj.bknown = false;
    let name = sim.yname_observe(sword);
    assert_eq!(name, "your long sword named Excalibur");
    assert_eq!(sim.bare_artifactname_observe(sword), "Excalibur");
    assert_eq!(sim.bare_artifactname_observe(orb), "the Orb of Fate");

    // a corpse with its owner's name (shk.c shk_your)
    let medusa = corpse(&mut sim, "MEDUSA", 1);
    let oracle = corpse(&mut sim, "ORACLE", 1);
    assert_eq!(sim.yname_observe(medusa), "Medusa's corpse");
    assert_eq!(sim.ysimple_name(oracle), "the corpse");
    // C's own slip: corpse_xname and shk_your both put "the"
    assert_eq!(sim.yname_observe(oracle), "the the Oracle's corpse");
}

#[test]
fn simple_names_use_no_hidden_knowledge() {
    let mut sim = world();
    let kind = K::SCR_IDENTIFY;
    let scrolls = unknown(&mut sim, kind);
    sim.set_oc_uname(kind, Some("id?".into()));
    sim.arena.items[scrolls].quantity = 2;
    assert_eq!(sim.simpleonames(scrolls), "scrolls");
    assert!(
        !sim.arena.items[scrolls].obj.dknown,
        "a simple name looks at nothing"
    );
    sim.arena.items[scrolls].obj.dknown = true;
    let look = sim.oc_descr(kind).unwrap().to_string();
    let labeled = format!("scrolls labeled {look}");
    assert_eq!(sim.simpleonames(scrolls), labeled);
    assert_eq!(sim.ansimpleoname(scrolls), labeled);
    assert_eq!(sim.thesimpleoname(scrolls), format!("the {labeled}"));
    sim.arena.items[scrolls].quantity = 1;
    let one = format!("a scroll labeled {look}");
    assert_eq!(sim.ansimpleoname(scrolls), one);
    // only actualoname tells, and learns nothing
    assert_eq!(sim.actualoname(scrolls), "scroll of identify");
    assert!(!sim.oc_name_known(kind));

    // C: "a silver bell" or "the Bell of Opening" (objnam.c:2444)
    let bell = unknown(&mut sim, K::BELL_OF_OPENING);
    let look = sim.oc_descr(K::BELL_OF_OPENING).unwrap().to_string();
    assert_eq!(sim.ansimpleoname(bell), format!("a {look}"));
    sim.set_oc_name_known(K::BELL_OF_OPENING, true);
    sim.arena.items[bell].obj.dknown = true;
    assert_eq!(sim.ansimpleoname(bell), "the Bell of Opening");
    // the imitation is not told from the Amulet until it is known
    for kind in [K::AMULET_OF_YENDOR, K::FAKE_AMULET_OF_YENDOR] {
        let amulet = unknown(&mut sim, kind);
        assert_eq!(sim.ansimpleoname(amulet), "an amulet");
        sim.arena.items[amulet].obj.dknown = true;
        assert_eq!(sim.ansimpleoname(amulet), "the Amulet of Yendor");
    }
    let fake = known(&mut sim, K::FAKE_AMULET_OF_YENDOR);
    let name = "a cheap plastic imitation of the Amulet of Yendor";
    assert_eq!(sim.ansimpleoname(fake), name);
}

#[test]
fn safe_qbuf_shortens_in_cs_order() {
    let mut sim = world();
    let wand = unknown(&mut sim, K::WAN_STRIKING);
    sim.set_oc_uname(K::WAN_STRIKING, Some("abcdefghijklmnop".into()));
    sim.arena.items[wand].obj.oname = Some("ABCDEFGHIJKLMNOPQRST".into());
    let look = sim.oc_descr(K::WAN_STRIKING).unwrap().to_string();
    let whose = sim.whose(wand);
    let mut ask = |prefix: usize| {
        let prefix = "p".repeat(prefix);
        let q = sim.safe_qbuf_observe(
            &prefix,
            "?",
            wand,
            &|o, l| objnam::yname(o, whose, l),
            Some(&|o, l| objnam::ysimple_name(o, whose, l)),
            "it",
        );
        assert!(q.len() <= 127, "{q}");
        q.trim_start_matches('p').to_string()
    };
    let full = "your wand called abcdefghijklmnop named ABCDEFGHIJKLMNOPQRST?";
    let called = "your wand called abcdefgh... named ABCDEFGHIJKLMNOPQRST?";
    let named = "your wand called abcdefghijklmnop named ABCDEFGH...?";
    let both = "your wand called abcdefgh... named ABCDEFGH...?";
    let simple = format!("your {look} wand?");
    // the longest prefix each leaves room for, and one more
    let room = |s: &str| 127 - s.len();
    assert_eq!(ask(0), full);
    assert_eq!(ask(room(full)), full);
    assert_eq!(ask(room(full) + 1), called);
    assert_eq!(ask(room(called)), called);
    assert_eq!(ask(room(called) + 1), named);
    assert_eq!(ask(room(named)), named);
    assert_eq!(ask(room(named) + 1), both);
    assert_eq!(ask(room(both)), both);
    assert_eq!(ask(room(both) + 1), simple);
    assert_eq!(ask(room(&simple)), simple);
    assert_eq!(ask(room(&simple) + 1), "it?");
    assert_eq!(ask(124), "it?");
    // no room even for that: the end is cut off
    assert_eq!(ask(125), "it");
    assert_eq!(ask(126), "i");
    assert_eq!(ask(130), "");
}
