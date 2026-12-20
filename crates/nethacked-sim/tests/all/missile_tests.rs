//! M1: what monsters throw, shoot and spit (C mthrowu.c), the knockback of a
//! blow (uhitm.c mhitm_knockback) and the flight it starts (dothrow.c hurtle,
//! mhurtle). The calls of the traces come first; the worlds below them are the
//! cases the traces do not reach.

#[path = "support/gear.rs"]
mod gear;
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)] // only what gear takes from it is used here
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::ActionAst;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_sim::attack_state::MultiShot;
use nethacked_sim::mgear::NO_WEAPON_WANTED;
use nethacked_sim::mon_types::MAttk;
use nethacked_sim::oracle::{self, replay_calls, CallArgs, CallOutcome, CallRet, TraceEvent};
use nethacked_sim::{Buc, SimulationWorld};
use nethacked_types::{Attack, AttackType, Coord, Direction, DoorState, Tile};
use rand::SeedableRng;
use walk::at;

const THROWS: [&str; 3] = ["throw-dart", "throw-dagger", "throw-arrow"];

/// What a `call m_throw` or `call thitu` of a trace flies in: C's `gm.m_shot`
/// (the volley `monshoot` announced) and the stack the missile came from.
#[derive(Clone, Copy)]
struct Flight {
    shot: MultiShot,
    stack: u32,
}

/// The flight of each call of `function` in the trace, in order. The volley is
/// the last "throws N" or "shoots N" line; each `m_throw` is its next shot.
fn flights(t: &oracle::Trace, function: &str) -> Vec<Flight> {
    let mut cur = Flight {
        shot: MultiShot::default(),
        stack: 0,
    };
    let mut out = Vec::new();
    for e in &t.events {
        match e {
            TraceEvent::Msg(m) => {
                if let Some(shot) = volley(m) {
                    cur.shot = shot;
                }
            }
            TraceEvent::State { tag, text } if tag == "call" => {
                let mut words = text.split_whitespace();
                let name = words.next().unwrap_or_default();
                if name == "m_throw" {
                    let field = |k: &str| {
                        let w = text.split_whitespace().find(|w| w.starts_with(k));
                        w.and_then(|w| w[k.len()..].parse::<i64>().ok())
                            .unwrap_or(0)
                    };
                    cur.shot.i += 1;
                    cur.stack = field("obj=") as u32;
                }
                if name == function {
                    out.push(cur);
                }
            }
            _ => {}
        }
    }
    out
}

/// "The gnome lord throws 2 darts!": a volley of 2, not shot from a launcher.
fn volley(line: &str) -> Option<MultiShot> {
    let (s, rest) = match (line.find(" throws "), line.find(" shoots ")) {
        (Some(i), _) => (false, &line[i + 8..]),
        (_, Some(i)) => (true, &line[i + 8..]),
        _ => return None,
    };
    let word = rest.split_whitespace().next()?;
    let n = match word {
        "a" | "an" => 1,
        w => w.parse().ok()?,
    };
    Some(MultiShot { n, i: 0, o: 0, s })
}

fn item_with_oid(w: &SimulationWorld, oid: u32) -> Option<ItemId> {
    w.arena
        .items
        .iter()
        .find(|(_, r)| r.obj.o_id == oid)
        .map(|(id, _)| id)
}

/// C's globals of a flight: a monster moves, and its volley. The trace's
/// `otyp=` is C's number; the engine's own kind of the stack stands for it.
fn start(w: &mut SimulationWorld, f: Flight, kind: Option<K>) {
    w.attack.mon_moving = true;
    w.attack.m_shot = f.shot;
    w.attack.m_shot.o = kind.map_or(0, |k| k.0 as i16);
}

fn m_throw_call(w: &mut SimulationWorld, a: &CallArgs, f: Flight, _: &mut Seen) -> CallOutcome {
    let mon = a.mon.expect("the monster that throws");
    let obj = item_with_oid(w, a.int("obj") as u32).expect("the stack it throws from");
    start(w, f, w.otyp(obj));
    let from = at(a.int("x") as usize, a.int("y") as usize);
    let (dx, dy, range) = (
        a.int("dx") as i32,
        a.int("dy") as i32,
        a.int("range") as i32,
    );
    let mut events = Vec::new();
    w.m_throw(mon, from, dx, dy, range, obj, &mut events);
    CallOutcome::new(CallRet::Void, events)
}

