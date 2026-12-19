//! P2: a pet's turn (C dogmove.c `dog_move`, `dog_goal`, `dog_invent`,
//! `dog_eat`, `dog_hunger`).

use std::collections::BTreeMap;

use nethacked_arena::ItemLocation;
use nethacked_sim::oracle::{replay_calls, stub_call, CallArgs, CallOutcome};
use nethacked_sim::SimulationWorld;

#[path = "support/replay_traces.rs"]
mod replay_traces;
use replay_traces::{traces_of, unknown_traps};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// C's floor list `fobj` is newest first: `place_object` puts an object at
/// its head (mkobj.c place_object). The loader puts the objects of a level on
/// the floor square by square, so the replay of a trace keeps the order
/// itself. At the first call it is the order of `o_id`, which is C's for
/// objects that never moved, each pile in C's order (an object is newer than
/// those under it). At each later call an object that lies where it did not
/// lie at the call before (dropped, moved or made since) is newer than every
/// object that stayed. `dog_goal` walks that list.
#[derive(Default)]
struct Fobj {
    /// The `o_id`s on the floor, oldest first.
    order: Vec<u32>,
    /// Where each lay at the call before.
    at: BTreeMap<u32, (usize, usize)>,
}

impl Fobj {
    fn relink(&mut self, w: &mut SimulationWorld) {
        let mut piles: BTreeMap<(usize, usize), Vec<_>> = BTreeMap::new();
        for (id, i) in w.arena.items.iter() {
            if let ItemLocation::Floor(c) = i.location {
                piles.entry((c.x, c.y)).or_default().push(id);
            }
        }
        let (mut keyed, mut now) = (Vec::new(), BTreeMap::new());
        for (xy, _) in piles {
            let c = nethacked_sim::Coord::new_unchecked(xy.0, xy.1);
            let mut newest = 0;
            // from the bottom of the pile up
            for (n, id) in w.arena.items_at_floor(c).into_iter().rev().enumerate() {
                let o_id = w.arena.items[id].obj.o_id;
                newest = newest.max(o_id);
                keyed.push(((newest, n), o_id));
                now.insert(o_id, (id, xy));
            }
        }
        keyed.sort_by_key(|(key, _)| *key);
        let at = std::mem::take(&mut self.at);
        let stayed = |o: &u32| at.get(o) == now.get(o).map(|(_, xy)| xy);
        self.order.retain(stayed);
        let placed: Vec<u32> = (keyed.iter().map(|(_, o)| *o))
            .filter(|o| !self.order.contains(o))
            .collect();
        self.order.extend(placed);
        self.at = now.iter().map(|(o, (_, xy))| (*o, *xy)).collect();
        for o in &self.order {
            let (id, (x, y)) = now[o];
            let c = nethacked_sim::Coord::new_unchecked(x, y);
            w.arena.set_location(id, ItemLocation::Floor(c));
        }
    }
}

/// Why a call of `t` may differ: C's pet avoids a trap of a type the engine
/// does not have, which the loader leaves out (M6).
fn excuse(t: &nethacked_sim::oracle::Trace, d: &nethacked_sim::oracle::CallDiff) -> bool {
    let trap_draw = d
        .diffs
        .first()
        .is_some_and(|x| x.text.contains("dog_move dogmove.c:1206"));
    trap_draw && !unknown_traps(t).is_empty()
}

/// Every `dog_move` of the traces (and the `dog_goal`, `dog_invent`,
/// `dog_eat` and `dogfood` inside): each agrees, enters a stub of another
/// card, or meets a trap the engine does not have.
#[test]
fn every_dog_move_of_the_traces() {
    let (mut calls, mut agreed, mut bad) = (0, 0, Vec::new());
    let mut held: BTreeMap<String, usize> = BTreeMap::new();
    for (name, t) in traces_of("dog_move") {
        let mut fobj = Fobj::default();
        let dog_move = |w: &mut SimulationWorld, a: &CallArgs| -> CallOutcome {
            fobj.relink(w);
            stub_call("dog_move")(w, a)
        };
        let r = replay_calls(&t, "dog_move", dog_move);
        (calls, agreed) = (calls + r.calls, agreed + r.agreed);
        for (stub, c) in &r.entered {
            *held.entry(stub.clone()).or_default() += c.len();
        }
        let odd = r.differed.iter().filter(|d| !excuse(&t, d));
        bad.extend(odd.map(|d| format!("{name}: call {}: {:?}", d.call, d.diffs)));
    }
    println!("dog_move: {calls} calls, {agreed} agreed, held back by {held:?}");
    assert!(calls > 0);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // the stubs of other cards: M5b, D1, D2, V2 (P3's best_target and
    // pet_ranged_attk are real: a pet's fight waits for E1's passivemm, and
    // mattacku for U2's find_offensive, M1's mhitm_knockback, E1's passiveum)
    let others = [
        "passivemm",
        "find_offensive",
        "mhitm_knockback",
        "passiveum",
        "relobj",
        "mondead",
        "mondied",
        "grow_up",
        "pm_to_cham",
        "maybe_unhide_at",
    ];
    assert!(
        held.keys().all(|k| others.contains(&k.as_str())),
        "{held:?}"
    );
}

