//! P3: whom a pet shoots at, and monsters against monsters (C dogmove.c
//! `score_targ`, `find_targ`, `find_friends`, `best_target`,
//! `pet_ranged_attk`; mhitm.c `fightm`, `mdisplacem`).

#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ActorSex, ActorSpecies, MApType};
use nethacked_data::{ItemKindId as K, MonsterSound, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::mon_types::{MAttk, MMove};
use nethacked_sim::oracle::Draw;
use nethacked_sim::{ActionAst, Coord, GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Locale, Tile};
use walk::{at, give, grant, room, spawn, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn draw(func: &str, arg: i64, result: i64, site: &str) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: site.into(),
    }
}

/// `score_targ`'s fuzz, `rnd(5)` (dogmove.c:830).
fn fuzz(r: i64) -> Draw {
    draw("rnd", 5, r, "score_targ dogmove.c:830")
}

/// A confused pet's `rn2(3)` of `score_targ`, at `line` (748 or 832).
fn conf(r: i64, line: u32) -> Draw {
    draw("rn2", 3, r, &format!("score_targ dogmove.c:{line}"))
}

/// `mdisplacem`'s `rn2(7)` (mhitm.c:199).
fn push(r: i64) -> Draw {
    draw("rn2", 7, r, "mdisplacem mhitm.c:199")
}

/// `resist_conflict`'s `rnd(20)` (mondata.c:1612).
fn resist(r: i64) -> Draw {
    draw("rnd", 20, r, "resist_conflict mondata.c:1612")
}

fn lines(ev: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    ev.iter().filter_map(text).collect()
}

/// Who `attacker` struck at, hit or miss.
fn blows(ev: &[GameEvent], attacker: ActorId) -> Vec<ActorId> {
    let blow = |e: &GameEvent| match e {
        GameEvent::AttackLanded {
            attacker: a,
            target,
            ..
        }
        | GameEvent::AttackMissed {
            attacker: a,
            target,
        } => (*a == attacker).then_some(*target),
        _ => None,
    };
    ev.iter().filter_map(blow).collect()
}

fn english_room() -> SimulationWorld {
    let mut w = room();
    w.set_locale(Locale::En);
    w
}

/// A tame `species` with its extension at `c`, of level 2.
fn pet(w: &mut SimulationWorld, species: M, c: Coord) -> ActorId {
    let mon = spawn(w, species, c);
    let m = &mut w.arena.actors[mon];
    (m.is_tame, m.tameness, m.level) = (false, 0, 2);
    w.newedog(mon);
    w.initedog(mon, true);
    mon
}

/// A hostile `species` at `c` of level `lev` with `hp` hit points.
fn foe(w: &mut SimulationWorld, species: M, c: Coord, lev: u32, hp: u32) -> ActorId {
    let mon = spawn(w, species, c);
    let m = &mut w.arena.actors[mon];
    (m.level, m.hp, m.max_hp) = (lev, hp, hp);
    mon
}

/// Where the pet takes the hero to be.
fn thinks(w: &mut SimulationWorld, mon: ActorId, c: Coord) {
    let m = &mut w.arena.actors[mon].mon;
    (m.mux, m.muy) = (c.x as i16, c.y as i16);
}

