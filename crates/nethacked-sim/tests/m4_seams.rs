//! M4's seams (card X1): the object state, the per-game object classes, the
//! new actions and the calls of `oinit`.
use nethacked_arena::{ItemLocation, ObjState};
use nethacked_data::{create_item_record, item_descr, objclass, ItemKindId as K, Material, ObjIdx};
use nethacked_i18n::{Locale, Messages};
use nethacked_sim::obj_classes::ObjClasses;
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};

fn world() -> SimulationWorld {
    SimulationWorld::new_with_seed(9)
}

fn dagger(sim: &mut SimulationWorld) -> nethacked_arena::ItemId {
    let rec = create_item_record(K::DAGGER, ItemLocation::Limbo, Buc::Uncursed);
    sim.arena.spawn_item(rec)
}

#[test]
fn staged_object_is_fully_known() {
    // The direct constructors make staged objects: every knowledge bit set.
    let rec = create_item_record(K::POT_SLEEPING, ItemLocation::Limbo, Buc::Cursed);
    let o = &rec.obj;
    assert!(o.known && o.dknown && o.bknown && o.rknown && o.cknown && o.lknown);
    assert_eq!(*o, ObjState::default());
    // the starting kit is what C's ini_inv_adjust_obj knows of it: cknown and
    // lknown are a container's
    let sim = world();
    let pack = sim.arena.items_carried_by(sim.player_id);
    assert!(!pack.is_empty());
    for id in pack {
        let o = &sim.arena.items[id].obj;
        assert!(o.dknown && o.bknown && o.rknown && !o.cknown && !o.lknown);
    }
    // an egg's species is not a corpse's
    assert!(!rec.is_corpse() && rec.obj.corpsenm.is_none());
}

#[test]
fn greatest_erosion_is_the_larger_kind() {
    // C obj.h greatest_erosion: max(oeroded, oeroded2).
    let mut sim = world();
    let id = dagger(&mut sim);
    assert_eq!(sim.greatest_erosion(id), 0);
    sim.arena.items[id].erosion = 2;
    assert_eq!(sim.greatest_erosion(id), 2);
    sim.arena.items[id].obj.oeroded2 = 3;
    assert_eq!(sim.greatest_erosion(id), 3);
    sim.arena.items[id].erosion = 3;
    sim.arena.items[id].obj.oeroded2 = 1;
    assert_eq!(sim.greatest_erosion(id), 3);
}

#[test]
fn armor_class_reads_the_greatest_erosion() {
    // C ARM_BONUS (hack.h) takes greatest_erosion: the second kind costs a point too.
    let mut sim = world();
    let before = sim.compute_hero_ac();
    let armor: Vec<_> = sim
        .arena
        .items_carried_by(sim.player_id)
        .into_iter()
        .filter(|&id| sim.arena.items[id].class == nethacked_types::ItemClass::Armor)
        .collect();
    assert!(!armor.is_empty(), "the kit has armor");
    for id in armor {
        sim.arena.items[id].obj.oeroded2 = 1;
    }
    assert!(sim.compute_hero_ac() > before);
}

#[test]
fn unshuffled_looks_are_generated_descriptions() {
    let mut sim = world();
    sim.objects = ObjClasses::new(&sim.ruleset); // as before init_objects
    for kind in K::all() {
        assert_eq!(sim.oc_descr(kind), item_descr(kind), "{kind:?}");
    }
    for idx in ObjIdx::all() {
        assert_eq!(sim.oc_descr_at(idx), objclass(idx).descr, "{idx:?}");
        assert!(sim.oc_name_known_at(idx));
        assert!(!sim.oc_encountered_at(idx));
        assert_eq!(sim.oc_uname_at(idx), None);
        assert_eq!(sim.oc_color_at(idx), objclass(idx).color);
        assert_eq!(sim.oc_material_at(idx), objclass(idx).material);
        assert_eq!(sim.oc_tough_at(idx), objclass(idx).tough);
    }
    // the readers: a dagger is iron
    assert_eq!(sim.oc_material(K::DAGGER), Material::Iron);
    assert_eq!(
        sim.wan_nothing_dir(),
        objclass(K::WAN_NOTHING.obj_index()).dir
    );
}