// ---- the turns of a pet, in the room of `walk` ----

#[path = "support/walk.rs"]
mod walk;
use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::oracle::Draw;
use nethacked_sim::{Buc, Coord, GameEvent};
use nethacked_types::Locale;
use nethacked_types::{DoorState, Tile};
use rand::SeedableRng;
use walk::{at, drop_at, room, HERO};

/// A tame `species` with its extension at `c`.
fn pet(w: &mut SimulationWorld, species: M, c: Coord) -> ActorId {
    let mon = walk::spawn(w, species, c);
    let m = &mut w.arena.actors[mon];
    (m.is_tame, m.tameness) = (false, 0);
    w.newedog(mon);
    w.initedog(mon, true);
    mon
}

fn lines(ev: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    ev.iter().filter_map(text).collect()
}

fn draw(func: &str, arg: i64, result: i64, site: &str) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: site.into(),
    }
}

/// An object on the floor that the hero knows nothing of.
fn drop_unknown(w: &mut SimulationWorld, c: Coord, kind: K) -> nethacked_arena::ItemId {
    let id = drop_at(w, c, kind);
    let o = &mut w.arena.items[id].obj;
    (o.known, o.bknown) = (false, false);
    id
}

fn english_room() -> SimulationWorld {
    let mut w = room();
    w.set_locale(Locale::En);
    w
}

// C: dogmove.c dog_invent (dogmove.c:416-470)
#[test]
fn a_dog_fetches_and_drops_near_its_master() {
    let mut w = english_room();
    let here = at(HERO.0 + 3, HERO.1);
    let dog = pet(&mut w, M::LITTLE_DOG, here);
    w.arena.actors[dog].mon.edog.as_mut().unwrap().apport = 10;
    let dagger = drop_unknown(&mut w, here, K::DAGGER);
    let mut ev = Vec::new();
    // dogfood draws obj_resists; rn2(20) < apport + 3; rn2(udist) is not 0
    w.attach_tape(vec![
        draw("rn2", 100, 50, "obj_resists zap.c:1469"),
        draw("rn2", 20, 5, "dog_invent dogmove.c:446"),
        draw("rn2", 9, 4, "dog_invent dogmove.c:447"),
    ]);
    assert_eq!(w.dog_invent(dog, 9, &mut ev), 0);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(lines(&ev), ["The little dog picks up a dagger."]);
    assert_eq!(w.minvent(dog), [dagger]);
    // next to her it drops it: rn2(udist + 1) is 0, rn2(10) < apport
    w.arena.actors[dog].coord = at(HERO.0 + 1, HERO.1);
    w.scheduler.turn = 40;
    w.take_entered_stubs();
    w.attach_tape(vec![
        draw("rn2", 2, 0, "dog_invent dogmove.c:418"),
        draw("rn2", 10, 3, "dog_invent dogmove.c:419"),
    ]);
    let mut ev = Vec::new();
    w.dog_invent(dog, 1, &mut ev);
    assert_eq!(w.tape_left(), 0);
    // relobj(mtmp, minvis, TRUE) lets go of the droppables (steal.c:892),
    // each with its line (steal.c:836)
    assert!(!w.take_entered_stubs().contains(&"relobj"));
    assert_eq!(lines(&ev), ["The little dog drops a dagger."]);
    assert!(w.minvent(dog).is_empty());
    let floor = w.arena.items_at_floor(at(HERO.0 + 1, HERO.1));
    assert_eq!(floor, [dagger]);
    let edog = w.arena.actors[dog].mon.edog.clone().unwrap();
    assert_eq!((edog.apport, edog.dropdist, edog.droptime), (9, 1, 40));
}

