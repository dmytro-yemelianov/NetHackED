//! M6a L1: the locks of doors and boxes, against C's traces and by the C lines
//! that no trace reaches.

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::LockAct;
use nethacked_sim::occupation::Occupation;
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use nethacked_types::{Alignment, Coord, DoorState, Tile};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, give, room, spawn, HERO};

const EAST: Coord = Coord::new_unchecked(HERO.0 + 1, HERO.1);

/// The traces that agree with C to the end.
const WHOLE: [&str; 9] = [
    "force-shatter",
    "lock-box",
    "lock-card",
    "lock-close",
    "lock-door",
    "lock-key",
    "lock-open",
    "force-blade",
    "force-blunt",
];

// C: lock.c picklock, pick_lock, doforce, forcelock, doopen_indir, doclose
#[test]
fn the_traces_of_locks_replay_whole() {
    let mut bad = Vec::new();
    for name in WHOLE {
        let r = replay_turns(&oracle::load(name));
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        if end.is_some() || r.agreed != r.played {
            bad.push(format!("{name}: {} agreed, {end:?}", r.agreed));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn said(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    said(&w.step_player_action(action))
}

/// The answers, one after the other; what the last one led to.
fn answer(w: &mut SimulationWorld, replies: &[&str]) -> Vec<String> {
    let reply = |r: &str| match r {
        "yes" => Reply::Yes,
        "no" => Reply::No,
        "q" => Reply::Quit,
        key => Reply::Text(key.into()),
    };
    let step = |r: &&str| act(w, ActionAst::Answer(reply(r)));
    replies.iter().map(step).last().unwrap_or_default()
}

/// [`room`] with `kinds` in the hero's pack, a door east, and the draws of `seed`.
fn doorway(seed: u64, state: DoorState, trapped: bool, kinds: &[K]) -> SimulationWorld {
    let mut w = room();
    w.rng = rand::SeedableRng::seed_from_u64(seed);
    w.level.set_tile(EAST, Tile::Door { state, trapped });
    let hero = w.player_id;
    for kind in kinds {
        give(&mut w, hero, *kind);
    }
    w
}

fn door(w: &SimulationWorld) -> (DoorState, bool) {
    match w.level.get_tile(EAST) {
        Tile::Door { state, trapped } => (*state, *trapped),
        other => panic!("{other:?}"),
    }
}

/// A box under the hero.
fn box_here(w: &mut SimulationWorld, kind: K, locked: bool) -> ItemId {
    let b = drop_at(w, at(HERO.0, HERO.1), kind);
    w.arena.items[b].locked = locked;
    let known = &mut w.arena.items[b].obj;
    (known.bknown, known.lknown, known.cknown) = (false, false, false);
    b
}

fn asked(w: &SimulationWorld) -> Option<String> {
    w.pending_question().map(|q| q.text)
}

// C: lock.c:299-338 autokey, :876-881 doopen_indir's autounlock
#[test]
fn a_locked_door_asks_for_the_best_of_her_tools_and_walking_into_it_is_free() {
    let tools = [K::CREDIT_CARD, K::LOCK_PICK, K::SKELETON_KEY];
    for (n, name) in [(1, "your credit card"), (2, "your lock pick")] {
        let mut w = doorway(1, DoorState::Locked, false, &tools[..n]);
        let lines = act(&mut w, ActionAst::OpenDoor(EAST));
        assert_eq!(lines, ["This door is locked."]);
        assert_eq!(asked(&w), Some(format!("Unlock it with {name}?")));
    }
    let mut w = doorway(1, DoorState::Locked, false, &tools);
    let turn = w.scheduler.turn;
    act(&mut w, ActionAst::Move(nethacked_types::Direction::East));
    assert_eq!(asked(&w).unwrap(), "Unlock it with your key?");
    assert!(answer(&mut w, &["no"]).is_empty());
    assert_eq!((w.scheduler.turn, w.pending.is_none()), (turn, true));
    act(&mut w, ActionAst::OpenDoor(EAST));
    let lines = answer(&mut w, &["yes"]);
    assert_eq!(lines, ["You succeed in unlocking the door."]);
    assert_eq!(door(&w), (DoorState::Closed, false));
    assert!(w.scheduler.turn > turn);
}

// C: lock.c:73-88 picklock's give up, :374-403 pick_lock's resume, :586-603
#[test]
fn an_attempt_goes_on_where_it_stopped_and_ends_after_fifty_moves() {
    let mut w = doorway(1, DoorState::Locked, false, &[K::SKELETON_KEY]);
    w.level.flags.rndmongen = false; // no monster comes to stop her
    act(&mut w, ActionAst::Apply(0));
    assert_eq!(asked(&w).unwrap(), "In what direction?");
    answer(&mut w, &["l"]);
    assert_eq!(asked(&w).unwrap(), "Unlock it?");
    // the attempt that a monster stopped, without a chance
    let hero = w.player_id;
    let key = w.arena.items_carried_by(hero)[0];
    w.pending = None;
    w.carry.xlock.door = Some(EAST);
    w.carry.xlock.picktyp = i32::from(K::SKELETON_KEY.0);
    (w.carry.xlock.usedtime, w.carry.xlock.chance) = (1, 0);
    let lines = act(&mut w, ActionAst::Apply(0));
    assert_eq!(
        lines,
        [
            "You resume your attempt at unlocking the door.",
            "You give up your attempt at unlocking the door."
        ]
    );
    assert_eq!((w.carry.xlock.usedtime, door(&w).0), (0, DoorState::Locked));
    assert!(w.arena.items.contains_key(key));
}

// C: lock.c:118-136 picklock's trapped door, :107-115 the Master Key
#[test]
fn the_trap_of_a_door_goes_off_unless_the_master_key_finds_it() {
    let picks = |bless: bool| {
        let mut w = doorway(3, DoorState::Locked, true, &[K::SKELETON_KEY]);
        let hero = w.player_id;
        w.arena.actors[hero].hp = 200;
        let key = w.arena.items_carried_by(hero)[0];
        if bless {
            // whom the key does not blast (artifact.c touch_artifact)
            w.role_id = Some(nethacked_data::RoleId::Rogue);
            w.arena.actors[hero].alignment = Alignment::Chaotic;
            w.arena.items[key].artifact_id = Some("ART_MASTER_KEY_OF_THIEVERY".into());
            w.arena.items[key].buc = Buc::Blessed;
        }
        act(&mut w, ActionAst::Apply(0));
        let lines = answer(&mut w, &["l", "yes"]);
        (w, lines)
    };
    let (w, lines) = picks(false);
    assert_eq!(lines[0], "You succeed in unlocking the door.");
    assert!(lines[1].starts_with("KABOOM!!"), "{lines:?}");
    assert_eq!(door(&w), (DoorState::NoDoor, false));
    let (mut w, _) = picks(true);
    assert_eq!(asked(&w).unwrap(), "Do you want to try to disarm it?");
    assert_eq!(
        answer(&mut w.clone(), &["no"]),
        ["You stop unlocking the door."]
    );
    let lines = answer(&mut w, &["yes"]);
    assert_eq!(
        lines,
        ["You succeed in disarming the trap.  The door is still locked."]
    );
    assert_eq!(door(&w), (DoorState::Locked, false));
}

// C: lock.c:436-545 pick_lock over a pile of boxes, :52,62-63 lock_action
#[test]
fn over_a_pile_she_is_asked_of_each_box_and_no_goes_on() {
    let mut w = doorway(
        1,
        DoorState::Locked,
        false,
        &[K::CREDIT_CARD, K::SKELETON_KEY],
    );
    act(&mut w, ActionAst::Apply(0));
    assert_eq!(
        answer(&mut w, &["."]),
        ["There doesn't seem to be any sort of lock here."]
    );
    box_here(&mut w, K::LARGE_BOX, false);
    let chest = box_here(&mut w, K::CHEST, true);
    let turn = w.scheduler.turn;
    act(&mut w, ActionAst::Apply(0));
    answer(&mut w, &["."]);
    assert_eq!(asked(&w).unwrap(), "There is a chest here; unlock it?");
    answer(&mut w, &["no"]);
    assert_eq!(asked(&w).unwrap(), "There is a large box here; lock it?");
    answer(&mut w, &["q"]);
    assert_eq!(w.scheduler.turn, turn);
    act(&mut w, ActionAst::Apply(0));
    let lines = answer(&mut w, &[".", "yes"]);
    assert_eq!(lines, ["You succeed in unlocking the chest."]);
    assert!(!w.arena.items[chest].locked);
    // a card only opens, and a broken lock is past help
    act(&mut w, ActionAst::Apply(1));
    let lines = answer(&mut w, &[".", "yes"]);
    assert_eq!(lines, ["You can't do that with a credit card."]);
    w.arena.items[chest].obj.obroken = true;
    act(&mut w, ActionAst::Apply(0));
    answer(&mut w, &["."]);
    assert!(asked(&w).unwrap().ends_with("here; fix its lock?"));
    let lines = answer(&mut w, &["yes"]);
    assert_eq!(lines, ["You can't fix its broken lock with a key."]);
}

fn wield(w: &mut SimulationWorld) {
    act(w, ActionAst::Wield(0));
}

// C: lock.c:688-754 doforce, :219-240 forcelock
#[test]
fn force_wants_a_weapon_that_forces_and_a_lock_that_holds() {
    let refused = |kinds: &[K]| {
        let mut w = doorway(1, DoorState::Closed, false, kinds);
        if !kinds.is_empty() {
            wield(&mut w);
        }
        act(&mut w, ActionAst::Force)
    };
    for (kinds, how) in [
        (&[][..], "when not wielding a"),
        (&[K::LOCK_PICK], "without a proper"),
        (&[K::FLAIL], "with that"),
    ] {
        let line = format!("You can't force anything {how} weapon.");
        assert_eq!(refused(kinds), [line]);
    }
    let mut w = doorway(1, DoorState::Closed, false, &[K::LONG_SWORD]);
    wield(&mut w);
    assert_eq!(
        act(&mut w, ActionAst::Force),
        ["You decide not to force the issue."]
    );
    let b = box_here(&mut w, K::LARGE_BOX, false);
    assert_eq!(
        act(&mut w, ActionAst::Force),
        [
            "There is a large box here, but its lock is already unlocked.",
            "You decide not to force the issue."
        ]
    );
    w.arena.items[b].locked = true;
    act(&mut w, ActionAst::Force);
    let lines = answer(&mut w, &["yes"]);
    assert!(lines[0].ends_with("into a crack and pry."), "{lines:?}");
    let broken = w.arena.items[b].obj.obroken;
    let blade = !w.arena.items_carried_by(w.player_id).is_empty();
    assert_eq!(broken, blade, "the lock or the blade gives in: {lines:?}");
}

fn stands_there(w: &mut SimulationWorld) -> ActorId {
    spawn(w, M::NEWT, EAST)
}

// C: lock.c:931-945 obstructed, :765-767 stumble_on_door_mimic
#[test]
fn what_is_in_the_doorway_keeps_the_door_open() {
    let mut w = doorway(1, DoorState::Open, false, &[]);
    let newt = stands_there(&mut w);
    let lines = act(&mut w, ActionAst::CloseDoor(EAST));
    assert_eq!(lines, ["The newt blocks the way!"]);
    w.arena.actors.remove(newt);
    drop_at(&mut w, EAST, K::DAGGER);
    let lines = act(&mut w, ActionAst::CloseDoor(EAST));
    assert_eq!(lines, ["Something's in the way."]);
    let lines = act(&mut w, ActionAst::CloseDoor(at(HERO.0, HERO.1)));
    assert_eq!(lines, ["You are in the way!"]);
    let mut w = doorway(1, DoorState::Closed, false, &[]);
    let mimic = spawn(&mut w, M::SMALL_MIMIC, EAST);
    let m = &mut w.arena.actors[mimic].mon;
    m.m_ap_type = MApType::Furniture;
    m.mappearance = nethacked_data::symbols::cmap::S_vcdoor as _;
    let lines = act(&mut w, ActionAst::OpenDoor(EAST));
    assert_eq!(lines[0], "That closed door actually is a small mimic!");
    assert_eq!(door(&w).0, DoorState::Closed);
}

// C: lock.c:843-846, :577 the pit; :862-871 no door there
#[test]
fn from_a_pit_and_at_no_door_her_hands_do_nothing() {
    let mut w = doorway(1, DoorState::Closed, false, &[K::LOCK_PICK]);
    drop_at(&mut w, at(HERO.0 - 1, HERO.1), K::CHEST);
    let west = at(HERO.0 - 1, HERO.1);
    let lines = act(&mut w, ActionAst::OpenDoor(west));
    assert_eq!(lines, ["Seems like something lootable over there."]);
    (w.plight.utrap, w.plight.utraptype) = (5, UTrapType::Pit);
    let edge = ["You can't reach over the edge of the pit."];
    assert_eq!(act(&mut w, ActionAst::OpenDoor(EAST)), edge);
    assert_eq!(act(&mut w, ActionAst::CloseDoor(EAST)), edge);
    act(&mut w, ActionAst::Apply(0));
    assert_eq!(answer(&mut w, &["l"]), edge);
}

// C: monmove.c:182-193 watch_on_duty, lock.c:18-27 picking_lock
#[test]
fn the_watch_warns_a_picker_once_and_then_arrests_her() {
    let mut w = doorway(5, DoorState::Locked, false, &[K::SKELETON_KEY]);
    w.level.flags.has_town = true;
    let watchman = spawn(&mut w, M::WATCHMAN, at(HERO.0 - 2, HERO.1));
    w.arena.actors[watchman].is_peaceful = true;
    let mut caught = || {
        w.carry.xlock.door = Some(EAST);
        w.moveloop.occupation = Some(Occupation::PickingLock(LockAct::UnlockDoor));
        let mut events = Vec::new();
        while w.moveloop.occupation.is_some() {
            w.watch_on_duty(watchman, &mut events);
        }
        (said(&events), w.arena.actors[watchman].is_peaceful)
    };
    let (lines, peaceful) = caught();
    assert!(lines.contains(&"\"Hey, stop picking that lock!\"".into()));
    assert_eq!(lines.last().unwrap(), "You stop unlocking the door.");
    assert!(peaceful);
    let (lines, peaceful) = caught();
    assert!(lines.contains(&"\"Halt, thief!  You're under arrest!\"".into()));
    assert!(!peaceful);
}
