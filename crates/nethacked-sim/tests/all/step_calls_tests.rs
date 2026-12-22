//! The C calls of the hero's step, blow and throw (card Q2): the load that
//! stops a step, a holder's grip, an impaired hero's way, the edge of the
//! map, a closed door in the way, the face a pie lands on and an artifact
//! light let go.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/stacks.rs"]
mod stacks;
#[path = "support/walk.rs"]
mod walk;

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::oracle::Draw;
use nethacked_sim::{ActionAst, RunMode, SimulationWorld};
use nethacked_types::{Coord, Direction, DoorState, Tile};
use stacks::{act, carry, hero, HERE};
use walk::{at, put_hero, room, spawn, HERO};

const EAST: Coord = Coord::new_unchecked(11, 5);

fn draws(d: &[(&str, i64, i64)]) -> Vec<Draw> {
    let draw = |(func, arg, result): &(&str, i64, i64)| Draw {
        func: (*func).into(),
        args: vec![*arg],
        result: *result,
        site: String::new(),
    };
    d.iter().map(draw).collect()
}

// C: hack.c carrying_too_much (hack.c:2629)
#[test]
fn an_overloaded_hero_collapses_under_her_load() {
    let mut w = hero();
    let rocks = carry(&mut w, K::ROCK, 1);
    w.arena.items[rocks].quantity = w.hero_weight_capacity() * 3 / 10 + 10;
    let wt = w.weight(rocks);
    w.arena.items[rocks].weight = wt;
    let said = act(&mut w, ActionAst::Move(Direction::East));
    assert_eq!(said[0], "You collapse under your load.", "{said:?}");
    assert_eq!(w.hero_coord(), HERE);
}

/// The room of `walk` with an owlbear east of the hero that holds her.
fn held() -> (SimulationWorld, nethacked_arena::ActorId) {
    let mut w = room();
    w.vision_recalc();
    let owlbear = spawn(&mut w, M::OWLBEAR, at(HERO.0 + 1, HERO.1));
    w.set_ustuck(Some(owlbear));
    (w, owlbear)
}

// C: hack.c escape_from_sticky_mon (hack.c:2664-2676)
#[test]
fn a_hostile_holder_keeps_the_hero_who_steps_away() {
    let (mut w, owlbear) = held();
    w.attach_open_tape(draws(&[("rn2", 40, 5)]));
    let said = act(&mut w, ActionAst::Move(Direction::West));
    assert_eq!(said[0], "You cannot escape from the owlbear!", "{said:?}");
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
    assert_eq!(w.plight.ustuck, Some(owlbear));
}

// C: hack.c escape_from_sticky_mon (hack.c:2681-2686)
#[test]
fn a_held_hero_may_pull_free() {
    let (mut w, _) = held();
    w.attach_open_tape(draws(&[("rn2", 40, 1)]));
    let said = act(&mut w, ActionAst::Move(Direction::West));
    assert_eq!(said[0], "You pull free from the owlbear.", "{said:?}");
    assert_eq!(w.hero_coord(), at(HERO.0 - 1, HERO.1));
    assert_eq!(w.plight.ustuck, None);
}

// C: hack.c escape_from_sticky_mon (hack.c:2664-2670): a sleeping holder
// rolls on 8, and a 3 frees it to move next turn.
#[test]
fn a_sleeping_holder_wakes_on_a_three() {
    let (mut w, owlbear) = held();
    w.arena.actors[owlbear].mon.mcanmove = false;
    w.arena.actors[owlbear].mon.msleeping = true;
    w.attach_open_tape(draws(&[("rn2", 8, 3)]));
    let said = act(&mut w, ActionAst::Move(Direction::West));
    assert_eq!(said[0], "You cannot escape from the owlbear!", "{said:?}");
    let m = &w.arena.actors[owlbear].mon;
    assert!(!m.msleeping);
}

// C: hack.c impaired_movement, cmd.c confdir; decl.c dirs_ord
#[test]
fn a_confused_hero_steps_the_way_of_dirs_ord() {
    for (k, want) in [
        (0, Coord::new_unchecked(9, 5)),
        (1, Coord::new_unchecked(10, 4)),
    ] {
        let mut w = hero();
        w.hero.afflictions.transient.confused = 100;
        w.attach_open_tape(draws(&[("rn2", 5, 0), ("rn2", 8, k)]));
        act(&mut w, ActionAst::Move(Direction::South));
        assert_eq!(w.hero_coord(), want, "dirs_ord[{k}]");
    }
}

// C: hack.c impaired_movement: a way into rock is drawn again
#[test]
fn a_stunned_hero_draws_again_at_the_rock() {
    let mut w = hero();
    w.level.set_tile(Coord::new_unchecked(9, 5), Tile::Stone);
    w.hero.afflictions.transient.stunned = 100;
    w.attach_open_tape(draws(&[("rn2", 8, 0), ("rn2", 8, 2)]));
    act(&mut w, ActionAst::Move(Direction::South));
    assert_eq!(w.hero_coord(), EAST);
}

