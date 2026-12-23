//! M5c's seams (card X1): the shopkeeper's, priest's and guard's records, the room of each
//! square, where the hero is, and the new commands' way to their stubs.

use nethacked_arena::{Egd, Epri, Eshk};
use nethacked_data::{create_monster_record, MonsterSpeciesId};
use nethacked_dungeon::room::{NO_ROOM, ROOMOFFSET};
use nethacked_sim::{ActionAst, GameEvent, RunMode, SimulationWorld};
use nethacked_types::{Coord, Direction};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    one_hero::new(11)
}

fn spawn(sim: &mut SimulationWorld, c: Coord) -> nethacked_arena::ActorId {
    let rec = create_monster_record(MonsterSpeciesId::JACKAL, c, &mut sim.rng.clone());
    sim.arena.spawn_actor(rec)
}

fn reload(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

fn beside_hero(w: &SimulationWorld) -> Coord {
    let h = w.hero_coord();
    Coord::new_unchecked(h.x + 1, h.y)
}

#[test]
fn a_shopkeeper_record_survives_save() {
    let mut w = world();
    let at = beside_hero(&w);
    let id = spawn(&mut w, at);
    let mut eshk = Eshk::neweshk(7);
    eshk.robbed = 12;
    eshk.credit = 3;
    eshk.following = true;
    eshk.customer = "Hero".into();
    w.arena.actors[id].mon.isshk = true;
    w.arena.actors[id].mon.eshk = Some(eshk.clone());
    let back = reload(&w);
    assert_eq!(back.arena.actors[id].mon.eshk.as_deref(), Some(&*eshk));
}

#[test]
fn an_angry_priest_record_survives_save() {
    let mut w = world();
    let at = beside_hero(&w);
    let id = spawn(&mut w, at);
    let mut epri = Epri::newepri(8);
    epri.shralign = -1;
    epri.hostile_time = 99;
    w.arena.actors[id].mon.epri = Some(epri.clone());
    let back = reload(&w);
    assert_eq!(back.arena.actors[id].mon.epri, Some(epri));
}

#[test]
fn a_vault_guard_record_survives_level_change() {
    let mut w = world();
    let at = beside_hero(&w);
    let id = spawn(&mut w, at);
    let mut egd = Egd::newegd(9);
    egd.vroom = 4;
    egd.gdx = 12;
    egd.witness = 2;
    w.arena.actors[id].mon.egd = Some(egd.clone());
    let mut back = reload(&w);
    assert_eq!(back.arena.actors[id].mon.egd.as_deref(), Some(&*egd));
    let down = back.level.stairs_down;
    back.arena.actors.get_mut(back.player_id).unwrap().coord = down;
    back.step_player_action(ActionAst::Descend);
    back.step_player_action(ActionAst::Ascend);
    let again = back
        .arena
        .actors
        .iter()
        .find_map(|(_, a)| a.mon.egd.as_deref().cloned());
    assert_eq!(again, Some(*egd));
}

#[test]
fn an_unpaid_flag_survives_save() {
    let mut w = world();
    let item = w.arena.items_carried_by(w.player_id)[0];
    w.arena.items[item].obj.unpaid = true;
    w.arena.items[item].obj.no_charge = true;
    let back = reload(&w);
    assert!(back.arena.items[item].obj.unpaid && back.arena.items[item].obj.no_charge);
}

#[test]
fn every_square_of_a_room_knows_its_room() {
    let w = world();
    assert!(!w.level.rooms.is_empty());
    for (i, room) in w.level.rooms.iter().take(w.level.nroom).enumerate() {
        if room.irregular || room.nsubrooms > 0 {
            continue; // its rectangle is not all its own
        }
        for y in room.rect.y1 + 1..room.rect.y2 {
            for x in room.rect.x1 + 1..room.rect.x2 {
                let c = Coord::new_unchecked(x, y);
                assert_eq!(usize::from(w.level.roomno(c)), i + usize::from(ROOMOFFSET));
            }
        }
    }
    assert_eq!(w.level.roomno(Coord::new_unchecked(0, 0)), NO_ROOM);
}

/// C allmain.c:808-810: `newgame` puts the hero on the up stairs, then calls
/// `check_special_room(FALSE)`, whose `move_update` (hack.c:3631) makes the
/// stairs' room the hero's, entered; the stairs are in no shop.
// C: allmain.c newgame
#[test]
fn a_new_hero_is_in_no_shop() {
    let w = world();
    assert_eq!(w.hero_rooms.ushops, [0; 5]);
    let stairs_room = w.level.roomno(w.hero_coord());
    assert_ne!(stairs_room, NO_ROOM, "the up stairs are in a room");
    assert_eq!(w.hero_rooms.urooms, [stairs_room, 0, 0, 0, 0]);
    assert_eq!(w.hero_rooms.uentered, [stairs_room, 0, 0, 0, 0]);
    assert_eq!(w.hero_rooms.uinvault, 0);
    assert_eq!(w.move_ctx.run, 0);
}

#[test]
fn the_new_commands_reach_their_stubs() {
    let mut w = world();
    w.take_entered_stubs();
    // R1: the rush runs to its end in the command (C `context.mv`, `multi`)
    w.step_player_action(ActionAst::Run(Direction::West, RunMode::Rush));
    assert!((w.move_ctx.run, w.move_ctx.mv, w.moveloop.multi) == (0, false, 0));
    let at = beside_hero(&w);
    let shk = spawn(&mut w, at);
    let m = &mut w.arena.actors[shk];
    (m.mon.isshk, m.is_peaceful) = (true, true);
    let mut eshk = Eshk::neweshk(m.mon.m_id);
    eshk.shknam = "Asidonhopo".into();
    m.mon.eshk = Some(eshk);
    let events = w.step_player_action(ActionAst::Chat(Direction::East));
    // C shk.c:5586: a keeper with less than 50 zorkmids; a jackal's bark is no
    // speech (muteshk)
    let said = "Asidonhopo indicates that business is bad.";
    assert!(
        events
            .iter()
            .any(|e| matches!(e, GameEvent::LogMessage { text } if text == said)),
        "{events:?}"
    );
    // C invent.c:3838: `billx = *u.ushops && doinvbill(0)`: a count, no time
    let turn = w.scheduler.turn;
    assert!(w.step_player_action(ActionAst::InventoryBill).is_empty());
    assert_eq!((w.doinvbill(0), w.scheduler.turn), (0, turn));
}