// C: dogmove.c score_targ (dogmove.c:738-835), find_friends (694-735)
#[test]
fn a_pet_scores_targets_as_c_does() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(8, 8));
    let jackal = foe(&mut w, M::JACKAL, at(11, 8), 0, 7);
    let score = |w: &mut SimulationWorld, targ: ActorId, tape: Vec<Draw>| {
        w.attach_tape(tape);
        let s = w.score_targ(dog, targ);
        assert_eq!(w.tape_left(), 0);
        s
    };
    // a hostile one: 10, twice its level and a third of its hit points
    assert_eq!(score(&mut w, jackal, vec![fuzz(3)]), 10 + 7 / 3 + 3);
    // a peaceful one has no 10
    w.arena.actors[jackal].is_peaceful = true;
    assert_eq!(score(&mut w, jackal, vec![fuzz(1)]), 7 / 3 + 1);
    w.arena.actors[jackal].is_peaceful = false;
    // a vastly stronger one: 20 less for each level above the pet's (822)
    w.arena.actors[jackal].level = 9;
    let strong = 10 - (9 - 2) * 20 + 9 * 2 + 7 / 3 + 5;
    assert_eq!(score(&mut w, jackal, vec![fuzz(5)]), strong);
    // a strong pet wastes no breath on a weakling: 25 less (801-804)
    (w.arena.actors[jackal].level, w.arena.actors[dog].level) = (1, 6);
    assert_eq!(
        score(&mut w, jackal, vec![fuzz(2)]),
        10 - 25 + 2 + 7 / 3 + 2
    );
    // a passive one: a floating eye's first attack is AT_NONE (795)
    let eye = foe(&mut w, M::FLOATING_EYE, at(8, 11), 2, 9);
    assert_eq!(
        score(&mut w, eye, vec![fuzz(4)]),
        10 - 1000 + 2 * 2 + 9 / 3 + 4
    );
    (w.arena.actors[jackal].level, w.arena.actors[dog].level) = (0, 2);
    // no draw for a pet, the hero, a neighbour (776-787)
    let kitten = pet(&mut w, M::KITTEN, at(14, 11));
    assert_eq!(score(&mut w, kitten, vec![]), -3000);
    let hero = w.player_id;
    assert_eq!(score(&mut w, hero, vec![]), -3000);
    w.arena.actors[jackal].coord = at(9, 9);
    assert_eq!(score(&mut w, jackal, vec![]), -3000);
    // nor for one with a friend behind it, up to 15 squares (790)
    w.arena.actors[jackal].coord = at(11, 8);
    let behind = pet(&mut w, M::LITTLE_DOG, at(24, 8));
    assert_eq!(score(&mut w, jackal, vec![]), -3000);
    // a pet it does not see behind it does not count
    w.arena.actors[behind].mon.minvis = true;
    assert_eq!(score(&mut w, jackal, vec![fuzz(1)]), 10 + 7 / 3 + 1);
    // nor where it takes the hero to be
    thinks(&mut w, dog, at(13, 8));
    assert_eq!(score(&mut w, jackal, vec![]), -3000);
}

// C: dogmove.c score_targ (dogmove.c:806-819)
#[test]
fn a_vampire_in_a_bats_shape_weighs_itself_as_a_vampire() {
    let mut w = english_room();
    let bat = pet(&mut w, M::VAMPIRE_BAT, at(8, 8));
    let jackal = foe(&mut w, M::JACKAL, at(11, 8), 13, 30);
    let worth = 10 + 13 * 2 + 30 / 3;
    // as a bat of level 2 it fears a jackal of level 13
    w.attach_tape(vec![fuzz(1)]);
    assert_eq!(w.score_targ(bat, jackal), worth - (13 - 2) * 20 + 1);
    // a vampire (level 10) in the bat's shape: rn2(10 / 2 + 1) more
    w.arena.actors[bat].mon.cham = Some(ActorSpecies::Vanilla("VAMPIRE".into()));
    assert!(w.is_vampshifter(bat));
    w.attach_tape(vec![draw("rn2", 6, 0, "score_targ dogmove.c:813"), fuzz(1)]);
    assert_eq!(w.score_targ(bat, jackal), worth + 1);
    assert_eq!(w.tape_left(), 0);
}