/// `thitu` of a missile in flight: the one object `m_throw` split off its stack
/// is on no chain of C's, so it is made here from the stack and taken away
/// after the call, unless `thitu` used it up. The last missile of a stack is
/// the stack itself, which C took off the monster: it is the one seen before.
fn thitu_call(w: &mut SimulationWorld, a: &CallArgs, f: Flight, seen: &mut Seen) -> CallOutcome {
    if let Some(stack) = item_with_oid(w, f.stack) {
        *seen = Some(w.arena.items[stack].clone());
    }
    let mut one = seen.clone().expect("the stack, at this shot or before");
    start(w, f, w.otyp_of(&one));
    (one.quantity, one.location, one.obj.o_id) = (1, ItemLocation::Limbo, a.int("obj") as u32);
    one.obj.owornmask = 0;
    let mut obj = Some(w.arena.spawn_item(one));
    let name = a
        .fields
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| *s != "-");
    let mut events = Vec::new();
    let hit = w.thitu(
        a.int("tlev") as i32,
        a.int("dam") as i32,
        &mut obj,
        name,
        &mut events,
    );
    if let Some(id) = obj {
        w.arena.destroy_item(id);
    }
    CallOutcome::new(CallRet::Int(i64::from(hit)), events)
}

/// The stack a trace's missiles came from, as an earlier call saw it.
type Seen = Option<nethacked_arena::ItemRecord>;

type FlightCall = fn(&mut SimulationWorld, &CallArgs, Flight, &mut Seen) -> CallOutcome;

/// Replays every call of `function` in the `throw-*` traces with `call`;
/// each agrees with C.
fn replay_flights(function: &str, call: FlightCall) {
    let mut calls = 0;
    for name in THROWS {
        let t = oracle::load(name);
        let mut each = flights(&t, function).into_iter();
        let mut seen = None;
        let r = replay_calls(&t, function, |w, a| {
            call(w, a, each.next().expect("a flight per call"), &mut seen)
        });
        println!("{name}: {}", r.summary());
        assert!(r.calls > 0, "{function} is not called in {name}");
        assert_eq!(
            r.agreed, r.calls,
            "{name}: {:?} {:?}",
            r.differed, r.entered
        );
        calls += r.calls;
    }
    assert!(calls > 0);
}

// C: mthrowu.c m_throw
#[test]
fn the_flights_of_the_traces_are_cs() {
    replay_flights("m_throw", m_throw_call);
}

// C: mthrowu.c thitu
#[test]
fn the_missiles_of_the_traces_hit_or_miss_the_hero_as_in_c() {
    replay_flights("thitu", thitu_call);
}

/// `mhitm_knockback` of a trace: the attack is the attacker's own of these
/// dice (a C `struct attack` the call names by its fields).
fn knockback_call(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let magr = a.actor(w, "magr").expect("the attacker");
    let mdef = a.actor(w, "mdef").expect("the defender");
    let species = w.arena.actors[magr].species.clone().expect("a species");
    let def = w.ruleset.monster_for_species(&species).expect("its data");
    let dice = |x: &&Attack| i64::from(x.n) == a.int("damn") && i64::from(x.d) == a.int("damd");
    let mattk = *def
        .attacks
        .iter()
        .find(dice)
        .expect("the attack of these dice");
    let mut hitflags = MAttk(a.int("hitflags") as u32);
    let mut events = Vec::new();
    let weapon_used = a.int("weapon_used") != 0;
    let moved = w.mhitm_knockback(magr, mdef, &mattk, &mut hitflags, weapon_used, &mut events);
    let mut out = CallOutcome::new(CallRet::Int(i64::from(moved)), events);
    out.results.insert("hitflags".into(), i64::from(hitflags.0));
    out
}

// C: uhitm.c mhitm_knockback (F137: both draws come first)
#[test]
fn knockback_draws_also_when_nobody_moves() {
    let mut calls = 0;
    for name in ["mm-phys", "mm-rust", "mm-fire", "mm-drst"] {
        let t = oracle::load(name);
        let r = replay_calls(&t, "mhitm_knockback", knockback_call);
        println!("{name}: {}", r.summary());
        assert_eq!(
            r.agreed, r.calls,
            "{name}: {:?} {:?}",
            r.differed, r.entered
        );
        calls += r.calls;
    }
    assert!(calls > 0);
}

// --- worlds ---------------------------------------------------------------

/// A hostile monster of `name` with an empty pack on `c`, who takes the hero
/// to be where she is.
fn foe(w: &mut SimulationWorld, name: &str, c: Coord) -> ActorId {
    let mon = w.spawn_monster_by_name(name, c).expect(name);
    for id in w.minvent(mon) {
        w.arena.destroy_item(id);
    }
    let here = w.hero_coord();
    let m = &mut w.arena.actors[mon];
    assert_eq!(m.coord, c, "{name} stands where the test wants it");
    (m.is_peaceful, m.is_tame, m.tameness) = (false, false, 0);
    (m.mon.mux, m.mon.muy) = (here.x as i16, here.y as i16);
    mon
}

