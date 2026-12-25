//! What C keeps in globals about the hero, her steed, leash and quest, each
//! read back through one of its readers.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::helpless::NoMoveMsg;
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use walk::{at, put_hero, room, spawn};

fn said(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let line = |e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    w.step_player_action(action)
        .into_iter()
        .filter_map(line)
        .collect()
}

fn carried(w: &mut SimulationWorld, kind: K) -> ItemId {
    let id = walk::drop_at(w, at(10, 10), kind);
    w.arena.items[id].location = ItemLocation::CarriedBy(w.player_id);
    w.arena.items[id].obj.invlet = 'z';
    id
}

// C: uhitm.c do_attack (gu.unweapon), restore.c restgamestate
#[test]
fn the_first_bare_handed_blow_says_so_and_a_load_brings_the_reminder_back() {
    let mut w = room();
    put_hero(&mut w, at(10, 10));
    let newt = spawn(&mut w, M::STONE_GOLEM, at(11, 10));
    let strike = ActionAst::MeleeAttack(at(11, 10));
    w.marks.unweapon = true;
    let first = said(&mut w, strike.clone()).join("\n");
    assert!(first.contains("monsters with your bare hands."), "{first}");
    assert!(w.arena.actors.contains_key(newt));
    let second = said(&mut w, strike).join("\n");
    assert!(!second.contains("You begin"), "{second}");
    let saved = w.to_save_json().unwrap();
    let loaded =
        SimulationWorld::from_save_json(&saved, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert!(loaded.marks.unweapon);
}

// C: timeout.c nh_timeout (u.ucreamed, u.ugallop), dungeon.c u_on_newpos
#[test]
fn the_cream_dries_and_the_steed_shares_her_square_until_it_stops_galloping() {
    let mut w = room();
    put_hero(&mut w, at(10, 10));
    let pony = spawn(&mut w, M::PONY, at(10, 10));
    w.arena.actors[pony].is_peaceful = true;
    w.hero.mount = Some(nethacked_types::MountState { steed_id: pony });
    (w.hero.ugallop, w.plight.ucreamed) = (2, 3);
    let mut lines = Vec::new();
    for _ in 0..6 {
        lines.extend(said(&mut w, ActionAst::Wait));
    }
    assert_eq!(w.plight.ucreamed, 0);
    assert!(
        lines.iter().any(|l| l.ends_with(" stops galloping.")),
        "{lines:?}"
    );
    said(&mut w, ActionAst::Move(nethacked_types::Direction::East));
    assert_eq!(w.arena.actors[pony].coord, w.hero_coord());
}

// C: do.c canletgo (leashmon)
#[test]
fn a_tied_leash_does_not_leave_her_hand() {
    let mut w = room();
    put_hero(&mut w, at(10, 10));
    let dog = spawn(&mut w, M::LITTLE_DOG, at(11, 10));
    w.arena.actors[dog].mon.m_id = 77;
    w.arena.actors[dog].mon.mleashed = true;
    let leash = carried(&mut w, K::LEASH);
    w.arena.items[leash].obj.leashmon = 77;
    assert!(w.doname(leash).contains("(attached to "));
    let index = w.invent().iter().position(|i| *i == leash).unwrap();
    let lines = said(&mut w, ActionAst::Drop(index));
    assert_eq!(lines, ["The leash is tied around your hand."]);
}

// C: uhitm.c gulpum (nomovemsg), makemon.c makemon and mon.c mondead (the quest leader)
#[test]
fn the_digestion_line_and_the_leader_are_kept() {
    let mut w = room();
    put_hero(&mut w, at(10, 10));
    w.hero.afflictions.transient.helpless = 1;
    w.moveloop.nomovemsg = Some(NoMoveMsg::TotallyDigested);
    w.marks.digest_line = "You totally digest the newt.".into();
    assert!(said(&mut w, ActionAst::Wait).contains(&w.marks.digest_line));
    let name = nethacked_core::get_role_quest_config_or_default(w.role_name()).leader_name;
    let leader = w
        .ruleset
        .monsters
        .iter()
        .position(|d| d.name == name)
        .unwrap();
    let mon = w
        .makemon(
            Some(leader),
            Some(at(15, 10)),
            MmFlags::NONE,
            &mut Vec::new(),
        )
        .unwrap();
    assert_eq!(w.quest_state.leader_m_id, w.arena.actors[mon].mon.m_id);
    w.mondied(mon, &mut Vec::new());
    assert!(w.quest_state.leader_is_dead);
}
