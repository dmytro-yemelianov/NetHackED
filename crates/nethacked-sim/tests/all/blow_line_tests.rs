//! S7 F176: the hero's lines of a blow in melee (C uhitm.c `missum`,
//! `hmon_hitmon_msg_hit`), in place of the engine's own.

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId, WornMask};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};

#[path = "support/aim.rs"]
mod aim;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, grant, room, spawn, HERO};

/// A newt next to the hero that a blow does not kill.
fn newt(w: &mut SimulationWorld) -> ActorId {
    let id = spawn(w, M::NEWT, at(HERO.0 + 1, HERO.1));
    let m = &mut w.arena.actors[id];
    (m.hp, m.max_hp) = (100, 100);
    id
}

/// The hero's blow at `mon`, which `hit` makes sure of; its lines, and the
/// damage of a hit.
fn blow(w: &mut SimulationWorld, mon: ActorId, hit: bool) -> (Vec<String>, Option<u32>) {
    w.progress.uhitinc = 0;
    aim::aim_at(w, mon, if hit { 40 } else { -60 });
    let c = w.arena.actors[mon].coord;
    let events = w.step_player_action(ActionAst::MeleeAttack(c));
    let damage = events.iter().find_map(|e| match e {
        GameEvent::AttackLanded { damage, .. } => Some(*damage),
        _ => None,
    });
    let lines = events.into_iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    });
    (lines.collect(), damage)
}

/// C `exclam(dmg)` of a monster in view (zap.c:3547).
fn end(damage: Option<u32>) -> &'static str {
    match damage.expect("a hit") <= 4 {
        true => ".",
        false => "!",
    }
}

// C: uhitm.c:5209, 1651-1658
#[test]
fn the_hero_misses_and_hits_with_cs_lines() {
    let mut w = room();
    let newt = newt(&mut w);
    let (lines, _) = blow(&mut w, newt, false);
    assert_eq!(lines[0], "You miss the newt.");
    let (lines, damage) = blow(&mut w, newt, true);
    assert_eq!(lines[0], format!("You hit the newt{}", end(damage)));
    // a Barbarian smites
    let mut w = room();
    w.role_id = Some(RoleId::Barbarian);
    let newt_ = self::newt(&mut w);
    let (lines, damage) = blow(&mut w, newt_, true);
    assert_eq!(lines[0], format!("You smite the newt{}", end(damage)));
    // a whip lashes, before the Barbarian's smite
    let hero = w.player_id;
    let whip = walk::give(&mut w, hero, K::BULLWHIP);
    w.setworn(Some(whip), WornMask::W_WEP);
    let (lines, damage) = blow(&mut w, newt_, true);
    assert_eq!(lines[0], format!("You lash the newt{}", end(damage)));
}

// C: uhitm.c:5211, 1657: what the hero cannot see is "it", and its hit
// ends in "."
#[test]
fn a_blind_hero_misses_it_and_hits_it() {
    let mut w = room();
    let newt = newt(&mut w);
    grant(&mut w, Prop::Blinded);
    let (lines, _) = blow(&mut w, newt, false);
    assert_eq!(lines[0], "You miss it.");
    let (lines, _) = blow(&mut w, newt, true);
    assert_eq!(lines[0], "You hit it.");
}

// C: uhitm.c:5212-5213: a miss does not wake a helpless monster
#[test]
fn a_missed_sleeper_sleeps_on() {
    let mut w = room();
    let newt = newt(&mut w);
    w.arena.actors[newt].mon.msleeping = true;
    // nor does its own turn: the stealthy hero does not disturb it
    // (monmove.c disturb)
    grant(&mut w, Prop::Stealth);
    let (lines, _) = blow(&mut w, newt, false);
    assert_eq!(lines[0], "You miss the newt.");
    assert!(w.arena.actors[newt].mon.msleeping, "{lines:?}");
}

// C: uhitm.c hmon_hitmon_splitmon
#[test]
fn an_iron_blow_divides_a_pudding_and_a_wooden_one_does_not() {
    for (weapon, divides) in [(K::LONG_SWORD, true), (K::CLUB, false)] {
        let mut w = room();
        let pudding = spawn(&mut w, M::BROWN_PUDDING, at(HERO.0 + 1, HERO.1));
        let m = &mut w.arena.actors[pudding];
        (m.hp, m.max_hp, m.speed) = (100, 100, 0);
        let hero = w.player_id;
        let held = walk::give(&mut w, hero, weapon);
        w.setworn(Some(held), WornMask::W_WEP);
        let (lines, _) = blow(&mut w, pudding, true);
        let split = lines.contains(&"The brown pudding divides as you hit it!".to_string());
        assert_eq!(split, divides, "{weapon:?}: {lines:?}");
        let kind = w.arena.actors[pudding].species.clone();
        let puddings = w.arena.actors.iter().filter(|(_, a)| a.species == kind);
        assert_eq!(puddings.count(), 1 + usize::from(divides), "{weapon:?}");
        // the line of the divide is the line of the blow
        assert_eq!(
            lines.iter().any(|l| l.starts_with("You hit")),
            !divides,
            "{lines:?}"
        );
    }
}

/// The least `u.uhitinc` at which the hero's blow, every die at its
/// highest, lands on a newt that `how` leaves in some state.
fn least_sure_hit(how: fn(&mut nethacked_arena::ActorRecord)) -> i32 {
    (-10..60)
        .find(|bonus| {
            let mut w = room();
            let mon = newt(&mut w);
            how(&mut w.arena.actors[mon]);
            w.progress.uhitinc = *bonus;
            w.attach_raw(vec![19; 64]);
            let c = w.arena.actors[mon].coord;
            let events = w.step_player_action(ActionAst::MeleeAttack(c));
            events
                .iter()
                .any(|e| matches!(e, GameEvent::AttackLanded { .. }))
        })
        .expect("some bonus hits")
}

// C: uhitm.c find_roll_to_hit
#[test]
fn a_sleeping_or_helpless_target_is_easier_to_hit() {
    let awake = least_sure_hit(|_| {});
    assert_eq!(least_sure_hit(|m| m.mon.msleeping = true), awake - 2);
    assert_eq!(least_sure_hit(|m| m.mon.mcanmove = false), awake - 4);
    assert_eq!(least_sure_hit(|m| m.is_fleeing = true), awake - 2);
    assert_eq!(least_sure_hit(|m| m.mon.mstun = true), awake - 2);
}
