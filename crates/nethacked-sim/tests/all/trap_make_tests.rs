//! A trap is made and goes, graves, and C's one timer queue for objects and
//! squares (card H0). The expected values are read from C trap.c, engrave.c
//! and timeout.c.

use nethacked_arena::ItemLocation;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_sim::{
    ActionAst, GameEvent, ObjectTimerKind as Kind, ObjectTimerTarget as Target, SimulationWorld,
    StoredLevel,
};
use nethacked_types::{BranchId, Coord, DoorState, Tile, TrapRecord, TrapType, TrapVl};

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;

/// A floor square away from the hero, without a trap.
fn floor(w: &SimulationWorld) -> Coord {
    let r = w.level.rooms[0];
    let mut squares = (r.x1..=r.x2).flat_map(|x| (r.y1..=r.y2).map(move |y| (x, y)));
    let at = squares.find_map(|(x, y)| {
        let at = Coord::new_unchecked(x, y);
        let free =
            *w.level.get_tile(at) == Tile::Room && w.arena.actors.values().all(|a| a.coord != at);
        (free && !w.level.traps.contains_key(&at)).then_some(at)
    });
    at.expect("a free floor square")
}

fn load(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

// C: trap.c:484-507, trap.h undestroyable_trap
#[test]
fn a_trap_is_refused_where_c_makes_none() {
    let mut w = one_hero::new(3);
    let at = floor(&w);
    let e = &mut Vec::new();
    let stairs = Tile::Stairs { up: false };
    for (tile, typ, made) in [
        (stairs, TrapType::Pit, false),
        (Tile::Ladder { up: true }, TrapType::Hole, false),
        (Tile::Pool, TrapType::Web, false),
        (Tile::Lava, TrapType::Pit, false),
        // furniture only gives way to a pit or a hole
        (Tile::Throne { looted: false }, TrapType::Web, false),
        (Tile::Throne { looted: false }, TrapType::SpikedPit, false),
        (Tile::Throne { looted: false }, TrapType::Pit, true),
        (Tile::Air, TrapType::Web, false),
        (Tile::Air, TrapType::MagicPortal, true),
        (Tile::Room, TrapType::LevelTeleport, true),
    ] {
        w.level.set_tile(at, tile.clone());
        assert_eq!(w.maketrap(at, typ, e), made, "{typ:?} on {tile:?}");
        w.deltrap(at, e);
        assert!(!w.level.traps.contains_key(&at));
    }
    w.level.set_tile(at, Tile::Room);
    assert!(w.maketrap(at, TrapType::VibratingSquare, e));
    assert!(!w.maketrap(at, TrapType::Pit, e));
    assert_eq!(w.level.traps[&at].trap_type, TrapType::VibratingSquare);
    // Fort Ludios is a branch of one level
    let other = {
        w.current_branch = BranchId::FortLudios;
        floor(&w)
    };
    assert!(!w.maketrap(other, TrapType::LevelTeleport, e));
}

// C: trap.c:532-576
#[test]
fn a_pit_or_a_hole_changes_its_square() {
    let mut w = one_hero::new(3);
    let at = floor(&w);
    let e = &mut Vec::new();
    let doorway = Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    };
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: true,
    };
    for (before, after) in [
        (Tile::Throne { looted: true }, Tile::Room),
        (Tile::Stone, Tile::Corr),
        (Tile::SecretCorr, Tile::Corr),
        (Tile::HWALL, doorway.clone()),
        (
            Tile::SecretDoor {
                locked: true,
                trapped: false,
            },
            doorway.clone(),
        ),
        (door, doorway),
        (Tile::Corr, Tile::Corr),
    ] {
        w.level.set_tile(at, before.clone());
        assert!(w.maketrap(at, TrapType::Pit, e));
        assert_eq!(*w.level.get_tile(at), after, "from {before:?}");
        w.deltrap(at, e);
    }
    w.level.flags.is_cavernous_lev = true;
    w.level.set_tile(at, Tile::VWALL);
    assert!(w.maketrap(at, TrapType::Pit, e));
    assert_eq!(*w.level.get_tile(at), Tile::Corr);
    // a fountain under a new hole is counted no more
    w.deltrap(at, e);
    let fountain = Tile::Fountain {
        looted: false,
        warned: false,
        blessed: false,
    };
    w.level.set_tile(at, fountain);
    w.level.flags.nfountains = 200;
    assert!(w.maketrap(at, TrapType::Hole, e));
    let fountains = w.level.tiles.iter().flatten();
    let left = fountains.filter(|t| matches!(t, Tile::Fountain { .. }));
    assert_eq!(usize::from(w.level.flags.nfountains), left.count());
}

