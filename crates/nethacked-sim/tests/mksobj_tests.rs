//! One object of each type as C's `mksobj(otyp, TRUE, FALSE)` makes it,
//! replayed from the kit's traces, and its number and stack (C `mkobj.c`).

#[path = "support/objects.rs"]
mod objects;

use nethacked_arena::ItemLocation;
use nethacked_data::ItemKindId as K;
use nethacked_sim::oracle::{self, Draw};
use nethacked_sim::{ActionAst, SimulationWorld};

/// The containers whose contents `mkobj` makes (G2).
const WAIT_FOR_MKOBJ: [K; 6] = [
    K::LARGE_BOX,
    K::CHEST,
    K::ICE_BOX,
    K::SACK,
    K::OILSKIN_SACK,
    K::BAG_OF_HOLDING,
];

/// C `NODIR`, `IMMEDIATE` (objclass.h).
const NODIR: u8 = 1;
const IMMEDIATE: u8 = 2;

/// Makes every object of the trace from its own draws; returns how many.
fn replay(name: &str) -> usize {
    let t = oracle::load(name);
    let mut w = objects::world(&t);
    let mut made = 0;
    for object in objects::objects(&t) {
        let kind = objects::kind(&object.line);
        if WAIT_FOR_MKOBJ.contains(&kind) {
            continue;
        }
        if kind == K::WAN_NOTHING {
            // init_objects drew its direction: 11 to 15 charges are NODIR's
            let nodir = objects::num(&object.line, "spe") >= 11;
            w.set_wan_nothing_dir(if nodir { NODIR } else { IMMEDIATE });
        }
        w.ident = objects::num(&object.line, "o_id") as u32;
        w.attach_tape(object.draws);
        let id = w.mksobj(kind, true, false);
        assert_eq!(w.tape_left(), 0, "C drew more for {}", object.line);
        assert_eq!(w.arena.items[id].location, ItemLocation::Limbo);
        objects::check(&w, id, &object.line);
        made += 1;
    }
    made
}

// C: mkobj.c mksobj
// C: mkobj.c mksobj_init
// C: mkobj.c mkobj_erosions
#[test]
fn every_type_is_made_as_c_makes_it() {
    for name in ["mksobj-all-01", "mksobj-all-02", "mksobj-all-03"] {
        assert_eq!(replay(name), 440 - WAIT_FOR_MKOBJ.len(), "{name}");
    }
}

// C: mkobj.c may_generate_eroded (the hero's first inventory)
#[test]
fn the_first_move_draws_no_erosion() {
    let t = oracle::load("mksobj-all-move1");
    let erosion = |d: &Draw| d.site.starts_with("mkobj_erosions ");
    assert!(!oracle::draws(&t).iter().any(erosion));
    assert_eq!(replay("mksobj-all-move1"), 440 - WAIT_FOR_MKOBJ.len());
}

fn draw(func: &str, arg: i64, result: i64) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "test mkobj.c:0".into(),
    }
}

// C: mkobj.c mksobj (o_id before mksobj_init)
// C: mkobj.c next_ident
#[test]
fn id_is_drawn_before_init() {
    let mut w = SimulationWorld::new_with_seed(1);
    w.ident = 40;
    w.attach_tape(vec![draw("rnd", 2, 2), draw("rn2", 6, 1)]);
    let id = w.mksobj(K::FOOD_RATION, true, false);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(
        w.arena.items[id].obj.o_id, 40,
        "the counter before the draw"
    );
    assert_eq!(w.ident, 42, "and then the draw is added");
}

// C: mkobj.c mksobj_init (food: !rn2(6) makes two)
#[test]
fn food_pair_one_time_in_six() {
    for roll in 0..6 {
        let mut w = SimulationWorld::new_with_seed(1);
        w.attach_tape(vec![draw("rnd", 2, 1), draw("rn2", 6, roll)]);
        let id = w.mksobj(K::FOOD_RATION, true, false);
        let item = &w.arena.items[id];
        let pair = u32::from(roll == 0) + 1;
        assert_eq!((item.quantity, item.weight), (pair, 20 * pair), "{roll}");
    }
}

// C: mkobj.c mksobj (init 0: the plain object)
#[test]
fn a_plain_object_draws_only_its_number() {
    let mut w = SimulationWorld::new_with_seed(1);
    w.attach_tape(vec![draw("rnd", 2, 1)]);
    let id = w.mksobj(K::WAN_DIGGING, false, false);
    let item = &w.arena.items[id];
    assert_eq!((item.enchantment, item.quantity), (0, 1));
    assert!(!item.obj.known && !item.obj.dknown && !item.obj.bknown);
    assert!(!item.obj.rknown && !item.obj.cknown && !item.obj.lknown);
}

// C: mkobj.c splitobj
// C: mkobj.c nextoid (the part keeps the price of the stack)
// C: shk.c oid_price_adjustment (a number divisible by 4 costs a third more)
#[test]
fn a_stack_split_takes_its_id_from_next_ident() {
    for (seen, stack_id, next, part_id) in [
        (false, 40, 41, 44), // the stack is dearer: so must the part be
        (false, 41, 44, 45), // the stack is not
        (true, 40, 41, 41),  // an identified dagger has one price
    ] {
        let mut w = SimulationWorld::new_with_seed(1);
        let stack = w.mksobj(K::DAGGER, false, false);
        let item = &mut w.arena.items[stack];
        (item.quantity, item.weight) = (5, 50);
        (item.obj.o_id, item.obj.dknown) = (stack_id, seen);
        item.location = ItemLocation::CarriedBy(w.player_id);
        let carried = w.arena.items_carried_by(w.player_id);
        let item = carried.iter().position(|&i| i == stack).expect("carried");
        w.ident = next;
        w.step_player_action(ActionAst::WieldCount { item, count: 2 });
        let part = w.uwep().expect("the part is wielded");
        assert_ne!(part, stack);
        let part = &w.arena.items[part];
        assert_eq!(
            (part.obj.o_id, part.quantity),
            (part_id, 2),
            "{seen} {stack_id}"
        );
        assert!(w.ident > part_id, "the counter moved on");
        assert_eq!(w.arena.items[stack].obj.o_id, stack_id);
    }
}