fn stack(w: &mut SimulationWorld, mon: ActorId, kind: K, quantity: u32) -> ItemId {
    let id = gear::give(w, mon, kind, Buc::Uncursed, 0);
    w.arena.items[id].quantity = quantity;
    id
}

/// An archer of `name` on `c` with a wielded bow and five arrows.
fn archer(w: &mut SimulationWorld, name: &str, c: Coord) -> ActorId {
    let mon = foe(w, name, c);
    let bow = gear::give(w, mon, K::BOW, Buc::Uncursed, 0);
    w.arena.items[bow].obj.owornmask = WornMask::W_WEP.bits();
    let m = &mut w.arena.actors[mon].mon;
    (m.mw, m.weapon_check) = (Some(bow), NO_WEAPON_WANTED);
    stack(w, mon, K::ARROW, 5);
    mon
}

/// The hero of [`walk::room`]: every missile hits her (`hit`) or none does,
/// and she catches none (C `u_catch_thrown_obj` asks `!Confusion`).
fn target(w: &mut SimulationWorld, hit: bool) {
    let pid = w.player_id;
    let hero = &mut w.arena.actors[pid];
    (hero.ac, hero.hp, hero.max_hp) = (if hit { 40 } else { -40 }, 500, 500);
    w.hero.afflictions.transient.confused = 1000;
}

fn on_floor(w: &SimulationWorld, kind: K) -> Vec<Coord> {
    let floor = w
        .arena
        .items
        .iter()
        .filter(|(id, _)| w.otyp(*id) == Some(kind));
    let at = |(_, r): (ItemId, &nethacked_arena::ItemRecord)| match r.location {
        ItemLocation::Floor(c) => Some(c),
        _ => None,
    };
    floor.filter_map(at).collect()
}

fn carried(w: &SimulationWorld, who: ActorId, kind: K) -> u32 {
    let ids = w.arena.items_carried_by(who);
    let of_kind = ids.iter().filter(|id| w.otyp(**id) == Some(kind));
    of_kind.map(|id| w.arena.items[*id].quantity).sum()
}

// C: mthrowu.c thrwmu, monshoot, m_throw, drop_throw
#[test]
fn a_soldiers_arrows_land_and_can_be_picked_up() {
    let mut w = walk::room();
    target(&mut w, false);
    let soldier = archer(&mut w, "soldier", at(25, 10));
    let lines = gear::said(&mut w, |w, e| w.thrwmu(soldier, e));
    assert!(lines.iter().any(|l| l.contains("shoots")), "{lines:?}");
    // the range is where it takes her to be: a missed arrow stops there
    let here = w.hero_coord();
    assert_eq!(on_floor(&w, K::ARROW), vec![here], "{lines:?}");
    w.hero.afflictions.transient.confused = 0;
    let _ = w.step_player_action(ActionAst::PickUp);
    assert_eq!(carried(&w, w.player_id, K::ARROW), 1);
    assert_eq!(carried(&w, soldier, K::ARROW), 4);
}

// C: mthrowu.c thrwmu (URETREATING); hack.c domove_core (u.ux0)
#[test]
fn a_soldier_may_hold_fire_at_a_hero_who_steps_back() {
    for (dir, shoots) in [(Direction::West, false), (Direction::East, true)] {
        let mut w = walk::room();
        target(&mut w, false);
        let soldier = archer(&mut w, "soldier", at(24, 10));
        w.arena.actors[soldier].mon.msleeping = true;
        let _ = w.step_player_action(ActionAst::Move(dir));
        // where she came from is saved with the game
        let json = w.to_save_json().unwrap();
        let mut w =
            SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
        let here = w.hero_coord();
        let m = &mut w.arena.actors[soldier];
        assert_eq!(m.coord, at(24, 10), "the soldier slept while she stepped");
        m.mon.msleeping = false;
        (m.mon.mux, m.mon.muy) = (here.x as i16, here.y as i16);
        w.attach_raw(vec![1; 64]);
        let lines = gear::said(&mut w, |w, e| w.thrwmu(soldier, e));
        let shot = lines.iter().any(|l| l.contains("shoots"));
        assert_eq!(shot, shoots, "{dir:?}: {lines:?}");
    }
}

