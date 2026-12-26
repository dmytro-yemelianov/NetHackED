//! GR32: what the review of M7c's first wave found (card Y1).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::oracle::{self, replay_turns, TraceEvent};
use nethacked_sim::{ActionAst, Buc, SimulationWorld};
use nethacked_types::{Coord, Direction, MountState, Tile, TrapType};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::{act, carry_spe, index, lines};
use walk::{at, give, grant, room, set_trap, spawn, HERO};

fn has(said: &[String], text: &str) -> bool {
    said.iter().any(|l| l.contains(text))
}

/// The hero on her saddled pony, and the saddle.
fn rider() -> (SimulationWorld, ActorId, ItemId) {
    let mut w = room();
    let pony = spawn(&mut w, M::PONY, at(HERO.0, HERO.1));
    w.tamedog(pony, None, false, &mut Vec::new());
    let saddle = give(&mut w, pony, K::SADDLE);
    w.arena.items[saddle].obj.owornmask = WornMask::W_SADDLE.bits();
    w.arena.actors[pony].mon.misc_worn_check |= WornMask::W_SADDLE.bits();
    w.hero.mount = Some(MountState { steed_id: pony });
    (w, pony, saddle)
}

fn loaded(w: &SimulationWorld) -> SimulationWorld {
    let saved = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&saved, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

// GR32-1. C: dokick.c kick_monster
#[test]
fn a_centaur_made_human_by_the_first_kick_does_not_kick_again() {
    let mut ended = 0;
    for seed in 0..60 {
        let mut w = in_form(M::MOUNTAIN_CENTAUR, (1, 40));
        spawn(&mut w, M::RED_MOLD, at(11, 5));
        one_hero::dice(&mut w, seed);
        let said = act(&mut w, ActionAst::Kick(at(11, 5)));
        let Some(human) = said.iter().position(|l| l.contains("return to")) else {
            continue;
        };
        ended += 1;
        let kick = |l: &String| l.starts_with("You kick") || l.starts_with("You miss");
        assert!(!said[human..].iter().any(kick), "{said:?}");
    }
    assert!(ended > 0);
}

/// A hero in the form of a monkey robs a soldier of a dagger and 30 gold
/// pieces until something falls: what is said, and what he has left.
fn robs(stage: impl Fn(&mut SimulationWorld)) -> (Vec<String>, usize) {
    for seed in 0..200 {
        let mut w = in_form(M::MONKEY, (38, 40));
        stage(&mut w);
        let soldier = spawn(&mut w, M::SOLDIER, at(11, 5));
        w.arena.actors[soldier].mon.mcanmove = false;
        w.arena.actors[soldier].mon.mfrozen = 100;
        let gold = give(&mut w, soldier, K::GOLD_PIECE);
        w.arena.items[gold].quantity = 30;
        give(&mut w, soldier, K::DAGGER);
        one_hero::dice(&mut w, seed);
        let said = act(&mut w, ActionAst::MeleeAttack(at(11, 5)));
        if has(&said, "You snatched but dropped") {
            return (said, w.arena.items_carried_by(soldier).len());
        }
    }
    panic!("nothing fell");
}

// GR32-2. C: uhitm.c steal_it
#[test]
fn a_thief_who_drops_the_loot_goes_on_to_the_gold() {
    // the dagger has no room in her pack, the gold needs none
    let (said, left) = robs(|w| {
        for _ in 0..52 {
            carry_spe(w, K::WORTHLESS_WHITE_GLASS, Buc::Uncursed, 0);
        }
    });
    assert!(has(&said, "You steal:  $ - 30 gold pieces."), "{said:?}");
    assert_eq!(left, 0);
    // with butterfingers all of it falls
    let (said, left) = robs(|w| grant(w, Prop::Fumbling));
    assert!(has(&said, "dropped 30 gold pieces"), "{said:?}");
    assert_eq!(left, 0);
}

// GR32-3. C: uhitm.c hmon_hitmon, hmon_hitmon_pet
#[test]
fn a_joust_off_the_level_scares_the_pet_and_spends_the_glow() {
    let (mut fell, mut confused) = (0, 0);
    for seed in 0..300 {
        let (mut w, _, _) = rider();
        let me = w.player_id;
        let lance = give(&mut w, me, K::LANCE);
        w.setworn(Some(lance), WornMask::W_WEP);
        w.hero.umconf = 3;
        let ogre = spawn(&mut w, M::OGRE, at(HERO.0 + 1, HERO.1));
        let m = &mut w.arena.actors[ogre];
        (m.hp, m.max_hp, m.is_tame, m.tameness) = (200, 200, true, 10);
        m.mon.m_id = 7777;
        set_trap(&mut w, at(HERO.0 + 2, HERO.1), TrapType::Hole);
        one_hero::dice(&mut w, seed);
        act(&mut w, ActionAst::MeleeAttack(at(HERO.0 + 1, HERO.1)));
        let away = w.migrating.iter().find(|m| m.actor.mon.m_id == 7777);
        let Some(away) = away.map(|m| &m.actor) else {
            continue;
        };
        fell += 1;
        assert_eq!(w.hero.umconf, 2, "one charge is spent");
        assert_eq!(away.tameness, 9);
        assert!(away.is_fleeing && away.mon.mfleetim >= 10);
        confused += u32::from(away.mon.mconf);
        assert!(w.arena.actors.iter().all(|(_, m)| m.mon.m_id != 7777));
    }
    assert!(fell > 0 && confused > 0, "{fell} fell, {confused} confused");
}

/// She walks into her dog, which a bear trap holds.
fn refused(w: &mut SimulationWorld) {
    grant(w, Prop::Telepat); // a piercer has no eyes
    let dog = spawn(w, M::LITTLE_DOG, at(11, 5));
    let m = &mut w.arena.actors[dog];
    (m.is_tame, m.tameness, m.is_peaceful) = (true, 10, true);
    m.mon.mtrapped = true;
    set_trap(w, at(11, 5), TrapType::BearTrap);
    let said = (0..20).find_map(|_| {
        let said = act(w, ActionAst::Move(Direction::East));
        has(&said, "can't move out of").then_some(said)
    });
    assert!(said.is_some());
    assert_eq!(w.hero_coord(), at(10, 5));
}

// GR32-4. C: hack.c domove_core, u_on_newpos
#[test]
fn a_refused_swap_shows_who_hid_and_ends_a_pose() {
    let mut w = in_form(M::ROCK_PIERCER, (38, 40));
    w.plight.uundetected = true;
    refused(&mut w);
    assert!(!w.plight.uundetected);
    let mut w = in_form(M::LARGE_MIMIC, (38, 40));
    w.arena.actors[w.player_id].mon.pose(MApType::Object, 0);
    refused(&mut w);
    assert_eq!(w.arena.actors[w.player_id].mon.m_ap_type, MApType::Nothing);
    let mut w = in_form(M::SNAKE, (38, 40));
    walk::drop_at(&mut w, at(10, 5), K::FOOD_RATION);
    refused(&mut w);
    assert!(w.plight.uundetected, "she hides again");
}

// GR32-5. C: polyself.c dospinweb
#[test]
fn no_web_is_spun_over_a_statue_trap() {
    let mut w = in_form(M::GIANT_SPIDER, (38, 40));
    let here = w.hero_coord();
    set_trap(&mut w, here, TrapType::Statue);
    w.level.traps.get_mut(&here).unwrap().tseen = true;
    let turn = w.scheduler.turn;
    let said = act(&mut w, ActionAst::Monster);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(w.level.traps[&here].trap_type, TrapType::Statue);
    assert_eq!(w.scheduler.turn, turn);
}

// GR32-6. C: apply.c use_trap; save.c has no gt.trapinfo
#[test]
fn a_load_forgets_the_trap_she_was_setting() {
    let mut w = room();
    let me = w.player_id;
    let trap = give(&mut w, me, K::BEARTRAP);
    let info = &mut w.marks.trapinfo;
    (info.tobj, info.time_needed) = (Some(trap), 2);
    (info.tx, info.ty) = (HERO.0 as i32, HERO.1 as i32);
    let mut old = loaded(&w);
    assert!(has(&act(&mut w, ActionAst::Apply(0)), "You resume setting"));
    assert!(has(
        &act(&mut old, ActionAst::Apply(0)),
        "You begin setting"
    ));
}

// GR32-6: the question before it is the engine's own place to save
#[test]
fn a_load_at_the_riders_question_keeps_the_trap() {
    let (mut w, _, _) = rider();
    let me = w.player_id;
    let trap = give(&mut w, me, K::BEARTRAP);
    act(&mut w, ActionAst::Apply(0));
    assert!(w.pending.is_some());
    let mut w = loaded(&w);
    assert_eq!(w.marks.trapinfo.tobj, Some(trap));
    act(&mut w, ActionAst::Answer(Reply::Yes));
    assert!(w.arena.items_carried_by(me).is_empty(), "set or dropped");
}

// GR32-7. C: end.c done
#[test]
fn a_replay_to_die_wants_her_dead() {
    let mut t = oracle::load("h2-gaze-medusa");
    let whole = replay_turns(&t);
    assert!(whole.difference.is_none(), "{:?}", whole.difference);
    // the same question after a look at the floor, which kills nobody
    let is_cmd = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(_));
    let last = t.events.iter().rposition(is_cmd).unwrap();
    t.events.truncate(last - 1);
    t.events.push(TraceEvent::Cmd("key :".into()));
    t.events
        .push(TraceEvent::Msg("You see no objects here.".into()));
    assert!(replay_turns(&t).difference.is_none());
    t.events.push(TraceEvent::Ask("Die?".into()));
    let found = replay_turns(&t).difference.expect("she lives");
    assert!(found.text.contains("Die?"), "{found:?}");
}

