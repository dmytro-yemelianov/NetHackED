//! M5a T1: what a monster does after its step (C monmove.c `postmov`, dig.c
//! `mdig_tunnel`): the calls of the traces first, then C's lines that no
//! trace reaches, each with its place in C.

#[path = "support/replay_traces.rs"]
mod replay;

use std::collections::BTreeMap;

use nethacked_sim::oracle::{self, replay_calls, stub_call, CallDiff, Trace};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The traces of doors, digging, boulders and meals. None has a trap, so
/// `mintrap` (M6) holds back nothing in them.
const TRACES: [&str; 12] = [
    "walk-doors",
    "walk-doors-burst",
    "walk-doors-key",
    "walk-doors-stuff",
    "walk-doors-under",
    "walk-dig-claws",
    "walk-dig-pick",
    "walk-dig-welded",
    "walk-boulder",
    "items-meat-corpse",
    "items-meat-cube",
    "items-meat-metal",
];

/// What other lanes fill: death and shape (D1, D2), hiding and waking (V2).
const STUBS: [&str; 8] = [
    "grow_up",
    "healmon",
    "hideunder",
    "maybe_unhide_at",
    "mondied",
    "newcham",
    "pm_to_cham",
    "wake_nearto",
];

/// Why a call of `t` may differ without a stub of another lane.
fn excuse(t: &Trace, d: &CallDiff) -> Option<&'static str> {
    if replay::gas(t, d.event) {
        return Some("a cloud of gas in the line of sight (M6)");
    }
    None
}

#[test]
fn every_postmov_of_the_traces() {
    let (mut calls, mut agreed, mut bad) = (0, 0, Vec::new());
    let mut held: BTreeMap<String, usize> = BTreeMap::new();
    let mut excused: BTreeMap<&str, usize> = BTreeMap::new();
    for name in TRACES {
        let t = oracle::load(name);
        let r = replay_calls(&t, "postmov", stub_call("postmov"));
        (calls, agreed) = (calls + r.calls, agreed + r.agreed);
        let mut seen = std::collections::BTreeSet::new();
        for d in r.differed.iter().chain(r.entered.values().flatten()) {
            if !seen.insert(d.call) {
                continue;
            }
            let stubs: Vec<&String> = d.entered.iter().filter(|s| *s != "mintrap").collect();
            if let Some(stub) = stubs.iter().find(|s| !STUBS.contains(&s.as_str())) {
                bad.push(format!("{name}: call {}: stub {stub}", d.call));
            } else if let Some(stub) = stubs.first() {
                *held.entry((*stub).clone()).or_default() += 1;
            } else if let Some(why) = excuse(&t, d) {
                *excused.entry(why).or_default() += 1;
            } else {
                bad.push(format!("{name}: call {}: {:?}", d.call, d.diffs));
            }
        }
    }
    println!("postmov: {calls} calls, {agreed} agreed, held back {held:?}, excused {excused:?}");
    assert!(calls > 0);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- C's lines, each with its place ----

#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::Stairway;
use nethacked_sim::mon_types::{DoorTools, MMove};
use nethacked_sim::mturn::post::{SEEN, SPOTTED};
use nethacked_sim::oracle::Draw;
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Coord, DoorState, Tile, TrapType, ROWNO};
use walk::{at, drop_at, give, room, set_trap, spawn};

/// The door in the wall east of the hero (20, 10).
const DOOR: (usize, usize) = (25, 10);

/// [`room`] cut by a wall at column 25, with a door of `state` in it.
fn walled(state: DoorState, trapped: bool) -> SimulationWorld {
    let mut w = room();
    for y in 5..=15 {
        w.level
            .set_tile(at(25, y), Tile::Wall { horizontal: false });
    }
    w.level
        .set_tile(at(DOOR.0, DOOR.1), Tile::Door { state, trapped });
    w
}