// C: mthrowu.c m_throw (the loop goes on after thitu misses)
#[test]
fn a_missed_dart_flies_on() {
    let mut w = walk::room();
    target(&mut w, false);
    let gnome = foe(&mut w, "gnome", at(25, 10));
    let dart = stack(&mut w, gnome, K::DART, 1);
    let lines = gear::said(&mut w, |w, e| {
        w.m_throw(gnome, at(25, 10), -1, 0, 8, dart, e)
    });
    assert!(lines.iter().any(|l| l.contains("dart")), "{lines:?}");
    assert_eq!(on_floor(&w, K::DART), vec![at(17, 10)], "{lines:?}");
}

/// What one gnome lord's volley of darts says: the number it announces, the
/// line of each dart at the hero, and how many left its stack.
fn gnome_lords_volley(seed: u64) -> (u32, Vec<String>, u32) {
    let mut w = walk::room();
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    target(&mut w, true);
    let lord = foe(&mut w, "gnome lord", at(24, 10));
    stack(&mut w, lord, K::DART, 10);
    let lines = gear::said(&mut w, |w, e| w.thrwmu(lord, e));
    let said = lines.iter().find_map(|l| volley(l)).expect("a volley");
    let darts = lines.iter().skip(1).map(|l| l.to_lowercase());
    (
        said.n as u32,
        darts.collect(),
        10 - carried(&w, lord, K::DART),
    )
}

// C: mthrowu.c monmulti (a lord: rnd(2)), monshoot, thitu's mshot_xname
#[test]
fn a_volley_counts_as_c() {
    let mut seen = [false; 3];
    for seed in 1..=24 {
        let (n, darts, thrown) = gnome_lords_volley(seed);
        assert!((1..=2).contains(&n), "a lord throws 1 or 2: {n}");
        assert_eq!(thrown, n, "each shot of the volley leaves the stack");
        // hit or missed, a dart of a volley of more than one has its number
        let want: Vec<&str> = match n {
            1 => vec!["a dart"],
            _ => vec!["the 1st dart", "the 2nd dart"],
        };
        assert_eq!(darts.len(), want.len(), "{darts:?}");
        for (got, want) in darts.iter().zip(want) {
            assert!(got.contains(want), "{got:?} is not of {want:?}");
        }
        seen[n as usize] = true;
    }
    assert!(seen[1] && seen[2], "both volleys happen");
}

// C: mthrowu.c spitmm (rn2(BOLT_LIM - 7) is 0), m_throw's BLINDING_VENOM
#[test]
fn a_cobra_spits_blinding_venom() {
    let mut w = walk::room();
    target(&mut w, true);
    let cobra = foe(&mut w, "cobra", at(27, 10));
    let species = w.arena.actors[cobra].species.clone().unwrap();
    let def = w.ruleset.monster_for_species(&species).unwrap();
    let spit = *def
        .attacks
        .iter()
        .find(|a| a.at == AttackType::Spit)
        .unwrap();
    let lines = gear::said(&mut w, |w, e| {
        w.spitmu(cobra, &spit, e);
    });
    assert_eq!(
        lines.first().map(String::as_str),
        Some("The cobra spits venom!")
    );
    assert!(
        lines.iter().any(|l| l == "The venom blinds you."),
        "{lines:?}"
    );
    assert!(w.hero.afflictions.transient.blinded > 0);
}

// C: mhitu.c mattacku (AT_SPIT from afar calls spitmu, mhitu.c:880), mthrowu.c spitmu
#[test]
fn a_cobra_in_line_spits_in_its_turn_through_mattacku() {
    let mut w = walk::room();
    target(&mut w, true);
    let cobra = foe(&mut w, "cobra", at(27, 10));
    let lines = gear::said(&mut w, |w, e| {
        w.mattacku(cobra, e);
    });
    // spitmm draws rn2(BOLT_LIM - distmin) and spits only on 0; this seed spits
    assert!(
        lines.iter().any(|l| l == "The cobra spits venom!"),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l == "The venom blinds you."),
        "{lines:?}"
    );
    assert!(w.hero.afflictions.transient.blinded > 0);
}

// C: mthrowu.c m_lined_up (mux, muy for the hero), monshoot
#[test]
fn an_unseeing_archer_shoots_where_it_guesses() {
    let mut w = walk::room();
    target(&mut w, true);
    walk::grant(&mut w, Prop::Invis);
    let soldier = archer(&mut w, "soldier", at(25, 10));
    let m = &mut w.arena.actors[soldier].mon;
    (m.mux, m.muy) = (25, 6);
    let hp = w.arena.actors[w.player_id].hp;
    let lines = gear::said(&mut w, |w, e| w.thrwmu(soldier, e));
    assert!(lines.iter().any(|l| l.contains("shoots")), "{lines:?}");
    assert_eq!(on_floor(&w, K::ARROW), vec![at(25, 6)], "{lines:?}");
    assert_eq!(w.arena.actors[w.player_id].hp, hp);
}