// GR32-8. C: trap.c trapeffect_landmine, keep_saddle_with_steedcorpse
#[test]
fn the_saddle_lies_by_the_corpse_the_mine_threw() {
    let mut thrown = 0;
    for seed in 0..40 {
        let (mut w, pony, saddle) = rider();
        w.arena.actors[pony].hp = 1;
        let you = &mut w.arena.actors[w.player_id];
        (you.hp, you.max_hp) = (200, 200);
        let mine = at(HERO.0 + 1, HERO.1);
        set_trap(&mut w, mine, TrapType::Landmine);
        one_hero::dice(&mut w, seed);
        act(&mut w, ActionAst::Move(Direction::East));
        let floor = |w: &SimulationWorld, id: ItemId| match w.arena.items[id].location {
            nethacked_arena::ItemLocation::Floor(c) => Some(c),
            _ => None,
        };
        let ids: Vec<ItemId> = w.arena.items.iter().map(|(id, _)| id).collect();
        let corpse = ids.into_iter().find(|&id| w.otyp(id) == Some(K::CORPSE));
        let Some(corpse) = corpse.filter(|_| w.arena.items.contains_key(saddle)) else {
            continue;
        };
        assert_eq!(floor(&w, saddle), floor(&w, corpse), "seed {seed}");
        thrown += u32::from(floor(&w, corpse) != Some(mine));
    }
    assert!(thrown > 0);
}