// C: trap.c:442-454, 515-516, 534: the hole is seen at once, a trap door is
// not, and both lead down, three times in four to the next level.
#[test]
fn a_hole_knows_where_it_leads() {
    let mut next = 0;
    let n = 400;
    let mut w = one_hero::new(3);
    let at = floor(&w);
    let e = &mut Vec::new();
    for i in 0..n {
        let typ = [TrapType::Hole, TrapType::TrapDoor][i % 2];
        assert!(w.maketrap(at, typ, e));
        let trap = w.level.traps[&at];
        assert_eq!(trap.tseen, typ == TrapType::Hole);
        let (branch, dlevel) = trap.dst.expect("a destination");
        assert_eq!(branch, BranchId::DungeonsOfDoom as i16);
        assert!(dlevel > w.depth as i16);
        next += usize::from(dlevel == w.depth as i16 + 1);
        w.deltrap(at, e);
    }
    assert!((n * 65 / 100..n * 85 / 100).contains(&next), "{next}");
    // before the invocation the vibrating square's level is the bottom
    support_made::stand_at_invocation(&mut w);
    let square = w.depth as i16;
    w.depth -= 1;
    for _ in 0..20 {
        assert!(w.maketrap(at, TrapType::Hole, e));
        assert_eq!(
            w.level.traps[&at].dst,
            Some((BranchId::Gehennom as i16, square))
        );
    }
}

// C: trap.c:3083 choose_trapnote
#[test]
fn twelve_squeaky_boards_have_twelve_notes() {
    let mut w = one_hero::new(3);
    let e = &mut Vec::new();
    w.level.traps.clear();
    let mut notes = Vec::new();
    for _ in 0..12 {
        let at = floor(&w);
        assert!(w.maketrap(at, TrapType::SqueakyBoard, e));
        let TrapVl::Tnote(note) = w.level.traps[&at].vl else {
            panic!("no note");
        };
        notes.push(note);
    }
    notes.sort_unstable();
    assert_eq!(notes, (0..12).collect::<Vec<u8>>());
}

// C: trap.c:6531 deltrap, 6580 clear_conjoined_pits; xdir, ydir (decl.c)
#[test]
fn a_pit_that_goes_leaves_its_neighbour_alone() {
    let mut w = one_hero::new(3);
    let e = &mut Vec::new();
    let west = floor(&w);
    let east = Coord::new_unchecked(west.x + 1, west.y);
    let pit = |c, joins| TrapRecord {
        vl: TrapVl::Conjoined(joins),
        ..TrapRecord::new(TrapType::Pit, c)
    };
    // the way east is number 4, the way west 0; 2 (north) is another pit's
    w.level.traps.insert(west, pit(west, 1 << 4));
    w.level.traps.insert(east, pit(east, 1 | 1 << 2));
    w.deltrap(west, e);
    assert!(!w.level.traps.contains_key(&west));
    assert_eq!(w.level.traps[&east].vl, TrapVl::Conjoined(1 << 2));
}

// C: engrave.c:1687 make_grave
#[test]
fn a_grave_has_a_headstone() {
    let mut w = one_hero::new(3);
    let at = floor(&w);
    w.make_grave(at, Some("R.I.P."));
    assert!(matches!(w.level.get_tile(at), Tile::Grave { .. }));
    let read = |w: &SimulationWorld, at| w.level.engravings.get(&at).map(|e| e.text.clone());
    assert_eq!(read(&w, at).as_deref(), Some("R.I.P."));
    // over an old headstone, with a random epitaph
    w.make_grave(at, None);
    let epitaph = read(&w, at).unwrap();
    assert!(nethacked_data::epitaphs::EPITAPHS
        .iter()
        .any(|e| e.trim_end_matches('_') == epitaph));
    // not on a trap, nor on stairs
    let trapped = floor(&w);
    w.maketrap(trapped, TrapType::Web, &mut Vec::new());
    w.make_grave(trapped, None);
    assert_eq!(*w.level.get_tile(trapped), Tile::Room);
    let stairs = w.level.stairs_down;
    w.make_grave(stairs, None);
    assert!(matches!(w.level.get_tile(stairs), Tile::Stairs { .. }));
}

/// The timers that ran out in `events`, by kind.
fn expired(events: &[GameEvent]) -> Vec<Kind> {
    let kinds = events.iter().filter_map(|e| match e {
        GameEvent::ObjectTimerExpired { timer } => Some(timer.kind),
        _ => None,
    });
    kinds.collect()
}

