//! M6a gate 2: the traces of wave 2 that no card's table held, replayed whole,
//! and tests of two cards on one world.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::attack_tables::ZT_FIRE;
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::region::NhRect;
use nethacked_sim::oracle::{self, replay_turns, world_from_trace};
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{GameEvent, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{Coord, Direction, Tile, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, give, room, set_trap, HERO};

const HERE: Coord = Coord::new_unchecked(HERO.0, HERO.1);
const EAST: Coord = Coord::new_unchecked(HERO.0 + 1, HERO.1);
const TWO_EAST: Coord = Coord::new_unchecked(HERO.0 + 2, HERO.1);

/// The traces of wave 2 that agree to their end.
const WHOLE: [&str; 3] = ["fall-drop", "fall-throw", "fall-unpaid"];

const KICK: &str = "M7: dokick, the hero's kick";
const LOOT: &str = "M7: #loot and #tip";
const ZAP: &str = "M7: weffects and zap_dig, the hero's own zap";
const STATUE: &str = "M7: break_statue";
const CAMERA: &str = "M7: use_camera";
/// No defect of the engine: what is in a box that fell is on no chain that the
/// comparison of the worlds follows.
const CHAIN: &str = "card I2's finding, lane oracle: compare.rs changed_items";

/// The other traces: exactly the commands that agree, a word of what ends the
/// replay there, and who owns it.
#[rustfmt::skip]
const STOPS: [(&str, usize, &str, &str); 13] = [
    ("box-kick", 0, "obj_resists zap.c:1470", KICK),
    ("box-loot", 0, "has no action", LOOT),
    ("box-tip", 0, "has no action", LOOT),
    ("dig-shop-wall", 1, "exercise attrib.c:509", ZAP),
    ("dig-statue", 0, "fracture_rock zap.c:5561", STATUE),
    ("dig-wand", 0, "exercise attrib.c:509", ZAP),
    ("dig-wand-pit", 1, "exercise attrib.c:509", ZAP),
    ("dig-zap-pit", 1, "exercise attrib.c:509", ZAP),
    ("fall-box", 2, "is in no place", CHAIN),
    ("fall-kick", 0, "obj_resists zap.c:1470", KICK),
    ("lock-wand-locking", 0, "exercise attrib.c:509", ZAP),
    ("lock-wand-opening", 0, "exercise attrib.c:509", ZAP),
    ("unt-camera", 0, "C made 2 draws", CAMERA),
];

// C: dokick.c ship_object, obj_delivery; lock.c, zap.c, trap.c
#[test]
fn the_traces_of_wave_two_replay_up_to_their_owners() {
    let mut bad = Vec::new();
    let whole = WHOLE.iter().map(|n| (*n, None));
    let stops = STOPS.iter().map(|s| (s.0, Some(s)));
    for (name, stop) in whole.chain(stops) {
        let r = replay_turns(&oracle::load(name));
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        let good = match (stop, &end) {
            (None, None) => r.agreed == r.played,
            (Some(s), Some(text)) => r.agreed == s.1 && text.contains(s.2),
            _ => false,
        };
        if !good {
            let owner = stop.map_or("whole", |s| s.3);
            bad.push(format!("{name} ({owner}): {} agreed, {end:?}", r.agreed));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let text = |e: GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    w.step_player_action(action)
        .into_iter()
        .filter_map(text)
        .collect()
}

fn reply(key: &str) -> ActionAst {
    ActionAst::Answer(match key {
        "yes" => Reply::Yes,
        key => Reply::Text(key.into()),
    })
}

fn has(lines: &[String], line: &str) -> bool {
    lines.iter().any(|l| l == line)
}

fn seeded(seed: u64) -> SimulationWorld {
    let mut w = room();
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    w
}

/// A boulder east of a hero too laden to squeeze past it, a trap of `typ`
/// behind it.
fn pusher(seed: u64, typ: TrapType) -> (SimulationWorld, ItemId) {
    let mut w = seeded(seed);
    let hero = w.player_id;
    give(&mut w, hero, K::HEAVY_IRON_BALL);
    let boulder = drop_at(&mut w, EAST, K::BOULDER);
    set_trap(&mut w, TWO_EAST, typ);
    (w, boulder)
}

/// Down the stairs under her to a new level.
fn descend(w: &mut SimulationWorld) {
    let c = w.hero_coord();
    w.level.set_tile(c, Tile::Stairs { up: false });
    let depth = w.depth;
    w.step_player_action(ActionAst::Descend);
    assert_eq!(w.depth, depth + 1);
}

// C: hack.c:557-566 moverock_core, HOLE: useupf and bury_objs; do.c goto_level
// keeps what is buried with the level
#[test]
fn a_boulder_plugs_a_hole_and_what_it_buried_waits_for_her() {
    let (mut w, boulder) = pusher(1, TrapType::Hole);
    let dagger = drop_at(&mut w, TWO_EAST, K::DAGGER);
    w.arena.items[dagger].obj.o_id = 77;
    let lines = act(&mut w, ActionAst::Move(Direction::East));
    let plug = "The boulder falls into and plugs a hole in the floor!";
    assert!(has(&lines, plug), "{lines:?}");
    assert!(!w.arena.items.contains_key(boulder), "used up, not shipped");
    assert!(w.level.traps.is_empty() && w.carry.migrating_objs.is_empty());
    let buried = ItemLocation::Buried(TWO_EAST);
    assert_eq!(w.arena.items[dagger].location, buried);
    let depth = w.depth;
    descend(&mut w);
    let c = w.hero_coord();
    assert!(matches!(w.level.get_tile(c), Tile::Stairs { up: true }));
    w.step_player_action(ActionAst::Ascend);
    assert_eq!(w.depth, depth);
    // a level left and entered gives its objects new handles; `o_id` stays
    let back = w.arena.items.iter().find(|(_, i)| i.obj.o_id == 77);
    assert_eq!(back.map(|(_, i)| i.location.clone()), Some(buried));
}

// C: hack.c moverock_core, LEVEL_TELEP: add_to_migration; dokick.c obj_delivery
#[test]
fn a_boulder_sent_through_a_level_teleporter_arrives_below() {
    let (mut w, boulder) = (0..200)
        .find_map(|seed| {
            let (mut w, boulder) = pusher(seed, TrapType::LevelTeleport);
            act(&mut w, ActionAst::Move(Direction::East));
            let sent = w.carry.migrating_objs.first()?;
            (i64::from(sent.dst.1) == w.depth as i64 + 1).then_some((w, boulder))
        })
        .expect("a seed that sends it one level down");
    assert_eq!(w.arena.items[boulder].location, ItemLocation::Migrating);
    descend(&mut w);
    assert!(w.carry.migrating_objs.is_empty());
    let now = &w.arena.items[boulder].location;
    assert!(matches!(now, ItemLocation::Floor(_)), "{now:?}");
}

/// A cloud of poison gas, from C's trace, on the hero's square.
fn cloud_on_her(w: &mut SimulationWorld) {
    let mut cloud = world_from_trace(&oracle::load("gas-poison")).level.regions[0].clone();
    let (x, y) = (HERO.0 as i16, HERO.1 as i16);
    let square = NhRect {
        lx: x,
        ly: y,
        hx: x,
        hy: y,
    };
    cloud.bounding_box = square;
    (cloud.rects, cloud.ttl, cloud.player_flags) = (vec![square], 1000, 1);
    w.level.regions.push(cloud);
}

// C: lock.c:219-260 forcelock springs no trap; :154-155 picklock does
#[test]
fn a_trapped_box_is_forced_in_a_cloud_and_its_trap_waits() {
    let mut w = seeded(2);
    let hero = w.player_id;
    w.arena.actors[hero].hp = 500;
    give(&mut w, hero, K::MACE);
    act(&mut w, ActionAst::Wield(0));
    let b = drop_at(&mut w, HERE, K::LARGE_BOX);
    (w.arena.items[b].locked, w.arena.items[b].trapped) = (true, true);
    cloud_on_her(&mut w);
    let mut lines = act(&mut w, ActionAst::Force);
    lines.extend(act(&mut w, reply("yes")));
    for _ in 0..50 {
        if w.arena.items[b].obj.obroken {
            break;
        }
        lines.extend(act(&mut w, ActionAst::Wait));
    }
    assert!(w.arena.items[b].obj.obroken, "{lines:?}");
    assert!(has(&lines, "You succeed in forcing the lock."), "{lines:?}");
    assert!(w.arena.items[b].trapped, "{lines:?}");
    assert!(!lines.iter().any(|l| l.starts_with("KABOOM")), "{lines:?}");
    assert_eq!(w.level.regions.len(), 1);
    assert!(w.arena.actors[hero].hp < 500, "the gas: {lines:?}");
}

// C: sit.c dosit: the trap branch is before the throne's, so from a pit the
// throne is not sat on and cannot vanish
#[test]
fn a_hero_in_a_pit_sits_in_the_pit_and_the_throne_stays() {
    let throne = Tile::Throne { looted: false };
    for seed in 0..30 {
        let mut w = seeded(seed);
        w.level.set_tile(HERE, throne.clone());
        set_trap(&mut w, HERE, TrapType::Pit);
        (w.plight.utrap, w.plight.utraptype) = (5, UTrapType::Pit);
        let lines = act(&mut w, ActionAst::Sit);
        assert!(has(&lines, "You sit down in the pit."), "{lines:?}");
        assert_eq!(*w.level.get_tile(HERE), throne);
    }
}

// C: zap.c:5145-5153 a web burns first, :5229-5234 then the fountain;
// fountain.c dryup: a pit stays
#[test]
fn fire_dries_a_fountain_and_burns_the_web_on_it_but_not_the_pit() {
    let fountain = Tile::Fountain {
        blessed: false,
        warned: false,
        looted: false,
    };
    for (typ, burns) in [(TrapType::Web, true), (TrapType::Pit, false)] {
        let dried = (0..60).any(|seed| {
            let mut w = seeded(seed);
            w.level.set_tile(EAST, fountain.clone());
            set_trap(&mut w, EAST, typ);
            let mut events = Vec::new();
            let start = at(HERO.0 + 1, HERO.1 - 3);
            w.buzz(-30 - ZT_FIRE, 6, start, 0, 1, &mut events);
            if *w.level.get_tile(EAST) != Tile::Room {
                return false;
            }
            assert_eq!(w.level.traps.contains_key(&EAST), !burns, "{typ:?}");
            true
        });
        assert!(dried, "{typ:?}");
    }
}

// C: zap.c:5054-5078 melt_ice; trap.c trap_ice_effects, cnv_trap_obj
#[test]
fn ice_melting_makes_an_object_of_a_bear_trap_or_a_mine() {
    for (typ, kind) in [
        (TrapType::BearTrap, K::BEARTRAP),
        (TrapType::Landmine, K::LAND_MINE),
    ] {
        let mut w = room();
        w.level.set_tile(EAST, Tile::Ice { was_moat: false });
        set_trap(&mut w, EAST, typ);
        let spot = ObjectTimerTarget::Spot(EAST);
        w.start_object_timer(spot, ObjectTimerKind::MeltIceAway, 1)
            .unwrap();
        act(&mut w, ActionAst::Wait);
        assert!(w.level.traps.is_empty(), "{typ:?}");
        let there = w.arena.items_at_floor(EAST);
        let made = |i: &ItemId| w.otyp(*i) == Some(kind);
        assert!(there.iter().any(made), "{typ:?}");
    }
}

/// Both worlds hear and end up the same for `n` turns of `action`.
fn go_on_the_same(w: &mut SimulationWorld, action: impl Fn() -> ActionAst, n: usize) {
    let saved = serde_json::to_string(&*w).unwrap();
    let mut again: SimulationWorld = serde_json::from_str(&saved).unwrap();
    for turn in 0..n {
        let (a, b) = (act(w, action()), act(&mut again, action()));
        assert_eq!(a, b, "turn {turn}");
        assert_eq!(w.carry.xlock, again.carry.xlock, "turn {turn}");
        assert_eq!(w.scheduler.turn, again.scheduler.turn);
    }
}

/// A hero with a lock pick beside a locked door.
fn at_a_locked_door() -> SimulationWorld {
    let mut w = seeded(3);
    let door = Tile::Door {
        state: nethacked_types::DoorState::Locked,
        trapped: false,
    };
    w.level.set_tile(EAST, door);
    let hero = w.player_id;
    give(&mut w, hero, K::LOCK_PICK);
    w
}

// C: lock.c pick_lock, picklock: the context of the lock is saved
#[test]
fn a_game_saved_between_a_question_and_its_answer_goes_on_the_same() {
    let mut w = at_a_locked_door();
    act(&mut w, ActionAst::Apply(0));
    for key in ["l", "yes"] {
        assert!(w.pending_question().is_some(), "{key}");
        go_on_the_same(&mut w, || reply(key), 1);
    }
}

// C: save.c keeps no gx.xlock, so a loaded game has no attempt to resume;
// lock.c:374-403 pick_lock
#[test]
#[ignore = "the engine saves xlock (GR20 T-2), which card Y4 repairs"]
fn a_game_saved_while_she_picks_a_lock_starts_the_attempt_anew() {
    let mut w = at_a_locked_door();
    w.carry.xlock.door = Some(EAST);
    w.carry.xlock.picktyp = i32::from(K::LOCK_PICK.0);
    (w.carry.xlock.usedtime, w.carry.xlock.chance) = (1, 0);
    let lines = act(&mut w, ActionAst::Apply(0));
    let resume = "You resume your attempt at picking the lock.";
    assert!(has(&lines, resume), "{lines:?}");
    assert!(w.carry.xlock.usedtime > 0, "stopped under way: {lines:?}");
    let saved = serde_json::to_string(&w).unwrap();
    let mut again: SimulationWorld = serde_json::from_str(&saved).unwrap();
    let lines = act(&mut again, ActionAst::Apply(0));
    assert!(!has(&lines, resume), "{lines:?}");
    let asked = again.pending_question().map(|q| q.text);
    assert_eq!(asked.as_deref(), Some("In what direction?"));
}