/// C's draws, in order; `d` has two arguments.
fn tape(w: &mut SimulationWorld, draws: &[(&str, &[i64], i64)]) {
    let draw = |(func, args, result): &(&str, &[i64], i64)| Draw {
        func: (*func).into(),
        args: args.to_vec(),
        result: *result,
        site: String::new(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

/// `postmov` of a monster that stepped from `from` onto its square, and its
/// lines. Only a vampire asks whether the hero saw it before the step.
fn after_step(
    w: &mut SimulationWorld,
    mon: ActorId,
    from: Coord,
    mmoved: MMove,
    can: DoorTools,
) -> (MMove, Vec<String>) {
    let mut events = Vec::new();
    let r = w.postmov(mon, from, mmoved, SEEN | SPOTTED, can, &mut events);
    let lines = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    });
    (r, lines.collect())
}

fn web_at(w: &SimulationWorld, c: Coord) -> Option<TrapType> {
    w.level.traps.get(&c).map(|t| t.trap_type)
}

fn door(w: &SimulationWorld) -> Tile {
    w.level.get_tile(at(DOOR.0, DOOR.1)).clone()
}

fn hands() -> DoorTools {
    DoorTools {
        tunnel: false,
        unlock: false,
        open: true,
    }
}

const BEHIND: Coord = Coord::new_unchecked(26, 10);

// C: monmove.c:1548-1553
#[test]
fn a_fog_cloud_flows_under_a_closed_door() {
    for (species, line) in [
        (M::FOG_CLOUD, "The fog cloud flows under the door."),
        (M::BROWN_PUDDING, "The brown pudding oozes under the door."),
    ] {
        let mut w = walled(DoorState::Closed, false);
        let mon = spawn(&mut w, species, at(DOOR.0, DOOR.1));
        tape(&mut w, &[]);
        let r = after_step(&mut w, mon, BEHIND, MMove::Moved, DoorTools::default());
        assert_eq!(r, (MMove::Moved, vec![line.to_string()]));
        assert_eq!(
            door(&w),
            Tile::Door {
                state: DoorState::Closed,
                trapped: false
            }
        );
        assert_eq!(w.tape_left(), 0);
    }
}

// C: monmove.c:1576-1617
#[test]
fn an_orc_opens_a_door_and_a_giant_breaks_it() {
    let mut w = walled(DoorState::Closed, false);
    let orc = spawn(&mut w, M::HILL_ORC, at(DOOR.0, DOOR.1));
    tape(&mut w, &[]);
    let r = after_step(&mut w, orc, BEHIND, MMove::Moved, hands());
    assert_eq!(
        r,
        (MMove::Moved, vec!["The hill orc opens a door.".to_string()])
    );
    assert_eq!(
        door(&w),
        Tile::Door {
            state: DoorState::Open,
            trapped: false
        }
    );
    // a locked door: gone on rn2(2) = 0, else broken
    for (roll, left) in [(0, DoorState::NoDoor), (1, DoorState::Broken)] {
        let mut w = walled(DoorState::Locked, false);
        let giant = spawn(&mut w, M::HILL_GIANT, at(DOOR.0, DOOR.1));
        tape(&mut w, &[("rn2", &[2], roll)]);
        let r = after_step(&mut w, giant, BEHIND, MMove::Moved, hands());
        let line = "The hill giant smashes down a door.".to_string();
        assert_eq!(r, (MMove::Moved, vec![line]));
        assert_eq!(
            door(&w),
            Tile::Door {
                state: left,
                trapped: false
            }
        );
        assert_eq!(w.tape_left(), 0);
    }
    // a closed door that the monster cannot open breaks without a draw
    let mut w = walled(DoorState::Closed, false);
    let giant = spawn(&mut w, M::HILL_GIANT, at(DOOR.0, DOOR.1));
    tape(&mut w, &[]);
    after_step(&mut w, giant, BEHIND, MMove::Moved, DoorTools::default());
    assert_eq!(
        door(&w),
        Tile::Door {
            state: DoorState::Broken,
            trapped: false
        }
    );
}

// C: monmove.c:1554-1575
#[test]
fn a_locked_door_needs_a_key() {
    let mut w = walled(DoorState::Locked, false);
    let lord = spawn(&mut w, M::KOBOLD_LEADER, at(DOOR.0, DOOR.1));
    w.arena.actors[lord].sex = Some(nethacked_arena::ActorSex::Male);
    give(&mut w, lord, K::SKELETON_KEY);
    let can = DoorTools {
        unlock: w.monhaskey(lord, true),
        ..hands()
    };
    tape(&mut w, &[]);
    let r = after_step(&mut w, lord, BEHIND, MMove::Moved, can);
    let line = "The kobold lord unlocks and opens a door.".to_string();
    assert_eq!(r, (MMove::Moved, vec![line]));
    assert_eq!(
        door(&w),
        Tile::Door {
            state: DoorState::Open,
            trapped: false
        }
    );
    // without one an orc may not step there at all (mfndpos)
    let mut w = walled(DoorState::Locked, false);
    let orc = spawn(&mut w, M::HILL_ORC, BEHIND);
    let flag = w.mon_allowflags(orc);
    let squares = w.mfndpos(orc, flag);
    assert!(squares.iter().all(|s| s.at != at(DOOR.0, DOOR.1)));
}

// C: monmove.c:54-74, 1593-1605
#[test]
fn a_trapped_door_explodes_under_a_monster() {
    let mut w = walled(DoorState::Closed, true);
    let orc = spawn(&mut w, M::HILL_ORC, at(DOOR.0, DOOR.1));
    w.arena.actors[orc].hp = 20;
    tape(&mut w, &[("rnd", &[15], 6)]);
    let r = after_step(&mut w, orc, BEHIND, MMove::Moved, hands());
    let line = "KABOOM!!  You see a door explode.".to_string();
    assert_eq!(r, (MMove::Moved, vec![line]));
    assert_eq!(
        door(&w),
        Tile::Door {
            state: DoorState::NoDoor,
            trapped: false
        }
    );
    let m = &w.arena.actors[orc];
    assert_eq!((m.hp, m.mon.mstun), (14, true));
    assert_ne!(m.mon.mtrapseen & 1 << (24 - 1), 0, "it learns TRAPPED_DOOR");
    // one that dies: the door is changed already, and it does not eat
    let mut w = walled(DoorState::Closed, true);
    let orc = spawn(&mut w, M::HILL_ORC, at(DOOR.0, DOOR.1));
    let dagger = drop_at(&mut w, at(DOOR.0, DOOR.1), K::DAGGER);
    w.arena.actors[orc].hp = 3;
    // mb_trapped's rnd(15) kills it, then mondied's corpse_chance draws
    // rn2(2) for a hill orc (monmove.c:67, mon.c:3247-3248: not big, G_FREQ
    // 2, not very small): no corpse on 1
    tape(&mut w, &[("rnd", &[15], 3), ("rn2", &[2], 1)]);
    let (r, _) = after_step(&mut w, orc, BEHIND, MMove::Moved, hands());
    assert_eq!(r, MMove::Died);
    assert!(w.arena.actors[orc].is_dead);
    assert_eq!(
        door(&w),
        Tile::Door {
            state: DoorState::NoDoor,
            trapped: false
        }
    );
    assert!(w.arena.items_at_floor(at(DOOR.0, DOOR.1)).contains(&dagger));
    // the hero hears it: far away, or near
    for (hero, line) in [
        (at(6, 6), "You hear a distant explosion."),
        (at(24, 12), "You hear a nearby explosion."),
    ] {
        let mut w = walled(DoorState::Closed, true);
        walk::put_hero(&mut w, hero);
        w.hero.afflictions.transient.blinded = 100;
        let orc = spawn(&mut w, M::HILL_ORC, at(DOOR.0, DOOR.1));
        w.arena.actors[orc].hp = 20;
        tape(&mut w, &[("rnd", &[15], 1)]);
        let (_, lines) = after_step(&mut w, orc, BEHIND, MMove::Moved, hands());
        assert_eq!(lines, [line]);
    }
}

// C: monmove.c:1576-1591
#[test]
fn the_unseen_door_is_heard() {
    // a blind hero hears it
    let mut w = walled(DoorState::Closed, false);
    w.hero.afflictions.transient.blinded = 100;
    let orc = spawn(&mut w, M::HILL_ORC, at(DOOR.0, DOOR.1));
    let (_, lines) = after_step(&mut w, orc, BEHIND, MMove::Moved, hands());
    assert_eq!(lines, ["You hear a door open."]);
    // she sees the door, but not the invisible monster at it
    let mut w = walled(DoorState::Closed, false);
    let orc = spawn(&mut w, M::HILL_ORC, at(DOOR.0, DOOR.1));
    w.arena.actors[orc].mon.minvis = true;
    let (_, lines) = after_step(&mut w, orc, BEHIND, MMove::Moved, hands());
    assert_eq!(lines, ["You see a door open."]);
    // a deaf and blind hero learns nothing
    let mut w = walled(DoorState::Locked, false);
    w.hero.afflictions.transient.blinded = 100;
    walk::grant(&mut w, nethacked_data::Prop::Deaf);
    let lord = spawn(&mut w, M::KOBOLD_LEADER, at(DOOR.0, DOOR.1));
    let can = DoorTools {
        unlock: true,
        ..hands()
    };
    let (_, lines) = after_step(&mut w, lord, BEHIND, MMove::Moved, can);
    assert!(lines.is_empty());
    assert_eq!(
        door(&w),
        Tile::Door {
            state: DoorState::Open,
            trapped: false
        }
    );
}

// C: dig.c:1414-1497
#[test]
fn a_dwarf_leaves_a_doorway_in_a_wall() {
    let mut w = walled(DoorState::Closed, false);
    let wall = at(25, 7);
    let dwarf = spawn(&mut w, M::DWARF, wall);
    give(&mut w, dwarf, K::PICK_AXE);
    let dig = DoorTools {
        tunnel: true,
        ..hands()
    };
    tape(&mut w, &[("rnd", &[12], 7), ("rn2", &[5], 0)]);
    let r = after_step(&mut w, dwarf, at(24, 7), MMove::Moved, dig);
    assert_eq!(
        r,
        (MMove::Moved, vec!["You hear crashing rock.".to_string()])
    );
    let doorway = Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    };
    assert_eq!(w.level.get_tile(wall), &doorway);
    assert_eq!(w.tape_left(), 0);
    // a closed door is eaten: broken; one time in three a draft
    let dwarf = spawn(&mut w, M::DWARF, at(DOOR.0, DOOR.1));
    tape(&mut w, &[("rnd", &[12], 7), ("rn2", &[3], 0)]);
    let r = after_step(&mut w, dwarf, BEHIND, MMove::Moved, dig);
    assert_eq!(
        r,
        (
            MMove::Moved,
            vec!["You feel an unexpected draft.".to_string()]
        )
    );
    assert_eq!(
        door(&w),
        Tile::Door {
            state: DoorState::Broken,
            trapped: false
        }
    );
    // rock gives a boulder on 1, a rock on 2 to 4
    let mut w = room();
    let stone = at(5, 4);
    let mole = spawn(&mut w, M::ROCK_MOLE, stone);
    w.attach_open_tape(vec![Draw {
        func: "rnd".into(),
        args: vec![12],
        result: 1,
        site: String::new(),
    }]);
    let tunnel = DoorTools {
        tunnel: true,
        ..DoorTools::default()
    };
    after_step(&mut w, mole, at(5, 5), MMove::Moved, tunnel);
    assert_eq!(w.level.get_tile(stone), &Tile::Corr);
    let pile = w.arena.items_at_floor(stone);
    assert_eq!(
        pile.iter().map(|id| w.otyp(*id)).collect::<Vec<_>>(),
        [Some(K::BOULDER)]
    );
}

