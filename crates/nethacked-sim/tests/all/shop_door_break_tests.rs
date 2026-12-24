//! Card S2: a ray, a blast or a monster's wand of striking breaks a door (C zap.c
//! `zap_over_floor` and `dobuzz`, explode.c `explode`, muse.c `mbhit`, lock.c `doorlock`),
//! and what the shopkeeper of `shk_keeper_tests` makes of it. The tapes hold every draw of C.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{create_item_record, create_monster_record};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{DoorState, SimulationWorld, Tile};
use nethacked_types::{Buc, Coord};

use super::shk_keeper_tests::{keeper_at_post, said, DOOR};

/// The kinds of a ray: ZT_WAND(x) x, ZT_SPELL(x) 10 + x (zap.c:46-66); a monster's
/// BZ_M_WAND(x) -30 - x, BZ_M_BREATH(x) -20 - x (hack.h:1488-1490).
const FIRE: i32 = 1;
const COLD: i32 = 2;
const DEATH: i32 = 4;
const LIGHTNING: i32 = 5;

/// pay_for_damage's `!rn2(50)` (shk.c:5297): the shopkeeper does not just pursue her.
const HE_ASKS: (&str, i64, i64) = ("rn2", 50, 1);
/// `makeknown` exercises her wisdom (o_init.c:483).
const LEARNS: (&str, i64, i64) = ("rn2", 19, 0);

const OUTSIDE: Coord = Coord::new_unchecked(21, 7);