// C: dogmove.c dog_goal (dogmove.c:527-575)
#[test]
fn a_hungry_dog_goes_for_food_before_its_master() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 3, HERO.1));
    let tripe = at(HERO.0 + 6, HERO.1);
    drop_at(&mut w, tripe, K::TRIPE_RATION);
    let goal = w.dog_goal(dog, false, 9, false).expect("a goal");
    assert_eq!((goal.at.x as usize, goal.at.y as usize), (tripe.x, tripe.y));
    assert_eq!(goal.appr, 1);
    let mut ev = Vec::new();
    w.dog_move(dog, false, &mut ev);
    assert_eq!(
        w.arena.actors[dog].coord,
        at(HERO.0 + 4, HERO.1),
        "a step to the food"
    );
}

// C: dogmove.c dog_move (dogmove.c:1288-1310)
#[test]
fn a_dog_steps_reluctantly_on_a_cursed_thing() {
    let mut w = english_room();
    // a corridor: the dog's only way is over the dagger
    for x in 5..=30 {
        for y in 5..=15 {
            if y != HERO.1 || x < 8 {
                w.level.set_tile(at(x, y), Tile::Stone);
            }
        }
    }
    let dog = pet(&mut w, M::LITTLE_DOG, at(8, HERO.1));
    let dagger = drop_unknown(&mut w, at(9, HERO.1), K::DAGGER);
    w.arena.items[dagger].buc = Buc::Cursed;
    w.update_memory();
    let mut ev = Vec::new();
    assert_eq!(
        w.dog_move(dog, false, &mut ev),
        nethacked_sim::mon_types::MMove::Moved
    );
    assert_eq!(w.arena.actors[dog].coord, at(9, HERO.1));
    assert_eq!(
        lines(&ev),
        ["Your little dog steps reluctantly onto a dagger."]
    );
}

// C: dogmove.c dog_hunger, dog_starve
#[test]
fn a_starving_pet_weakens_then_dies() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 2, HERO.1));
    let hungrytime = w.arena.actors[dog].mon.edog.as_ref().unwrap().hungrytime;
    let maxhp = w.arena.actors[dog].max_hp;
    let mut ev = Vec::new();
    w.scheduler.turn = (hungrytime + 500) as u64;
    assert!(!w.dog_hunger(dog, &mut ev), "not yet past DOG_WEAK");
    w.scheduler.turn += 1;
    assert!(!w.dog_hunger(dog, &mut ev));
    let m = &w.arena.actors[dog];
    assert!(m.mon.mconf);
    assert_eq!(m.max_hp, maxhp / 3);
    assert_eq!(
        m.mon.edog.as_ref().unwrap().mhpmax_penalty,
        (maxhp - maxhp / 3) as i32
    );
    assert_eq!(lines(&ev), ["The little dog is confused from hunger."]);
    w.scheduler.turn = (hungrytime + 751) as u64;
    let mut ev = Vec::new();
    assert!(w.dog_hunger(dog, &mut ev));
    assert_eq!(lines(&ev), ["The little dog starves."]);
    assert_eq!(w.arena.actors[dog].hp, 0);
}

// C: dogmove.c dog_invent, dog_eat, dog_nutrition; monmove.c m_move
#[test]
fn a_full_kitten_eats_for_its_turns() {
    let mut w = english_room();
    let here = at(HERO.0 + 2, HERO.1);
    let kitten = pet(&mut w, M::KITTEN, here);
    w.arena.actors[kitten].mon.edog.as_mut().unwrap().hungrytime = 5000; // not hungry
    drop_unknown(&mut w, here, K::TRIPE_RATION);
    let mut ev = Vec::new();
    assert_eq!(w.dog_invent(kitten, 4, &mut ev), 1);
    assert_eq!(lines(&ev), ["Your kitten eats a tripe ration."]);
    assert!(w.arena.items_at_floor(here).is_empty());
    // the delay of a tripe ration
    assert_eq!(w.arena.actors[kitten].mon.meating, 2);
    let edog = w.arena.actors[kitten].mon.edog.as_ref().unwrap();
    assert_eq!(
        edog.hungrytime,
        5000 + 200 * 6,
        "a small pet gets six times"
    );
    for left in [1, 0] {
        let done = w.m_move(kitten, false, &mut ev);
        assert_eq!(done, nethacked_sim::mon_types::MMove::Done);
        assert_eq!(w.arena.actors[kitten].mon.meating, left);
    }
}