// C: dig.c:1418
#[test]
fn digging_draws_even_on_open_floor() {
    let mut w = room();
    let dwarf = spawn(&mut w, M::DWARF, at(12, 10));
    let dig = DoorTools {
        tunnel: true,
        ..hands()
    };
    tape(&mut w, &[("rnd", &[12], 4)]);
    let r = after_step(&mut w, dwarf, at(11, 10), MMove::Moved, dig);
    assert_eq!(r, (MMove::Moved, Vec::<String>::new()));
    assert_eq!(w.level.get_tile(at(12, 10)), &Tile::Room);
    assert_eq!(w.tape_left(), 0);
}

// C: monmove.c:1252 soko_allow_web, sp_lev.c lspo_level_flags
#[test]
fn a_spider_in_sokoban_spins_where_it_sees_the_stairs_up() {
    for (wall, spins) in [(false, true), (true, false)] {
        let mut w = room();
        w.level.flags.sokoban_rules = true;
        w.level.stairs = vec![Stairway {
            sx: 14,
            sy: 10,
            tolev: (0, 0),
            up: true,
            isladder: false,
            u_traversed: false,
        }];
        for y in (0..ROWNO).filter(|_| wall) {
            w.level
                .set_tile(at(13, y), Tile::Wall { horizontal: false });
        }
        let spider = spawn(&mut w, M::GIANT_SPIDER, at(12, 10));
        tape(&mut w, &[("rn2", &[1000], 0), ("d", &[4, 4], 9)]);
        let can = DoorTools::default();
        after_step(&mut w, spider, at(11, 10), MMove::Moved, can);
        assert_eq!(web_at(&w, at(12, 10)).is_some(), spins);
        assert_eq!(w.tape_left() == 0, spins, "no draw without the leave");
    }
}