/// A hill giant east of the hero and its weapon attack (AT_WEAP, AD_PHYS):
/// huge against a medium hero.
fn giant(w: &mut SimulationWorld) -> (ActorId, Attack) {
    let here = w.hero_coord();
    let giant = foe(w, "hill giant", at(here.x + 1, here.y));
    let species = w.arena.actors[giant].species.clone().unwrap();
    let def = w.ruleset.monster_for_species(&species).unwrap();
    let blow = *def
        .attacks
        .iter()
        .find(|a| a.at == AttackType::Weapon)
        .unwrap();
    (giant, blow)
}

// C: uhitm.c mhitm_knockback, dothrow.c hurtle, hurtle_step
#[test]
fn knockback_moves_the_hero_one_square() {
    let mut w = walk::room();
    let (giant, blow) = giant(&mut w);
    // one step; 1 in 6; "forceful", "blow" (the same either way C takes
    // them); no stun
    gear::tape(
        &mut w,
        &[
            ("rn2", 3, 1),
            ("rn2", 6, 0),
            ("rn2", 2, 1),
            ("rn2", 2, 1),
            ("rn2", 4, 1),
        ],
    );
    let mut hitflags = MAttk::HIT;
    let pid = w.player_id;
    let mut moved = false;
    let lines = gear::said(&mut w, |w, e| {
        moved = w.mhitm_knockback(giant, pid, &blow, &mut hitflags, false, e);
    });
    assert!(moved);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.hero_coord(), at(walk::HERO.0 - 1, walk::HERO.1));
    assert!(
        lines.iter().any(|l| l.contains("knocks you back")),
        "{lines:?}"
    );
    assert_eq!(w.hero.afflictions.transient.stunned, 0);
}

/// The hero's blow at a newt east of her that stands in a doorway of `state`.
fn hero_blow_in_doorway(state: DoorState, draws: &[(&str, i64, i64)]) -> (bool, Vec<String>) {
    let mut w = walk::room();
    let (giant, blow) = giant(&mut w);
    let door = w.arena.actors[giant].coord;
    w.arena.actors.remove(giant);
    let newt = foe(&mut w, "newt", door);
    let tile = Tile::Door {
        state,
        trapped: false,
    };
    w.level.set_tile(door, tile);
    gear::tape(&mut w, draws);
    let (pid, mut hitflags, mut moved) = (w.player_id, MAttk::HIT, false);
    let lines = gear::said(&mut w, |w, e| {
        moved = w.mhitm_knockback(pid, newt, &blow, &mut hitflags, false, e);
    });
    assert_eq!(w.tape_left(), 0, "{lines:?}");
    assert_eq!(w.arena.actors[newt].coord == door, !moved);
    (moved, lines)
}

// C: uhitm.c mhitm_knockback (uhitm.c:5302-5305: magr->mx, my are 0 for the hero)
#[test]
fn the_hero_never_knocks_a_monster_out_of_an_intact_doorway() {
    let (moved, lines) = hero_blow_in_doorway(DoorState::Open, &[("rn2", 3, 1), ("rn2", 6, 0)]);
    assert!(!moved && lines.is_empty(), "{lines:?}");
    // an empty doorway does not hold it: the blow goes on to its draws
    let on = [("rn2", 2, 1), ("rn2", 2, 1), ("rn2", 4, 1)];
    let draws = [&[("rn2", 3, 1), ("rn2", 6, 0)][..], &on].concat();
    let (moved, lines) = hero_blow_in_doorway(DoorState::NoDoor, &draws);
    assert!(moved, "{lines:?}");
}

// C: uhitm.c m_is_steadfast (a loadstone), mhitm_knockback
#[test]
fn a_loadstone_holds_against_knockback() {
    let mut w = walk::room();
    let (giant, blow) = giant(&mut w);
    let pid = w.player_id;
    pack_hero::new_object(
        &mut w,
        K::LOADSTONE,
        ItemLocation::CarriedBy(pid),
        Buc::Uncursed,
        0,
    );
    gear::tape(&mut w, &[("rn2", 3, 1), ("rn2", 6, 0)]);
    let mut hitflags = MAttk::HIT;
    let lines = gear::said(&mut w, |w, e| {
        assert!(!w.mhitm_knockback(giant, pid, &blow, &mut hitflags, false, e));
    });
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.hero_coord(), at(walk::HERO.0, walk::HERO.1));
    assert_eq!(lines, vec!["You don't budge.".to_string()]);
}