// C: dogmove.c dog_eat -> mon.c m_consume_obj (mlevelgain: a wraith
// corpse) -> makemon.c grow_up(mtmp, NULL): rnd(8) more points and a level
// each meal; at the dog's level 4 the little dog grows up into one (makemon.c
// grow_up, "%s %s %s.")
#[test]
fn a_pet_grows_up_on_wraith_corpses() {
    let mut w = english_room();
    let here = at(HERO.0 + 2, HERO.1);
    let dog = pet(&mut w, M::LITTLE_DOG, here);
    assert_eq!(w.arena.actors[dog].level, 2);
    let mut seen = Vec::new();
    for want in [3, 4] {
        let corpse = w
            .ruleset
            .create_corpse_record("wraith", ItemLocation::Floor(here));
        let corpse = w.arena.spawn_item(corpse.unwrap());
        let max_hp = w.arena.actors[dog].max_hp;
        let mut ev = Vec::new();
        assert_eq!(w.dog_eat(dog, corpse, here, false, true, &mut ev), 1);
        seen.extend(lines(&ev));
        let m = &w.arena.actors[dog];
        assert_eq!(m.level, want);
        assert!(
            (max_hp + 1..=max_hp + 8).contains(&m.max_hp),
            "{max_hp} -> {}",
            m.max_hp
        );
    }
    assert!(
        seen.contains(&"Your little dog grows up into a dog.".to_string()),
        "{seen:?}"
    );
    let def = w.ruleset.monster_for_actor(&w.arena.actors[dog]);
    assert_eq!(def.and_then(|d| d.id), Some(M::DOG));
}

/// Whether `dog_move` attacked, over `n` games of chance.
fn attacks(w: &SimulationWorld, dog: ActorId, n: u64) -> usize {
    (0..n)
        .filter(|seed| {
            let mut w = w.clone();
            w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(*seed);
            // mattackm marks the pet as moved this turn (mhitm.c:366)
            let now = w.scheduler.turn as i64;
            w.arena.actors[dog].mon.mlstmv = now - 1;
            w.dog_move(dog, false, &mut Vec::new());
            w.arena.actors[dog].mon.mlstmv == now
        })
        .count()
}

// C: dogmove.c dog_move (dogmove.c:1105-1123)
#[test]
fn a_pet_leaves_a_stronger_monster_alone() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 2, HERO.1));
    let owlbear = walk::spawn(&mut w, M::OWLBEAR, at(HERO.0 + 3, HERO.1));
    assert_eq!(
        attacks(&w, dog, 20),
        0,
        "its level is the dog's balk or more"
    );
    w.arena.actors[owlbear].level = 1;
    assert_eq!(attacks(&w, dog, 20), 20, "a weak one is fought");
}

// C: dogmove.c dog_move (dogmove.c:1125-1136)
#[test]
fn a_pet_does_not_touch_a_floating_eye_often() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(HERO.0 + 2, HERO.1));
    walk::spawn(&mut w, M::FLOATING_EYE, at(HERO.0 + 3, HERO.1));
    let n = attacks(&w, dog, 300);
    assert!(
        (10..=50).contains(&n),
        "rn2(10) is 0 one time in ten: {n} of 300"
    );
    // a blind pet does not fear its gaze
    w.arena.actors[dog].mon.mcansee = false;
    assert_eq!(attacks(&w, dog, 20), 20);
}

// C: dogmove.c dog_goal (dogmove.c:601-631), wantdoor
#[test]
fn a_pet_in_the_next_room_comes_through_the_door() {
    let mut w = english_room();
    for y in 5..=15 {
        w.level
            .set_tile(at(18, y), Tile::Wall { horizontal: false });
    }
    let door = at(18, 14);
    w.level.set_tile(
        door,
        Tile::Door {
            state: DoorState::Open,
            trapped: false,
        },
    );
    walk::put_hero(&mut w, at(24, 14));
    let dog = pet(&mut w, M::LITTLE_DOG, at(10, 8));
    // a goal of its own was given up once (C's `ogoal.x = 0`); a new pet's
    // -1 would be taken for one (dog.c:66)
    w.arena.actors[dog].mon.edog.as_mut().unwrap().ogoal.x = 0;
    assert!(!w.couldsee(at(10, 8)));
    let udist = 14 * 14 + 6 * 6;
    let goal = w.dog_goal(dog, false, udist, false).expect("a goal");
    assert!(goal.at.x >= 18, "at the door or past it: {goal:?}");
    let edog = w.arena.actors[dog].mon.edog.as_ref().unwrap();
    assert_eq!(edog.ogoal, goal.at, "remembered for the next turn");
    // it walks there, turn after turn, and gets through
    for _ in 0..12 {
        w.dog_move(dog, false, &mut Vec::new());
    }
    assert!(
        w.arena.actors[dog].coord.x >= 18,
        "{:?}",
        w.arena.actors[dog].coord
    );
}