// C: monmove.c:1244-1293
#[test]
fn a_spider_spins_fewer_webs_where_there_are_many() {
    // on open floor 15 in 1000; a web elsewhere takes 3 off
    let mut w = room();
    let spider = spawn(&mut w, M::GIANT_SPIDER, at(12, 10));
    tape(&mut w, &[("rn2", &[1000], 14), ("d", &[4, 4], 9)]);
    let r = after_step(
        &mut w,
        spider,
        at(11, 10),
        MMove::Moved,
        DoorTools::default(),
    );
    let line = "The giant spider spins a web.".to_string();
    assert_eq!(r, (MMove::Moved, vec![line]));
    assert_eq!(web_at(&w, at(12, 10)), Some(TrapType::Web));
    assert_eq!(w.arena.actors[spider].mspec_used, 9);
    let mut w = room();
    set_trap(&mut w, at(6, 6), TrapType::Web);
    let spider = spawn(&mut w, M::GIANT_SPIDER, at(12, 10));
    tape(&mut w, &[("rn2", &[1000], 14)]);
    after_step(
        &mut w,
        spider,
        at(11, 10),
        MMove::Moved,
        DoorTools::default(),
    );
    assert_eq!(web_at(&w, at(12, 10)), None);
    assert_eq!(w.tape_left(), 0);
    // in a corner two walls hold it up: 15 * 3; a cave spider 5 * 3
    for (species, roll, spins) in [(M::GIANT_SPIDER, 44, true), (M::CAVE_SPIDER, 15, false)] {
        let mut w = room();
        let spider = spawn(&mut w, species, at(5, 5));
        let mut draws: Vec<(&str, &[i64], i64)> = vec![("rn2", &[1000], roll)];
        if spins {
            draws.push(("d", &[4, 4], 4));
        } else {
            draws.push(("rn2", &[5], 0)); // a cave spider hides under things
        }
        tape(&mut w, &draws);
        after_step(&mut w, spider, at(6, 6), MMove::Moved, DoorTools::default());
        assert_eq!(web_at(&w, at(5, 5)).is_some(), spins);
        assert_eq!(w.tape_left(), 0);
    }
    // one that spun lately does not
    let mut w = room();
    let spider = spawn(&mut w, M::GIANT_SPIDER, at(12, 10));
    w.arena.actors[spider].mspec_used = 2;
    tape(&mut w, &[]);
    after_step(
        &mut w,
        spider,
        at(11, 10),
        MMove::Done,
        DoorTools::default(),
    );
}