/// The draws of a call in C's order: function, argument, result.
fn tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |(func, arg, result): &(&str, i64, i64)| nethacked_sim::oracle::Draw {
        func: (*func).into(),
        args: vec![*arg],
        result: *result,
        site: String::new(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

fn door(state: DoorState, trapped: bool) -> Tile {
    Tile::Door { state, trapped }
}

/// The hero stands at `at`, out of the shop, whose door is shut.
fn shut_out(at: Coord) -> (SimulationWorld, ActorId) {
    let (mut w, shk) = keeper_at_post();
    let hero = w.player_id;
    for x in 20..=22 {
        for y in 7..=8 {
            w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    w.arena.actors[hero].coord = at;
    w.hero_rooms.ushops = [0; 5];
    w.player_gold = 1000;
    w.level.set_tile(DOOR, door(DoorState::Closed, false));
    w.vision_recalc();
    (w, shk)
}

/// The cost of the only damage of the shop, which is at its door.
fn door_cost(w: &SimulationWorld) -> i64 {
    let [d] = &w.level.damagelist[..] else {
        panic!("{:?}", w.level.damagelist);
    };
    assert_eq!(d.place, DOOR);
    d.cost
}

fn asked(w: &SimulationWorld) -> Option<String> {
    w.pending_question().map(|q| q.text)
}

/// A ray of `kind` from the square below the door up into it: C draws its range, `rn1(7,7)`,
/// and the door takes all of it; then `after`.
fn ray_at_the_door(w: &mut SimulationWorld, kind: i32, after: &[(&str, i64, i64)]) -> Vec<String> {
    let mut events = Vec::new();
    tape(w, &[&[("rn2", 7, 3)], after].concat());
    w.buzz(kind, 6, OUTSIDE, 0, -1, &mut events);
    assert_eq!(w.tape_left(), 0);
    said(&events)
}

// C: zap.c:5409-5476, 5028
#[test]
fn the_hero_pays_for_the_door_her_ray_breaks() {
    let rays = [
        (FIRE, DoorState::NoDoor, "The door is consumed in flames!"),
        (COLD, DoorState::NoDoor, "The door freezes and shatters!"),
        (LIGHTNING, DoorState::Broken, "The door splinters!"),
    ];
    for (kind, state, line) in rays {
        let (mut w, _) = shut_out(OUTSIDE);
        let lines = ray_at_the_door(&mut w, kind, &[HE_ASKS]);
        assert_eq!(lines[0], line);
        assert_eq!(*w.level.get_tile(DOOR), door(state, false));
        assert_eq!(door_cost(&w), 400); // SHOP_DOOR_COST, shk.h
        let asked = asked(&w).expect("the bill");
        assert!(asked.contains("You did 400 zorkmids worth of damage!"));
    }
}

// C: zap.c:5429, "death spells/wands don't disintegrate"
#[test]
fn a_death_ray_leaves_the_door_but_a_breath_does_not() {
    let (mut w, _) = shut_out(OUTSIDE);
    let absorbed = ["The door absorbs your bolt!"];
    assert_eq!(ray_at_the_door(&mut w, DEATH, &[]), absorbed);
    assert!(w.level.damagelist.is_empty() && asked(&w).is_none());
    let lines = ray_at_the_door(&mut w, -20 - DEATH, &[]);
    assert_eq!(lines, ["The door disintegrates!"]);
    assert_eq!(door_cost(&w), 0);
}

// C: zap.c:5470, 5478-5486
#[test]
fn a_monsters_ray_breaks_the_door_at_no_cost_to_the_hero() {
    let blind = |w: &mut SimulationWorld| {
        w.hero.afflictions.transient.blinded = 50;
        w.vision_recalc();
    };
    let rays = [
        (FIRE, "You smell smoke."),
        (COLD, "You hear a deep cracking sound."),
        (LIGHTNING, "You hear crackling."),
    ];
    for (kind, line) in rays {
        let (mut w, _) = shut_out(Coord::new_unchecked(22, 8));
        blind(&mut w);
        assert_eq!(ray_at_the_door(&mut w, -30 - kind, &[]), [line]);
        assert_eq!(door_cost(&w), 0);
        assert!(asked(&w).is_none());
    }
}

// C: zap.c:5465
#[test]
fn a_door_that_is_no_shops_is_only_broken() {
    let (mut w, _) = shut_out(OUTSIDE);
    let far = Coord::new_unchecked(40, 10);
    w.level.set_tile(far, door(DoorState::Locked, true));
    tape(&mut w, &[("rn2", 7, 3)]);
    let from = Coord::new_unchecked(39, 10);
    w.buzz(FIRE, 6, from, 1, 0, &mut Vec::new());
    assert_eq!(w.tape_left(), 0);
    assert_eq!(*w.level.get_tile(far), door(DoorState::NoDoor, false));
    assert!(w.level.damagelist.is_empty() && asked(&w).is_none());
}

// C: explode.c:481, 681
#[test]
fn the_hero_pays_for_the_door_her_blast_breaks() {
    for (kind, cost, billed) in [(10 + FIRE, 400, true), (-10 - FIRE, 0, false)] {
        let (mut w, _) = shut_out(Coord::new_unchecked(20, 7));
        tape(&mut w, if billed { &[HE_ASKS] } else { &[] });
        let mut events = Vec::new();
        w.explode(Coord::new_unchecked(22, 7), kind, 10, 0, 1, &mut events);
        assert_eq!(w.tape_left(), 0);
        let burnt = "The door is consumed in flames!".to_string();
        assert!(said(&events).contains(&burnt), "{:?}", said(&events));
        assert_eq!(door_cost(&w), cost);
        assert_eq!(asked(&w).is_some(), billed);
    }
}

/// An orc below the door, beside the hero, zaps striking at where it takes her to be, in the
/// shop: what is said. C draws the range, `rn1(8, 6)`, then `after`.
fn orc_strikes(w: &mut SimulationWorld, shk: ActorId, after: &[(&str, i64, i64)]) -> Vec<String> {
    w.arena.actors[shk].coord = Coord::new_unchecked(23, 3); // out of the wand's way
                                                             // and so is the stock, which it would try to break
    let in_way = |at: &ItemLocation| matches!(at, ItemLocation::Floor(c) if c.x == OUTSIDE.x);
    w.arena.items.retain(|_, item| !in_way(&item.location));
    let orc = create_monster_record(M::HILL_ORC, OUTSIDE, &mut w.rng.clone());
    let orc = w.arena.spawn_actor(orc);
    let m = &mut w.arena.actors[orc].mon;
    (m.mux, m.muy) = (21, 4);
    let rec = create_item_record(K::WAN_STRIKING, ItemLocation::CarriedBy(orc), Buc::Uncursed);
    let wand = w.arena.spawn_item(rec);
    w.arena.items[wand].enchantment = 4;
    w.attack.muse.has_offense = 7; // MUSE_WAN_STRIKING, muse.c:1278
    w.attack.muse.offensive = Some(wand);
    tape(w, &[&[("rn2", 8, 0)], after].concat());
    let mut events = Vec::new();
    w.use_offensive(orc, &mut events);
    assert_eq!(w.tape_left(), 0);
    said(&events)
}

// C: muse.c:1787-1803, lock.c:1190-1265
#[test]
fn a_monsters_wand_of_striking_breaks_the_door() {
    let (mut w, shk) = shut_out(Coord::new_unchecked(20, 7));
    assert!(!w.oc_name_known(K::WAN_STRIKING));
    let lines = orc_strikes(&mut w, shk, &[LEARNS]);
    assert_eq!(lines.last().unwrap(), "The door crashes open!");
    assert_eq!(*w.level.get_tile(DOOR), door(DoorState::Broken, false));
    assert_eq!(door_cost(&w), 0);
    assert!(asked(&w).is_none());
    assert!(w.oc_name_known(K::WAN_STRIKING), "she saw the zap");
}

// C: lock.c:1192-1226: the trap leaves no door (D_NODOOR), which muse.c:1799 does not count
#[test]
fn a_trapped_door_goes_off_under_the_wand() {
    let (mut w, shk) = shut_out(Coord::new_unchecked(20, 7));
    w.level.set_tile(DOOR, door(DoorState::Locked, true));
    w.vision_recalc();
    let lines = orc_strikes(&mut w, shk, &[LEARNS]);
    assert_eq!(lines.last().unwrap(), "KABOOM!!  You see a door explode.");
    assert_eq!(*w.level.get_tile(DOOR), door(DoorState::NoDoor, false));
    assert_eq!(door_cost(&w), 0);
}

// C: lock.c:1111-1126; muse.c:1807 stops at `ltyp`, the secret door that it was
#[test]
fn a_secret_door_appears_and_breaks() {
    let (mut w, shk) = shut_out(Coord::new_unchecked(20, 7));
    w.level.set_tile(
        DOOR,
        Tile::SecretDoor {
            locked: false,
            trapped: false,
        },
    );
    w.vision_recalc();
    let lines = orc_strikes(&mut w, shk, &[LEARNS]);
    let two = ["A door appears in the wall!", "The door crashes open!"];
    assert_eq!(lines[lines.len() - 2..], two);
    assert_eq!(*w.level.get_tile(DOOR), door(DoorState::Broken, false));
    assert_eq!(w.attack.bhitpos, Some(OUTSIDE));
}