// C: dogmove.c score_targ (dogmove.c:747-773), best_target (838-885)
#[test]
fn a_pet_never_picks_the_quest_leader() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(8, 8));
    let leader = foe(&mut w, M::KING_ARTHUR, at(11, 8), 20, 100);
    let def = w.ruleset.monster_for_actor(&w.arena.actors[leader]);
    assert_eq!(def.unwrap().msound, MonsterSound::Leader);
    w.arena.actors[leader].is_peaceful = true;
    w.attach_tape(vec![]);
    assert_eq!(w.score_targ(dog, leader), -5000);
    assert_eq!(w.best_target(dog, false), None);
    // forced (a steed told to breathe) it takes the best of the bad
    assert_eq!(w.best_target(dog, true), Some(leader));
    // nor a hostile one in front of the leader
    let jackal = foe(&mut w, M::JACKAL, at(10, 8), 0, 7);
    assert_eq!(w.score_targ(dog, jackal), -3000);
    assert_eq!(w.best_target(dog, false), None);
    assert_eq!(w.tape_left(), 0);
    // a confused pet that does not weigh (rn2(3) not 0) may pick it...
    w.arena.actors[jackal].coord = at(25, 14);
    w.arena.actors[dog].mon.mconf = true;
    w.attach_tape(vec![conf(1, 748), fuzz(4), conf(1, 832)]);
    assert_eq!(w.best_target(dog, false), Some(leader));
    // ...but not on the quest's home level, where it always weighs
    (w.current_branch, w.depth) = (BranchId::Quest, 1);
    w.attach_tape(vec![conf(1, 748)]);
    assert_eq!(w.best_target(dog, false), None);
    assert_eq!(w.tape_left(), 0);
    // a blind pet sees no target: no draw
    w.arena.actors[dog].mon.mcansee = false;
    w.attach_tape(vec![]);
    assert_eq!(w.best_target(dog, true), None);
}

// C: dogmove.c score_targ (dogmove.c:748, 830, 832)
#[test]
fn a_confused_pet_draws_twice() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(8, 8));
    let jackal = foe(&mut w, M::JACKAL, at(11, 8), 0, 7);
    let worth = 10 + 7 / 3;
    let score = |w: &mut SimulationWorld, tape: Vec<Draw>| {
        w.attach_tape(tape);
        let s = w.score_targ(dog, jackal);
        assert_eq!(w.tape_left(), 0);
        s
    };
    // not confused: rnd(5) alone
    assert_eq!(score(&mut w, vec![fuzz(2)]), worth + 2);
    w.arena.actors[dog].mon.mconf = true;
    // rn2(3) is 0: it weighs as if not confused; the second is not 0
    assert_eq!(
        score(&mut w, vec![conf(0, 748), fuzz(2), conf(1, 832)]),
        worth + 2
    );
    // it does not weigh, and decides not to shoot
    assert_eq!(
        score(&mut w, vec![conf(2, 748), fuzz(5), conf(0, 832)]),
        5 - 1000
    );
    // unweighed, even a neighbour is a target
    w.arena.actors[jackal].coord = at(9, 8);
    assert_eq!(score(&mut w, vec![conf(1, 748), fuzz(3), conf(2, 832)]), 3);
    // weighed, a neighbour ends it after the first draw
    assert_eq!(score(&mut w, vec![conf(0, 748)]), -3000);
}