// C: monmove.c:1692-1699
#[test]
fn a_hidden_one_hides_without_a_draw() {
    let mut w = room();
    let snake = spawn(&mut w, M::SNAKE, at(12, 10));
    drop_at(&mut w, at(12, 10), K::DAGGER);
    w.arena.actors[snake].mon.mundetected = true;
    w.attach_tape(Vec::new());
    // nothing to eat or pick up for a snake that is hidden: mpickstuff draws
    // nothing here, and hiding takes no rn2(5)
    let (r, _) = after_step(
        &mut w,
        snake,
        at(12, 10),
        MMove::Nothing,
        DoorTools::default(),
    );
    assert_eq!(r, MMove::Nothing);
    let (r, _) = after_step(&mut w, snake, at(11, 10), MMove::Done, DoorTools::default());
    assert_eq!(r, MMove::Done);
    // one in sight draws rn2(5)
    let mut w = room();
    let eel = spawn(&mut w, M::GIANT_EEL, at(12, 10));
    tape(&mut w, &[("rn2", &[5], 2)]);
    after_step(&mut w, eel, at(11, 10), MMove::Done, DoorTools::default());
    assert_eq!(w.tape_left(), 0);
}

// C: monmove.c:143-173
#[test]
fn a_rider_breaks_a_boulder_for_free() {
    let mut w = room();
    let boulder = drop_at(&mut w, at(14, 10), K::BOULDER);
    let death = spawn(&mut w, M::DEATH, at(13, 10));
    tape(&mut w, &[("rn2", &[60], 3)]);
    let mut events = Vec::new();
    w.m_break_boulder(death, at(14, 10), &mut events);
    assert_eq!(w.arena.actors[death].mspec_used, 0);
    assert_eq!(w.otyp(boulder), Some(K::ROCK));
    assert_eq!(w.arena.items[boulder].quantity, 10);
    assert_eq!(w.tape_left(), 0);
    // a priest prays and pays rn1(20, 10)
    let boulder = drop_at(&mut w, at(18, 10), K::BOULDER);
    let priest = spawn(&mut w, M::ALIGNED_CLERIC, at(19, 10));
    w.arena.actors[priest].mon.ispriest = true;
    w.arena.actors[priest].sex = Some(nethacked_arena::ActorSex::Male);
    tape(&mut w, &[("rn2", &[20], 5), ("rn2", &[60], 0)]);
    let mut events = Vec::new();
    w.m_break_boulder(priest, at(18, 10), &mut events);
    assert_eq!(w.arena.actors[priest].mspec_used, 15);
    assert_eq!(w.arena.items[boulder].quantity, 7);
    let lines: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        lines,
        [
            "The priest of Odin mutters a prayer.",
            "The boulder falls apart."
        ]
    );
}