// C: hack.c move_out_of_bounds: no time passes
#[test]
fn the_edge_of_the_map_takes_no_time() {
    let mut w = hero();
    put_hero(&mut w, Coord::new_unchecked(1, 5));
    let turn = w.scheduler.turn;
    let said = act(&mut w, ActionAst::Move(Direction::West));
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(w.hero_coord(), Coord::new_unchecked(1, 5));
    assert_eq!(w.scheduler.turn, turn);
}

fn closed_door_east() -> SimulationWorld {
    let mut w = hero();
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(EAST, door);
    w
}

// C: hack.c test_move (hack.c:1086-1111): the door opened by walking into it
// leaves the hero where she was, so `context.move` is 0
#[test]
fn walking_into_a_closed_door_opens_it_in_no_time() {
    let mut w = closed_door_east();
    let turn = w.scheduler.turn;
    let said = act(&mut w, ActionAst::Move(Direction::East));
    let opened = matches!(
        w.level.get_tile(EAST),
        Tile::Door {
            state: DoorState::Open,
            ..
        }
    );
    let stuck = said.first().is_some_and(|l| l == "The door resists!");
    assert!(opened || stuck, "{said:?}");
    assert_eq!(w.hero_coord(), HERE);
    assert_eq!(w.scheduler.turn, turn);
}

// C: hack.c test_move (hack.c:1113-1129)
#[test]
fn a_fumbling_hero_bumps_into_a_door() {
    let mut w = closed_door_east();
    w.hero_props.get_mut(Prop::Fumbling).extrinsic = WornMask::W_ARMF.bits();
    let turn = w.scheduler.turn;
    let said = act(&mut w, ActionAst::Move(Direction::East));
    assert_eq!(said[0], "Ouch!  You bump into a door.", "{said:?}");
    assert_eq!(w.hero_coord(), HERE);
    assert_eq!(w.scheduler.turn, turn + 1);
}

// C: hack.c test_move (hack.c:1130-1131): a running hero does not open it
#[test]
fn a_running_hero_finds_the_door_closed() {
    let mut w = closed_door_east();
    let said = act(&mut w, ActionAst::Run(Direction::East, RunMode::Rush));
    assert_eq!(said[0], "That door is closed.", "{said:?}");
    assert!(matches!(
        w.level.get_tile(EAST),
        Tile::Door {
            state: DoorState::Closed,
            ..
        }
    ));
}

// C: dothrow.c toss_up (dothrow.c:1288-1326)
#[test]
fn a_cream_pie_thrown_up_lands_on_the_face() {
    let mut w = hero();
    // a stream where the pie lands on her face: C's
    // rndencode draw (allmain.c:72) moved the old one
    w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(2);
    carry(&mut w, K::CREAM_PIE, 1);
    let up = ActionAst::Throw {
        item: 0,
        count: None,
        shotlimit: Some(1),
        dir: Some(Direction::Up),
    };
    let said = act(&mut w, up);
    assert!(
        said.iter()
            .any(|l| l == "You've got it all over your face!"),
        "{said:?}"
    );
    assert!(w.plight.ucreamed > 0);
    assert!(w.blind());
    assert!(w.invent().is_empty());
}

// C: wield.c setuwep (wield.c:115-119)
#[test]
fn a_lit_artifact_let_go_stops_shining() {
    let mut w = hero();
    let sunsword = carry(&mut w, K::LONG_SWORD, 1);
    w.arena.items[sunsword].artifact_id = Some("ART_SUNSWORD".into());
    w.arena.items[sunsword].obj.known = true;
    w.arena.items[sunsword].obj.dknown = true;
    act(&mut w, ActionAst::Wield(0));
    w.arena.items[sunsword].obj.lamplit = true;
    let dagger = carry(&mut w, K::DAGGER, 1);
    let idx = stacks::index(&w, dagger);
    let said = act(&mut w, ActionAst::Wield(idx));
    // C Tobjnam(olduwep, "stop")
    let line = "The long sword named Sunsword stops shining.";
    assert!(said.iter().any(|l| l == line), "{said:?}");
    assert!(!w.arena.items[sunsword].obj.lamplit);
}

// C: uhitm.c hmon_hitmon_weapon_melee (uhitm.c:960-965), backstabbable
#[test]
fn a_rogue_strikes_a_fleeing_monster_from_behind() {
    let config = nethacked_data::CharacterConfig {
        role: nethacked_data::RoleId::Rogue,
        ..nethacked_data::CharacterConfig::default()
    };
    let mut w = one_hero::with(5, config);
    w.set_locale(nethacked_types::Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = HERE;
    w.vision_recalc();
    let ogre = spawn(&mut w, M::OGRE, EAST);
    w.arena.actors[ogre].speed = 0;
    let mut said = Vec::new();
    for _ in 0..40 {
        // a miss lets it run: both are put back
        w.arena.actors[pid].coord = HERE;
        w.arena.actors[ogre].coord = EAST;
        w.arena.actors[ogre].hp = 200;
        w.arena.actors[ogre].is_fleeing = true;
        said = act(&mut w, ActionAst::Move(Direction::East));
        if said.iter().any(|l| l == "You strike the ogre from behind!") {
            return;
        }
    }
    panic!("no backstab in 40 blows: {said:?}");
}