// C: dogmove.c pet_ranged_attk (dogmove.c:889-967)
#[test]
fn a_hungry_pet_attacks_from_afar_one_time_in_five() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(8, 8));
    let jackal = foe(&mut w, M::JACKAL, at(11, 8), 0, 7);
    let hungrytime = w.arena.actors[dog].mon.edog.as_ref().unwrap().hungrytime;
    let shoot = |w: &mut SimulationWorld, tape: Vec<Draw>| {
        // mattackm marks the pet as moved this turn (mhitm.c:366)
        let now = w.scheduler.turn as i64;
        w.arena.actors[dog].mon.mlstmv = now - 1;
        w.attach_tape(tape);
        let r = w.pet_ranged_attk(dog, false, &mut Vec::new());
        assert_eq!(w.tape_left(), 0);
        (r, w.arena.actors[dog].mon.mlstmv == now)
    };
    let hungry = |r: i64| draw("rn2", 5, r, "pet_ranged_attk dogmove.c:907");
    // hungry: moves > hungrytime + DOG_HUNGRY (300)
    w.scheduler.turn = (hungrytime + 301) as u64;
    for r in 1..5 {
        assert_eq!(
            shoot(&mut w, vec![fuzz(3), hungry(r)]),
            (MMove::Nothing, false)
        );
    }
    // it tries; a little dog has no ranged attack: a miss, and it may move
    let tried = shoot(&mut w, vec![fuzz(3), hungry(0)]);
    assert_eq!(tried, (MMove::Nothing, true));
    // not hungry yet: no rn2(5)
    w.scheduler.turn = (hungrytime + 300) as u64;
    assert_eq!(shoot(&mut w, vec![fuzz(3)]), (MMove::Nothing, true));
    // a minion is never hungry
    w.scheduler.turn = (hungrytime + 700) as u64;
    w.arena.actors[dog].mon.isminion = true;
    assert_eq!(shoot(&mut w, vec![fuzz(3)]), (MMove::Nothing, true));
    w.arena.actors[dog].mon.isminion = false;
    // nothing in line: no draw
    w.arena.actors[jackal].coord = at(12, 9);
    assert_eq!(shoot(&mut w, vec![]), (MMove::Nothing, false));
    // the hero is attacked through mattacku: the pet loses its move (921)
    w.scheduler.turn = hungrytime as u64;
    w.arena.actors[dog].mon.mconf = true;
    thinks(&mut w, dog, at(12, 8));
    w.attack.bhitpos = None;
    w.attach_open_tape(vec![conf(1, 748), fuzz(2), conf(1, 832)]);
    assert_eq!(w.pet_ranged_attk(dog, false, &mut Vec::new()), MMove::Done);
    assert_eq!(w.tape_left(), 0);
    // mattacku aims at the hero's square (mhitu.c:459)
    assert_eq!(w.attack.bhitpos, Some(w.hero_coord()));
}

// C: dogmove.c pet_ranged_attk (dogmove.c:964-965)
#[test]
fn a_forced_pet_with_no_target_makes_its_noise() {
    let mut w = english_room();
    let dog = pet(&mut w, M::LITTLE_DOG, at(8, 8));
    let mut ev = Vec::new();
    w.attach_open_tape(vec![]);
    assert_eq!(w.pet_ranged_attk(dog, false, &mut ev), MMove::Nothing);
    assert!(lines(&ev).is_empty());
    assert_eq!(w.pet_ranged_attk(dog, true, &mut ev), MMove::Nothing);
    assert_eq!(lines(&ev).len(), 1, "{ev:?}");
}

// C: mhitm.c fightm (mhitm.c:106-172)
#[test]
fn conflict_makes_neighbours_fight() {
    let mut w = english_room();
    grant(&mut w, Prop::Conflict);
    let a = foe(&mut w, M::JACKAL, at(10, 8), 0, 1000);
    let b = foe(&mut w, M::JACKAL, at(11, 8), 0, 1000);
    let c = foe(&mut w, M::JACKAL, at(10, 9), 0, 1000);
    let dead = foe(&mut w, M::JACKAL, at(9, 8), 0, 0);
    assert_eq!(w.fmon(), [dead, c, b, a], "newest first");
    let mut ev = Vec::new();
    // it resists: rnd(20) above its chance
    w.attach_open_tape(vec![resist(20)]);
    assert!(!w.fightm(a, &mut ev));
    assert!(ev.is_empty());
    // else its first living neighbour in fmon's order: not the dead one,
    // not the older b
    w.attach_open_tape(vec![resist(1)]);
    w.fightm(a, &mut ev);
    assert_eq!(blows(&ev, a), [c]);
    // the one hit strikes back three times in four, if it has more
    // movement than rn2(NORMAL_SPEED), which it spends (mhitm.c:156-164)
    let (mut hits, mut back) = (0, 0);
    for movement in [15, 11, 0] {
        for _ in 0..200 {
            w.arena.actors[c].movement = movement;
            w.attach_open_tape(vec![resist(1)]);
            let mut ev = Vec::new();
            if !w.fightm(a, &mut ev) {
                assert!(blows(&ev, c).is_empty());
                continue;
            }
            hits += 1;
            let strikes = !blows(&ev, c).is_empty();
            back += usize::from(strikes);
            let left = w.arena.actors[c].movement;
            let spent = if strikes { movement.min(12) } else { 0 };
            assert_eq!(left, movement - spent);
        }
        if movement == 0 {
            assert_eq!(back, 0, "no movement, no blow back");
        } else {
            assert!(
                hits > 20 && back * 2 > hits && back < hits,
                "{back} of {hits}"
            );
            (hits, back) = (0, 0);
        }
    }
}