// C: monmove.c:1660-1688; mon.c:1634, 1712
#[test]
fn a_monster_dead_of_its_meal_goes_on_to_pick_up() {
    // meatobj and meatcorpse never say that it died: postmov goes on to
    // mpickstuff, the web and hiding with a dead monster, and nothing panics
    let mut w = room();
    let ghoul = spawn(&mut w, M::GHOUL, at(12, 10));
    let corpse = drop_at(&mut w, at(12, 10), K::CORPSE);
    drop_at(&mut w, at(12, 10), K::DAGGER);
    w.arena.items[corpse].corpse_species =
        Some(nethacked_arena::CorpseSpecies::Vanilla("jackal".into()));
    (w.arena.actors[ghoul].hp, w.arena.actors[ghoul].is_dead) = (0, true);
    let (r, _) = after_step(&mut w, ghoul, at(11, 10), MMove::Done, DoorTools::default());
    assert_eq!(r, MMove::Done);
}

// C: monmove.c:1455-1704
#[test]
fn the_order_after_a_step() {
    // the door comes before digging, digging before the meal: a dwarf that
    // digs takes the door with it and picks up what lies there after
    let mut w = walled(DoorState::Closed, true);
    let dwarf = spawn(&mut w, M::DWARF, at(DOOR.0, DOOR.1));
    w.arena.actors[dwarf].hp = 20;
    let dig = DoorTools {
        tunnel: true,
        ..hands()
    };
    // mdig_tunnel's rnd(12) first, then the trap's rnd(15); no rn2(2) of a
    // smashed door: the door is not the monster's to open (can_tunnel)
    tape(&mut w, &[("rnd", &[12], 9), ("rnd", &[15], 2)]);
    let (r, lines) = after_step(&mut w, dwarf, BEHIND, MMove::Moved, dig);
    assert_eq!(r, MMove::Moved);
    assert_eq!(lines, ["KABOOM!!  You see a door explode."]);
    assert_eq!(
        door(&w),
        Tile::Door {
            state: DoorState::NoDoor,
            trapped: false
        }
    );
    assert_eq!(w.tape_left(), 0);
    // nothing after MMOVE_NOTHING or MMOVE_DIED
    let mut w = room();
    let dwarf = spawn(&mut w, M::DWARF, at(12, 10));
    tape(&mut w, &[]);
    for mmoved in [MMove::Nothing, MMove::Died, MMove::NoMoves] {
        let (r, _) = after_step(&mut w, dwarf, at(11, 10), mmoved, dig);
        assert_eq!(r, mmoved);
    }
}

// C: hack.c domove_core: vision_recalc(1) (hack.c:2972) newsyms what comes
// into view as the hero steps, and display.c display_monster sets
// meverseen; then the monster turns invisible in its turn (muse.c use_misc)
#[test]
fn a_monster_seen_as_the_hero_steps_has_been_seen_when_it_vanishes() {
    let mut w = room();
    // behind a wall before her step, through its gap after it
    for y in 5..=15 {
        w.level.set_tile(at(22, y), Tile::Stone);
    }
    w.level.set_tile(at(22, 10), Tile::Room);
    let gnome = spawn(&mut w, M::GNOME, at(26, 12));
    w.arena.actors[gnome].movement = 12;
    give(&mut w, gnome, K::POT_INVISIBILITY);
    w.vision_recalc();
    assert!(!w.arena.actors[gnome].mon.meverseen);
    let east = nethacked_sim::ActionAst::Move(nethacked_types::Direction::East);
    let events = w.step_player_action(east);
    let said =
        |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text.contains("drinks"));
    assert!(events.iter().any(said), "{events:?}");
    let m = &w.arena.actors[gnome];
    assert!(m.mon.minvis && m.mon.meverseen);
}
