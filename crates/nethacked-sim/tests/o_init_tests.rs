//! M4 I1: the shuffle of looks (C o_init.c `init_objects`, `shuffle_all`),
//! against the `init_objects` step of the startup traces.

use nethacked_arena::ItemLocation;
use nethacked_data::{item_color, objclass, ItemKindId as K, Material, ObjIdx};
use nethacked_sim::obj_classes::ObjClasses;
use nethacked_sim::oracle::{self, probe_field, Draw, Trace, TraceEvent};
use nethacked_sim::{Buc, SimulationWorld};
use nethacked_types::ItemClass;

/// `MAXOCLASSES`: C's generic objects come before the first real one, and
/// have no [`ObjIdx`].
const GENERIC: u16 = 18;

/// The draws of one step of a startup trace.
fn step_draws(t: &Trace, step: &str) -> Vec<Draw> {
    let is_step = |e: &TraceEvent| matches!(e, TraceEvent::Step { name, .. } if name == step);
    let at = t.events.iter().position(is_step).unwrap();
    let body = t.events[at + 1..].iter();
    let draw = |e: &TraceEvent| match e {
        TraceEvent::Rng(d) => Some(d.clone()),
        _ => None,
    };
    body.take_while(|e| !matches!(e, TraceEvent::Step { .. }))
        .filter_map(draw)
        .collect()
}

/// The C name of a material, as the probe prints it (`materialnm[]`).
fn material_name(m: Material) -> String {
    match m {
        Material::NoMaterial => "mysterious".into(),
        Material::Veggy => "organic".into(),
        Material::Wood => "wooden".into(),
        Material::Mineral => "stone".into(),
        m => format!("{m:?}").to_lowercase(),
    }
}

fn unshuffled(seed: u64) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(seed);
    w.objects = ObjClasses::new(&w.ruleset);
    w
}

/// Every object's look: description, color, material and toughness.
fn looks(w: &SimulationWorld) -> Vec<(Option<&'static str>, u8, Material, bool)> {
    let look = |i| {
        (
            w.oc_descr_at(i),
            w.oc_color_at(i),
            w.oc_material_at(i),
            w.oc_tough_at(i),
        )
    };
    ObjIdx::all().map(look).collect()
}

#[test]
fn init_objects_replays_the_startup_traces() {
    for name in ["startup-valkyrie-01", "startup-wizard-01"] {
        let t = oracle::load(name);
        let mut w = unshuffled(1);
        w.attach_tape(step_draws(&t, "init_objects"));
        w.init_objects();
        assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
        let mut seen = 0;
        for p in oracle::probes(&t) {
            let Some(rest) = p.strip_prefix("type ") else {
                continue;
            };
            let otyp: u16 = rest.split(' ').next().unwrap().parse().unwrap();
            let Some(idx) = otyp.checked_sub(GENERIC).map(ObjIdx) else {
                continue;
            };
            let field = |k: &str| probe_field(&p, k).unwrap();
            assert_eq!(w.oc_descr_at(idx).unwrap_or(""), field("descr"), "{p}");
            assert_eq!(w.oc_color_at(idx).to_string(), field("color"), "{p}");
            assert_eq!(material_name(w.oc_material_at(idx)), field("material"));
            assert_eq!(u8::from(w.oc_tough_at(idx)).to_string(), field("tough"));
            seen += 1;
        }
        assert_eq!(seen, ObjIdx::COUNT, "{name}");
    }
}

#[test]
fn same_seed_same_looks() {
    let (a, b) = (
        SimulationWorld::new_with_seed(7),
        SimulationWorld::new_with_seed(7),
    );
    assert_eq!(looks(&a), looks(&b));
    assert_eq!(a.wan_nothing_dir(), b.wan_nothing_dir());
}

#[test]
fn two_seeds_differ() {
    let a = SimulationWorld::new_with_seed(7);
    let b = SimulationWorld::new_with_seed(8);
    assert_ne!(looks(&a), looks(&b));
}

#[test]
fn known_names_keep_their_look() {
    // C shuffle skips a type whose name is known; init_objects knows
    // exactly the types without a description.
    let mut w = unshuffled(3);
    w.init_objects();
    for idx in ObjIdx::all() {
        let c = objclass(idx);
        assert_eq!(w.oc_name_known_at(idx), c.descr.is_none(), "{idx:?}");
        if w.oc_name_known_at(idx) {
            assert_eq!(w.oc_descr_at(idx), None);
            assert_eq!(w.oc_color_at(idx), c.color);
            assert_eq!(w.oc_material_at(idx), c.material);
        }
    }
    // outside the ranges: water, the mail scroll, blank paper, dwarvish boots
    let fixed = [
        K::POT_WATER,
        K::SCR_MAIL,
        K::SCR_BLANK_PAPER,
        K::SPE_BLANK_PAPER,
        K::AMULET_OF_YENDOR,
        K::IRON_SHOES,
        K::DIAMOND,
    ];
    for kind in fixed {
        assert_eq!(w.oc_descr(kind), objclass(kind.obj_index()).descr);
    }
    // the shuffle only moves looks around: each class keeps its set
    let set = |look: &dyn Fn(ObjIdx) -> Option<&'static str>| {
        let in_class = ObjIdx::all().filter(|i| objclass(*i).class == ItemClass::Potion);
        let mut v: Vec<_> = in_class.map(look).collect();
        v.sort();
        v
    };
    assert_eq!(
        set(&|i| w.oc_descr_at(i)),
        set(&|i| objclass(i).descr),
        "potions"
    );
}

#[test]
fn looks_survive_save_and_restore() {
    let w = SimulationWorld::new_with_seed(12);
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(back.objects, w.objects);
    assert_eq!(looks(&back), looks(&w));
}

#[test]
fn objdescr_is_compares_the_games_look() {
    let mut w = SimulationWorld::new_with_seed(12);
    let at = ItemLocation::CarriedBy(w.player_id);
    let item = w
        .ruleset
        .create_item_record_by_id(K::RIN_WARNING, at, Buc::Uncursed);
    let id = w.arena.spawn_item(item.unwrap());
    let look = w.oc_descr(K::RIN_WARNING).unwrap();
    assert!(w.objdescr_is(id, look));
    assert!(!w.objdescr_is(id, "no such look"));
    w.set_oc_descr_idx(K::RIN_WARNING, K::RIN_FREE_ACTION.obj_index());
    let other = objclass(K::RIN_FREE_ACTION.obj_index()).descr.unwrap();
    assert!(w.objdescr_is(id, other));
}

#[test]
fn floor_color_follows_the_look() {
    let mut w = SimulationWorld::new_with_seed(12);
    let here = w.hero_coord();
    for id in w.arena.items_at_floor(here) {
        w.arena.destroy_item(id);
    }
    // a potion and a spellbook whose look has another color than their type's
    let recolored = |kind: &K| {
        matches!(
            objclass(kind.obj_index()).class,
            ItemClass::Potion | ItemClass::Spellbook
        ) && w.oc_color(*kind) != item_color(*kind)
    };
    let kinds: Vec<K> = K::all().filter(recolored).collect();
    assert!(kinds.len() > 10);
    for kind in kinds {
        let floor = ItemLocation::Floor(here);
        let item = w
            .ruleset
            .create_item_record_by_id(kind, floor, Buc::Uncursed);
        let id = w.arena.spawn_item(item.unwrap());
        let (_, color) = w.floor_object_glyphs()[&here];
        assert_eq!(color, w.oc_color(kind), "{kind:?}");
        w.arena.destroy_item(id);
    }
}