// C: mhitm.c fightm (mhitm.c:131-137)
#[test]
fn a_holder_under_conflict_lets_the_hero_go_one_time_in_four() {
    let mut w = english_room();
    grant(&mut w, Prop::Conflict);
    let a = foe(&mut w, M::JACKAL, at(10, 8), 0, 1000);
    let b = foe(&mut w, M::JACKAL, at(11, 8), 0, 1000);
    w.plight.ustuck = Some(a);
    let rn2_4 = |r: i64| draw("rn2", 4, r, "fightm mhitm.c:133");
    let mut ev = Vec::new();
    w.attach_open_tape(vec![resist(1), rn2_4(2)]);
    assert!(!w.fightm(a, &mut ev));
    assert!(ev.is_empty());
    assert_eq!(w.plight.ustuck, Some(a));
    w.attach_open_tape(vec![resist(1), rn2_4(0)]);
    w.fightm(a, &mut ev);
    assert_eq!(w.plight.ustuck, None);
    assert_eq!(lines(&ev)[0], "The jackal releases you!");
    assert_eq!(blows(&ev, a), [b]);
}

// C: mon.c movemon_singlemon (mon.c:1305-1319)
#[test]
fn under_conflict_a_monster_fights_in_its_turn() {
    let mut w = english_room();
    grant(&mut w, Prop::Conflict);
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (1000, 1000);
    // a corridor: hero, holder, its neighbour; nobody can step aside
    for x in 5..=30 {
        for y in 5..=15 {
            if y != HERO.1 || !(HERO.0 - 1..=HERO.0 + 2).contains(&x) {
                w.level.set_tile(at(x, y), Tile::Stone);
            }
        }
    }
    let a = foe(&mut w, M::JACKAL, at(HERO.0 + 1, HERO.1), 0, 1000);
    let b = foe(&mut w, M::JACKAL, at(HERO.0 + 2, HERO.1), 0, 1000);
    w.plight.ustuck = Some(a);
    let mut released = false;
    for _ in 0..40 {
        w.arena.actors[a].movement = 12;
        let ev = w.step_menu_requested(ActionAst::Wait);
        if lines(&ev).iter().any(|l| l == "The jackal releases you!") {
            released = true;
            assert!(blows(&ev, a).contains(&b));
            break;
        }
    }
    assert!(released);
    assert_eq!(w.plight.ustuck, None);
}

// C: mhitm.c mdisplacem (mhitm.c:179-267)
#[test]
fn a_monster_fails_to_push_past_one_time_in_seven() {
    let mut w = english_room();
    let jackal = foe(&mut w, M::JACKAL, at(10, 8), 0, 7);
    let newt = foe(&mut w, M::NEWT, at(11, 8), 0, 2);
    let at_of = |w: &SimulationWorld| (w.arena.actors[jackal].coord, w.arena.actors[newt].coord);
    let mut ev = Vec::new();
    w.attach_tape(vec![push(0)]);
    assert_eq!(w.mdisplacem(jackal, newt, false, &mut ev), MAttk::MISS);
    assert_eq!(at_of(&w), (at(10, 8), at(11, 8)));
    assert!(ev.is_empty());
    // it hides, sleeps, waits for the hero and eats: it is pushed awake
    let n = &mut w.arena.actors[newt].mon;
    (n.mundetected, n.msleeping, n.meating) = (true, true, 3);
    n.mstrategy = 0x2000_0000 | 0x1000_0000 | 0x5; // STRAT_WAITFORU, STRAT_CLOSE
    w.attach_tape(vec![push(1)]);
    assert_eq!(w.mdisplacem(jackal, newt, false, &mut ev), MAttk::HIT);
    assert_eq!(at_of(&w), (at(11, 8), at(10, 8)));
    let n = &w.arena.actors[newt].mon;
    assert!(!n.mundetected && !n.msleeping);
    assert_eq!((n.mstrategy, n.meating), (0x5, 0));
    assert_eq!(lines(&ev), ["The jackal moves the newt out of its way!"]);
    // a mimic's disguise is dropped; quietly, nothing is said
    w.arena.actors[newt].mon.m_ap_type = MApType::Object;
    let mut ev = Vec::new();
    w.attach_tape(vec![push(6)]);
    assert_eq!(w.mdisplacem(jackal, newt, true, &mut ev), MAttk::HIT);
    assert_eq!(w.arena.actors[newt].mon.m_ap_type, MApType::Nothing);
    assert!(lines(&ev).is_empty());
    // a grid bug pushes nobody on a diagonal, after the draw
    let bug = foe(&mut w, M::GRID_BUG, at(12, 9), 0, 2);
    w.attach_tape(vec![push(3)]);
    assert_eq!(w.mdisplacem(bug, newt, false, &mut ev), MAttk::MISS);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.arena.actors[bug].coord, at(12, 9));
}