// C: timeout.c:2222 run_timers, 2662 save_timers, 2706 restore_timers;
// do.c:1823; restore.c:930
#[test]
fn a_corpse_and_ice_keep_their_timers_through_a_save_and_a_trip() {
    let mut w = one_hero::new(806);
    w.arena.actors.retain(|id, _| id == w.player_id);
    let ice = floor(&w);
    let was_moat = false;
    w.level.set_tile(ice, Tile::Ice { was_moat });
    let name = w.ruleset.monster_by_id(M::HUMAN).unwrap().name.clone();
    let on = ItemLocation::Floor(w.level.stairs_down);
    let body = w.ruleset.create_corpse_record(&name, on).unwrap();
    let body = w.arena.spawn_item(body);
    w.start_object_timer(Target::Active(body), Kind::RotCorpse, 4)
        .unwrap();
    w.start_object_timer(Target::Spot(ice), Kind::MeltIceAway, 6)
        .unwrap();
    let due = |w: &SimulationWorld| {
        let of =
            |t: &&nethacked_sim::ObjectTimer| matches!(t.kind, Kind::RotCorpse | Kind::MeltIceAway);
        let timers = w.object_timers.entries().iter().filter(of);
        timers.map(|t| (t.kind, t.due)).collect::<Vec<_>>()
    };
    let start = w.scheduler.turn;
    let (rots, melts) = ((Kind::RotCorpse, start + 4), (Kind::MeltIceAway, start + 6));
    assert_eq!(due(&w), [rots, melts]);
    w = load(&w);
    assert_eq!(due(&w), [rots, melts]);
    // down, on a level that is there, and back
    let mut level = w.level.clone();
    let up = level.stairs.iter_mut().find(|s| s.up).unwrap();
    up.tolev = (BranchId::DungeonsOfDoom as i16, 1);
    let (monsters, items) = (vec![], vec![]);
    let there = StoredLevel {
        tmstamp: 0,
        level,
        monsters,
        items,
    };
    w.stored_levels.push(((BranchId::DungeonsOfDoom, 2), there));
    w.arena.actors[w.player_id].coord = w.level.stairs_down;
    let mut seen = expired(&w.step_player_action(ActionAst::Descend));
    assert_eq!(w.depth, 2);
    assert!(w.object_timers.entries().iter().any(|t| matches!(
        t.target,
        Target::CachedSpot { depth: 1, at, .. } if at == ice
    )));
    w = load(&w);
    assert_eq!(due(&w), [rots, melts]);
    // off the level neither runs out
    while w.scheduler.turn < start + 5 {
        seen.extend(expired(&w.step_player_action(ActionAst::Wait)));
    }
    assert_eq!(seen, []);
    w.arena.actors[w.player_id].coord = w.level.stairs_up;
    let mut events = w.step_player_action(ActionAst::Ascend);
    assert_eq!(w.depth, 1);
    // the corpse's time came while she was away; the ice melts on its turn
    while w.scheduler.turn < start + 6 {
        assert_eq!(expired(&events), [Kind::RotCorpse]);
        events.extend(w.step_player_action(ActionAst::Wait));
    }
    assert_eq!(expired(&events), [Kind::RotCorpse, Kind::MeltIceAway]);
    assert_eq!(due(&w), []);
}

// C: do.c:2299 zombify_mon, monmove.c zombie_form
#[test]
fn a_bitten_human_gets_up_as_a_zombie() {
    for genocided in [false, true] {
        let mut w = one_hero::new(9);
        w.arena.actors.retain(|id, _| id == w.player_id);
        let at = floor(&w);
        let name = w.ruleset.monster_by_id(M::HUMAN).unwrap().name.clone();
        let on = ItemLocation::Floor(at);
        let body = w.ruleset.create_corpse_record(&name, on).unwrap();
        let body = w.arena.spawn_item(body);
        if genocided {
            let gone = &mut w.genocide_registry.genocided_species;
            gone.insert("human zombie".into());
        }
        w.start_object_timer(Target::Active(body), Kind::ZombifyMon, 1)
            .unwrap();
        w.step_player_action(ActionAst::Wait);
        assert!(!w.arena.items.contains_key(body), "the corpse is gone");
        let risen = w.arena.actors.iter().find(|(id, _)| *id != w.player_id);
        let who = risen.and_then(|(_, m)| w.ruleset.monster_for_actor(m)?.id);
        let zombie = (!genocided).then_some(M::HUMAN_ZOMBIE);
        assert_eq!(who, zombie, "genocided: {genocided}");
    }
}

/// `level.traps` changes only in `maketrap`, `deltrap` and the oracle's
/// loader.
#[test]
fn traps_come_and_go_only_through_maketrap_and_deltrap() {
    /// The files that may, each with its owner.
    const MAY: [&str; 2] = [
        "trap/make.rs",        // maketrap and deltrap
        "oracle/sq_things.rs", // the loader of a trace
    ];
    fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, found);
                continue;
            }
            let name = path.to_string_lossy().replace('\\', "/");
            if !name.ends_with(".rs") || name.ends_with("tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let squeezed: String = text.split_whitespace().collect();
            let changes = ["insert(", "remove(", "clear("];
            if changes
                .iter()
                .any(|c| squeezed.contains(&format!("level.traps.{c}")))
            {
                found.push(name);
            }
        }
    }
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut found = Vec::new();
    walk(std::path::Path::new(src), &mut found);
    assert!(!found.is_empty());
    found.retain(|f| !MAY.iter().any(|m| f.ends_with(m)));
    assert_eq!(found, Vec::<String>::new());
}