// GR32-9. C: uhitm.c mhitm_knockback
#[test]
fn a_steed_knocked_back_by_its_attacker_is_told_alone() {
    let mut told = 0;
    for seed in 0..600 {
        let (mut w, pony, _) = rider();
        let m = &mut w.arena.actors[pony];
        (m.hp, m.max_hp) = (200, 200);
        let giant = spawn(&mut w, M::HILL_GIANT, at(HERO.0 + 1, HERO.1));
        one_hero::dice(&mut w, seed);
        let mut events = Vec::new();
        w.mattackm(giant, pony, &mut events);
        let said = lines(&events);
        assert!(!has(&said, "you and"), "{said:?}");
        told += u32::from(said.iter().any(|l| l.contains("knocks your ")));
    }
    assert!(told > 0);
}

// GR32-10. C: apply.c dorub
#[test]
fn who_has_no_hands_rubs_nothing() {
    for kind in [K::TOUCHSTONE, K::LUMP_OF_ROYAL_JELLY, K::OIL_LAMP] {
        let mut w = in_form(M::JACKAL, (38, 40));
        let thing = carry_spe(&mut w, kind, Buc::Uncursed, 0);
        let (turn, item) = (w.scheduler.turn, index(&w, thing));
        let rng = w.rng.clone();
        let said = act(&mut w, ActionAst::Rub(item));
        assert_eq!(said, ["You aren't able to rub anything without hands."]);
        assert!(w.pending.is_none() && w.scheduler.turn == turn && w.rng == rng);
    }
}

/// Where a grid bug on the ice, `stunned` or not, comes to by one step east,
/// from her square, on each of 400 seeds.
fn slides(stunned: bool) -> Vec<(i32, i32)> {
    let mut base = in_form(M::GRID_BUG, (38, 40));
    for (x, y) in (8..=12).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        let ice = Tile::Ice { was_moat: false };
        base.level.set_tile(at(x, y), ice);
    }
    base.hero_props.get_mut(Prop::Fumbling).intrinsic = FROMOUTSIDE | 1;
    if stunned {
        base.hero_props.get_mut(Prop::Stunned).intrinsic = 100;
    }
    let end = |seed| {
        let mut w = base.clone();
        one_hero::dice(&mut w, seed);
        act(&mut w, ActionAst::Move(Direction::East));
        let Coord { x, y } = w.hero_coord();
        (x as i32 - 10, y as i32 - 5)
    };
    (0..400).map(end).collect()
}

// GR32-11. C: timeout.c slip_or_trip, NODIAG
#[test]
fn a_grid_bug_that_slips_goes_straight_on() {
    let ends = slides(false);
    assert!(
        ends.iter().all(|e| [(1, 0), (2, 0)].contains(e)),
        "{ends:?}"
    );
    assert!(ends.contains(&(2, 0)));
    // stunned, she slides the way she staggered
    let ends = slides(true);
    assert!(ends.iter().all(|&(x, y)| x == 0 || y == 0), "{ends:?}");
    assert!(ends.iter().any(|&(x, y)| x < 0 || y.abs() == 2));
}