// C: mhitm.c mdisplacem (mhitm.c:217-243)
#[test]
fn a_cockatrice_cannot_be_pushed_bare_handed() {
    let mut w = english_room();
    let dwarf = foe(&mut w, M::DWARF, at(10, 8), 2, 10);
    w.arena.actors[dwarf].sex = Some(ActorSex::Male);
    let cock = foe(&mut w, M::COCKATRICE, at(11, 8), 5, 20);
    // with gloves on, it pushes it aside
    let gloves = give(&mut w, dwarf, K::LEATHER_GLOVES);
    w.arena.items[gloves].obj.owornmask = WornMask::W_ARMG.bits();
    let mut ev = Vec::new();
    w.attach_tape(vec![push(3)]);
    assert_eq!(w.mdisplacem(dwarf, cock, false, &mut ev), MAttk::HIT);
    assert_eq!(
        lines(&ev),
        ["The dwarf moves the cockatrice out of his way!"]
    );
    // bare-handed it turns to stone where it stands
    w.arena.items[gloves].obj.owornmask = 0;
    let mut ev = Vec::new();
    w.attach_open_tape(vec![push(3)]);
    assert_eq!(w.mdisplacem(dwarf, cock, false, &mut ev), MAttk::AGR_DIED);
    let said = [
        "The dwarf tries to move the cockatrice out of his way.",
        "The dwarf turns to stone!",
    ];
    assert_eq!(lines(&ev)[..2], said);
    assert_eq!(w.arena.actors[dwarf].hp, 0);
    assert_eq!(w.arena.actors[cock].coord, at(10, 8));
    // a golem becomes a stone golem (mon_to_stone, mon.c:3748-3760): no
    // swap; newcham draws mgender_from_permonst's rn2(10), the stone golem
    // being of no one sex (mon.c:5269)
    let golem = foe(&mut w, M::PAPER_GOLEM, at(9, 8), 3, 20);
    let mut ev = Vec::new();
    let gender = draw("rn2", 10, 3, "mgender_from_permonst mon.c:5269");
    w.attach_tape(vec![push(2), gender]);
    assert_eq!(w.mdisplacem(golem, cock, false, &mut ev), MAttk::HIT);
    assert_eq!(w.arena.actors[golem].coord, at(9, 8));
    let now = ["The paper golem solidifies...", "Now it's a stone golem."];
    assert_eq!(lines(&ev), now);
    // a pet that dies so out of the hero's sight: a peculiarly sad feeling
    for y in 5..=15 {
        w.level.set_tile(at(15, y), Tile::Stone);
    }
    let dog = pet(&mut w, M::LITTLE_DOG, at(10, 9));
    let mut ev = Vec::new();
    w.attach_open_tape(vec![push(4)]);
    assert_eq!(w.mdisplacem(dog, cock, false, &mut ev), MAttk::AGR_DIED);
    let sad = "You have a peculiarly sad feeling for a moment, then it passes.";
    assert_eq!(lines(&ev), [sad]);
}
