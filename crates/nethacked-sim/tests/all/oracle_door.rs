//! Replays the C traces of `o` `l` at a closed door (C: lock.c doopen_indir)
//! and of a locked door through `step_player_action(ActionAst::OpenDoor)`.

use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, Trace};
use nethacked_sim::{ActionAst, Coord, DoorState, GameEvent, SimulationWorld, Tile};
use nethacked_types::Locale;

const HERE: Coord = Coord::new_unchecked(10, 5);
const EAST: Coord = Coord::new_unchecked(11, 5);

/// The scenario's level: the hero at (10,5), a door east of her, no
/// monsters, the hero's state from the trace header.
fn world(t: &Trace, door: DoorState) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(1);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    w.level.set_tile(HERE, Tile::Room);
    let closed = Tile::Door {
        state: door,
        trapped: false,
    };
    w.level.set_tile(EAST, closed);
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    oracle::hero_from_header(&mut w, t);
    w
}

/// The lines a player reads: log lines, and the agent's line for an opened
/// door (`Messages::door_opens`, lock.c:906).
fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        GameEvent::DoorToggled {
            new_state: DoorState::Open,
            ..
        } => Some(Messages::door_opens(Locale::En).to_string()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn door_state(w: &SimulationWorld) -> Option<DoorState> {
    match w.level.get_tile(EAST) {
        Tile::Door { state, .. } => Some(*state),
        _ => None,
    }
}

#[test]
fn door_opens_or_resists_as_in_c() {
    let mut resisted = 0;
    for i in 1..=13 {
        let name = format!("door-open-{i:02}");
        let t = oracle::load(&name);
        let mut w = world(&t, DoorState::Closed);
        w.attach_tape(oracle::draws(&t));
        let events = w.step_player_action(ActionAst::OpenDoor(EAST));
        assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
        let c_msgs = oracle::messages(&t);
        assert_eq!(lines(&events), c_msgs, "{name}: messages");
        let opened = c_msgs.iter().any(|m| m == "The door opens.");
        let want = if opened {
            DoorState::Open
        } else {
            DoorState::Closed
        };
        assert_eq!(door_state(&w), Some(want), "{name}: door");
        let moves: u64 = t.end["moves"].parse().unwrap();
        assert_eq!(w.scheduler.turn, moves, "{name}: moves");
        resisted += usize::from(!opened);
    }
    assert_eq!(resisted, 1, "door-open-07 resists, the others open");
}

#[test]
fn a_locked_door_says_so_without_a_draw_or_a_turn() {
    let t = oracle::load("door-open-01");
    let mut w = world(&t, DoorState::Locked);
    w.attach_tape(Vec::new());
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::OpenDoor(EAST));
    assert_eq!(lines(&events), ["This door is locked."]);
    assert_eq!(door_state(&w), Some(DoorState::Locked));
    assert_eq!(w.scheduler.turn, turn, "no time passes");
}

#[test]
fn a_door_that_is_not_closed_is_named_as_in_c() {
    let t = oracle::load("door-open-01");
    let cases = [
        (DoorState::Open, "This door is already open."),
        (DoorState::Broken, "This door is broken."),
        (DoorState::NoDoor, "This doorway has no door."),
    ];
    for (state, text) in cases {
        let mut w = world(&t, state);
        w.attach_tape(Vec::new());
        let events = w.step_player_action(ActionAst::OpenDoor(EAST));
        assert_eq!(lines(&events), [text], "{state:?}");
    }
    let mut w = world(&t, DoorState::Closed);
    w.level.set_tile(EAST, Tile::Room);
    let events = w.step_player_action(ActionAst::OpenDoor(EAST));
    assert_eq!(lines(&events), ["You see no door there."]);
}

/// C doopen_indir (lock.c): `if (Confusion || Stunned) res = ECMD_TIME`,
/// returned by the no-door and not-closed arms: an impaired hero spends
/// the move whatever she finds.
#[test]
fn an_impaired_hero_spends_the_move_on_a_missing_door() {
    let t = oracle::load("door-open-01");
    for (state, confused, text) in [
        (None, true, "You see no door there."),
        (Some(DoorState::Open), false, "This door is already open."),
    ] {
        let mut w = world(&t, state.unwrap_or(DoorState::Closed));
        // the same on every side: getdir lets an impaired hero stray
        let here = w.hero_coord();
        let what = w.level.get_tile(EAST).clone();
        let what = state.map_or(Tile::Room, |_| what);
        for (x, y) in (0..9).map(|i| (here.x + i % 3 - 1, here.y + i / 3 - 1)) {
            if (x, y) != (here.x, here.y) {
                (w.level).set_tile(Coord::new_unchecked(x, y), what.clone());
            }
        }
        let impaired = &mut w.hero.afflictions.transient;
        if confused {
            impaired.confused = 50;
        } else {
            impaired.stunned = 50;
        }
        let turn = w.scheduler.turn;
        let events = w.step_player_action(ActionAst::OpenDoor(EAST));
        assert_eq!(lines(&events), [text]);
        assert_eq!(w.scheduler.turn, turn + 1, "{text}");
    }
}