#[test]
fn discover_all_leaves_nothing_unknown() {
    let mut sim = world();
    sim.set_oc_name_known(K::SCR_IDENTIFY, false);
    assert!(!sim.oc_name_known(K::SCR_IDENTIFY));
    sim.discover_all();
    for idx in sim.objects.indices() {
        assert!(
            sim.oc_name_known_at(idx) && sim.oc_encountered_at(idx),
            "{idx:?}"
        );
    }
}

#[test]
fn new_actions_say_not_yet_and_take_no_time() {
    let actions = [
        ActionAst::DropCount { item: 0, count: 2 },
        ActionAst::PickUpSome {
            picks: vec![(0, 1)],
        },
        ActionAst::CallType {
            item: 0,
            name: "x".into(),
        },
        ActionAst::NameItem {
            item: 0,
            name: "x".into(),
        },
        ActionAst::CallFloor {
            name: "x".into(),
            at: None,
        },
        ActionAst::RenameDiscovery {
            obj: 3,
            name: "x".into(),
        },
        ActionAst::Adjust {
            from: 'a',
            to: 'b',
            count: None,
        },
    ];
    let not_yet = Messages::not_yet(Locale::En);
    for action in actions {
        let mut sim = world();
        let (turn, energy) = (sim.scheduler.turn, sim.scheduler.hero_energy);
        let events = sim.step_player_action(action.clone());
        assert!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::LogMessage { text } if text == not_yet)),
            "{action:?}: {events:?}"
        );
        assert_eq!(
            (sim.scheduler.turn, sim.scheduler.hero_energy),
            (turn, energy),
            "{action:?}"
        );
    }
}

#[test]
fn state_round_trips_through_save() {
    let mut sim = world();
    let id = dagger(&mut sim);
    {
        let o = &mut sim.arena.items[id].obj;
        o.o_id = 41;
        o.known = false;
        o.bknown = false;
        o.oeroded2 = 2;
        o.greased = true;
        o.age = -3;
        o.invlet = 'q';
        o.oname = Some("Sting".into());
        o.corpsenm = Some(nethacked_arena::CorpseSpecies::Vanilla("NEWT".into()));
    }
    sim.set_oc_uname(K::SCR_IDENTIFY, Some("papers".into()));
    sim.set_oc_name_known(K::POT_SLEEPING, false);
    sim.set_oc_descr_idx(K::POT_SLEEPING, K::POT_WATER.obj_index());
    sim.set_oc_prob(K::ARROW, 7);
    sim.set_wan_nothing_dir(2);
    sim.set_disco(
        nethacked_types::ItemClass::Scroll,
        vec![K::SCR_IDENTIFY.obj_index()],
    );
    sim.ident = 17;
    let json = serde_json::to_string(&sim).unwrap();
    let back: SimulationWorld = serde_json::from_str(&json).unwrap();
    assert_eq!(back.arena.items[id].obj, sim.arena.items[id].obj);
    assert_eq!(back.objects, sim.objects);
    assert_eq!(back.ident, 17);
    assert_eq!(back.oc_uname(K::SCR_IDENTIFY), Some("papers"));
    assert_eq!(back.oc_descr(K::POT_SLEEPING), item_descr(K::POT_WATER));
    // C newgame: svc.context.ident = 2, the first kit object's number
    let first = world();
    let pack = first.arena.items_carried_by(first.player_id);
    let ids = pack.iter().map(|id| first.arena.items[*id].obj.o_id);
    assert_eq!(ids.min(), Some(2));
}

#[test]
fn oinit_runs_on_a_new_level_and_on_a_return() {
    let mut sim = world();
    // the most valuable gem has no chance this high: oinit puts the 0 back
    let first_gem = K::DILITHIUM_CRYSTAL.obj_index();
    sim.set_oc_prob_at(first_gem, 99);
    let down = sim.level.stairs_down;
    sim.arena.actors.get_mut(sim.player_id).unwrap().coord = down;
    sim.step_player_action(ActionAst::Descend); // a new level
    assert_eq!((sim.depth, sim.oc_prob_at(first_gem)), (2, 0));
    sim.set_oc_prob_at(first_gem, 99);
    sim.step_player_action(ActionAst::Ascend); // the cached level
    assert_eq!((sim.depth, sim.oc_prob_at(first_gem)), (1, 0));
}
