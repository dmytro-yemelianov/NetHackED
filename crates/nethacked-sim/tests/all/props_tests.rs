//! The hero's property model (C `u.uprops[]`, youprop.h): the sources of
//! the level abilities (attrib.c adjabil), the timeouts of nh_timeout
//! (timeout.c) and the predicates' extrinsic part.

use nethacked_data::props::intrinsic::{FROMEXPER, FROMFORM, FROMOUTSIDE, FROMRACE, TIMEOUT};
use nethacked_data::{CharacterConfig, Gender, Prop, RaceId, RoleId, WornMask};
use nethacked_sim::{ActionAst, Alignment, Coord, Direction, GameEvent, SimulationWorld, Tile};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(10, 10);

fn hero(role: RoleId, race: RaceId, alignment: Alignment) -> SimulationWorld {
    let config = CharacterConfig {
        name: "hero".into(),
        role,
        race,
        gender: Gender::Female,
        alignment,
        pettype: Default::default(),
    };
    let mut w = one_hero::with(3, config);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena
        .items
        .retain(|_, item| item.location == nethacked_arena::ItemLocation::CarriedBy(pid));
    for x in 5..=20 {
        for y in 5..=15 {
            w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    w.level.traps.clear();
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    w.moveloop.debug_mongen = true; // no random monster (C debug_mongen)
    w
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

/// C nh_timeout (timeout.c:754, 874): hearing comes back, and walls are solid again.
#[test]
fn deafness_and_walking_through_walls_end_with_their_lines() {
    let mut w = hero(RoleId::Valkyrie, RaceId::Human, Alignment::Neutral);
    for p in [Prop::Deaf, Prop::PassesWalls] {
        w.hero_props.get_mut(p).intrinsic = 1;
    }
    let said = lines(&w.step_player_action(ActionAst::Wait));
    for line in [
        "You can hear again.",
        "You're back to your normal self again.",
    ] {
        assert!(said.iter().any(|l| l == line), "{said:?}");
    }
    assert!(!w.deaf());
}

/// C elf_abil (attrib.c:95): sleep resistance at XL4, from the race.
#[test]
fn elf_sleep_res_is_fromrace() {
    let mut w = hero(RoleId::Wizard, RaceId::Elf, Alignment::Chaotic);
    w.wiz_level_change(3);
    assert!(!w.sleep_resistance());
    assert_eq!(w.uprop(Prop::SleepRes).intrinsic, 0);
    let events = w.wiz_level_change(4);
    assert!(w.sleep_resistance());
    assert_eq!(w.uprop(Prop::SleepRes).intrinsic, FROMRACE);
    assert!(lines(&events).contains(&"You feel awake!".to_string()));
    w.wiz_level_change(3);
    assert!(!w.sleep_resistance());
}

/// C val_abil (attrib.c): speed at XL7, from experience.
#[test]
fn level_ability_is_fromexper() {
    let mut w = hero(RoleId::Valkyrie, RaceId::Human, Alignment::Neutral);
    assert!(!w.fast());
    // Her level-1 ability is never lost to level loss (FROMOUTSIDE).
    // Her own species resists cold too (set_uasmon, monsters.h MR_COLD).
    let cold = w.uprop(Prop::ColdRes).intrinsic;
    assert_eq!(cold, FROMEXPER | FROMOUTSIDE | FROMFORM);
    let events = w.wiz_level_change(7);
    assert!(w.fast() && !w.very_fast());
    assert_eq!(w.uprop(Prop::Fast).intrinsic, FROMEXPER);
    assert!(lines(&events).contains(&"You feel quick!".to_string()));
}

/// C u_init_misc's adjabil(0, 1) and u_init_role's Knight.
#[test]
fn level_one_abilities_arrive_with_the_hero() {
    let w = hero(RoleId::Wizard, RaceId::Orc, Alignment::Chaotic);
    assert_eq!(w.uprop(Prop::PoisonRes).intrinsic, FROMRACE | FROMOUTSIDE);
    let w = hero(RoleId::Knight, RaceId::Human, Alignment::Lawful);
    assert_eq!(w.uprop(Prop::Jumping).intrinsic, FROMOUTSIDE);
    assert!(w.jumping());
}

/// C nh_timeout: timed levitation warns at 3, holds for two turns and
/// ends at the third with float_down's line.
#[test]
fn timeout_runs_out() {
    let mut w = hero(RoleId::Valkyrie, RaceId::Human, Alignment::Neutral);
    w.set_itimeout(Prop::Levitation, 3);
    let first = w.step_player_action(ActionAst::Wait);
    assert!(lines(&first).contains(&"You wobble unsteadily in the air.".to_string()));
    w.step_player_action(ActionAst::Wait);
    assert!(w.levitation(), "still up after two turns");
    let third = w.step_player_action(ActionAst::Wait);
    assert!(!w.levitation());
    assert!(lines(&third).contains(&"You float gently to the floor.".to_string()));
}

/// youprop.h: a worn item's bit alone makes the predicate true.
#[test]
fn predicate_reads_extrinsic() {
    let mut w = hero(RoleId::Valkyrie, RaceId::Human, Alignment::Neutral);
    assert!(!w.antimagic());
    w.hero_props.get_mut(Prop::Antimagic).extrinsic = WornMask::W_ARM.bits();
    assert!(w.antimagic());
    assert_eq!(w.uprop(Prop::Antimagic).intrinsic, 0);
}

/// C nh_timeout FUMBLING: after a move the hero trips, is helpless (nomul
/// -2, one turn of it already gone at the turn's end) and, still fumbling
/// from her gloves, the timeout is armed again with rnd(20).
#[test]
fn fumbling_trips_after_a_move() {
    let mut w = hero(RoleId::Valkyrie, RaceId::Human, Alignment::Neutral);
    let fumble = w.hero_props.get_mut(Prop::Fumbling);
    fumble.extrinsic = WornMask::W_ARMG.bits();
    fumble.intrinsic = 1;
    let events = w.step_player_action(ActionAst::Move(Direction::East));
    let trips = ["You trip over your own feet.", "You slip and nearly fall."];
    let trips = [&trips[..], &["You flounder.", "You stumble."]].concat();
    assert!(lines(&events).iter().any(|l| trips.contains(&l.as_str())));
    assert_eq!(w.hero.afflictions.transient.helpless, 1);
    assert_eq!(w.multi_reason(), Some("fumbling"));
    let timeout = w.uprop(Prop::Fumbling).intrinsic & TIMEOUT;
    assert!((1..=20).contains(&timeout), "armed again: {timeout}");
    // C unmul with nomovemsg "": no line when it ends.
    let events = w.step_player_action(ActionAst::Wait);
    assert_eq!(w.hero.afflictions.transient.helpless, 0);
    assert!(!lines(&events).iter().any(|l| l.contains("move again")));
}
