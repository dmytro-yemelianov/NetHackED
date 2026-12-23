//! The replay of the level traces (`tests/oracle/traces/levels`): a card of wave 1 makes its
//! test with [`assert_replays`], and the comparison itself is proved here with planted
//! differences.

#[path = "support/isaac64.rs"]
mod isaac64;

use std::path::Path;

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_sim::oracle::{
    self, level_diffs, replay_dungeon, replay_dungeon_with, replay_level, replay_level_with, Draw,
    LevelMode, LevelReport, LevelTrace, Reach, Seg,
};
use nethacked_sim::world::SimulationWorld;
use nethacked_types::{Coord, Tile, WallType, COLNO, ROWNO};

/// The traces of `levels/` whose names start with `prefix`, without the extension.
pub(super) fn names(prefix: &str) -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/oracle/traces/levels");
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .expect("the level traces")
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".trace").map(str::to_string)
        })
        .filter(|n| n.starts_with(prefix))
        .collect();
    out.sort();
    out
}

pub(super) fn trace(name: &str) -> LevelTrace {
    LevelTrace::parse(&oracle::load(&format!("levels/{name}")))
}

/// C's raw numbers of level `i`, from the seed of its marks.
pub(super) fn raws(t: &LevelTrace, i: usize) -> Vec<u64> {
    let (seed, n) = t.raws_of(i);
    let mut isaac = isaac64::Isaac64::new(seed);
    (0..n).map(|_| isaac.next_u64()).collect()
}

pub(super) fn replay(name: &str, mode: LevelMode) -> Vec<LevelReport> {
    let t = trace(name);
    let one = |i| replay_level(&t, i, mode, &raws(&t, i));
    (0..t.levels.len()).map(one).collect()
}

/// The test of a card: every level of the trace is replayed; with `whole` it must agree to
/// the end, else it may stop at a stub of another card that was reached after `least` draws.
pub(super) fn assert_replays(name: &str, mode: LevelMode, whole: bool, least: usize) {
    for report in replay(name, mode) {
        match report.verdict() {
            Ok(Reach::Whole) => {}
            Ok(Reach::UpTo { stub, draws }) => {
                assert!(
                    !whole && draws >= least,
                    "{name}: {draws} draws, then {stub}"
                );
            }
            Err(why) => panic!("{name}: {why}"),
        }
    }
}

/// The draws of level 0 between `load_special`'s entry and return, or `None` in a
/// compacted trace, which does not name them.
fn calls(t: &LevelTrace) -> Option<Vec<Draw>> {
    let made = &t.levels[0];
    let (enter, leave) = (made.mark("enter")?, made.mark("leave")?);
    let segs = &made.segs[enter.at..leave.at];
    let one = |s: &Seg| match s {
        Seg::Draw(d) => Some(d.clone()),
        Seg::Hash { .. } => None,
    };
    segs.iter().map(one).collect()
}

fn draw(w: &mut SimulationWorld, func: &str, args: &[i64]) {
    let x = *args.last().expect("a draw's argument") as u32;
    match func {
        "rn2" => drop(w.rn2(x)),
        "rnd" => drop(w.rnd(x)),
        "d" => drop(w.d(args[0] as u32, x)),
        "rne" => drop(w.rne(x)),
        "rnl" => drop(w.rnl(x)),
        "rnz" => drop(w.rnz(x as i32)),
        other => panic!("draw {other}"),
    }
}

/// An engine that makes `calls` and then C's level, with `plant` changing the level.
/// Returns the report and whether `plant` found something to change.
fn faithful(
    t: &LevelTrace,
    calls: &[Draw],
    plant: impl Fn(&mut SimulationWorld) -> bool,
) -> (LevelReport, bool) {
    let leave = t.levels[0].mark("leave").expect("a leave mark");
    let mut planted = false;
    let mut engine = |w: &mut SimulationWorld, _: &mut Vec<_>| {
        calls.iter().for_each(|d| draw(w, &d.func, &d.args));
        let (c, _) = t.c_world(leave);
        w.adopt(c);
        planted = plant(w);
    };
    let report = replay_level_with(t, 0, LevelMode::Load, &raws(t, 0), &mut engine);
    (report, planted)
}

#[test]
fn a_faithful_engine_agrees_draw_for_draw() {
    let mut whole = 0;
    for name in names("splev-") {
        let t = trace(&name);
        let Some(calls) = calls(&t) else { continue };
        let (report, _) = faithful(&t, &calls, |_| true);
        assert_eq!(report.verdict(), Ok(Reach::Whole), "{name}");
        assert_eq!(report.compared, report.c_draws, "{name}");
        whole += 1;
    }
    assert!(whole > 50, "{whole} uncompacted traces");
}

/// Plants `plant` in the first trace of `among` it applies to and expects `words` in the
/// failure.
fn found(among: &str, words: &str, plant: impl Fn(&mut SimulationWorld) -> bool) {
    for name in names(among) {
        let t = trace(&name);
        let Some(calls) = calls(&t) else { continue };
        let (report, planted) = faithful(&t, &calls, &plant);
        if !planted {
            continue;
        }
        let why = report.verdict().expect_err("the planted difference");
        assert!(why.contains(words), "{name}: no {words:?} in {why}");
        return;
    }
    panic!("no trace of {among} to plant {words:?} in");
}

/// The same against a block itself, for what only compacted traces or the `end` marks
/// have: the first block that `plant` changes.
fn found_in_block(words: &str, plant: impl Fn(&mut SimulationWorld) -> bool) {
    for name in names("") {
        let t = trace(&name);
        for mark in t
            .levels
            .iter()
            .flat_map(|l| &l.marks)
            .filter(|m| !m.block.is_empty())
        {
            let (mut w, _) = t.c_world(mark);
            if !plant(&mut w) {
                continue;
            }
            let (diffs, _) = level_diffs(&t, mark, &w);
            let told = diffs.iter().any(|d| d.contains(words));
            assert!(told, "{name}: no {words:?} in {diffs:?}");
            return;
        }
    }
    panic!("no block to plant {words:?} in");
}

/// Changes the first square that `change` gives a new tile for.
fn retile(w: &mut SimulationWorld, change: impl Fn(&Tile) -> Option<Tile>) -> bool {
    let squares = (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| Coord::new_unchecked(x, y)));
    for at in squares {
        if let Some(tile) = change(w.level.get_tile(at)) {
            w.level.set_tile(at, tile);
            return true;
        }
    }
    false
}

#[test]
fn a_planted_square_wall_or_light_is_found() {
    let square = |t: &Tile| matches!(t, Tile::Room).then_some(Tile::Corr);
    found("splev-", "typ", |w| retile(w, square));
    let wall = |t: &Tile| match t {
        Tile::Wall { typ } if *typ != WallType::Vertical => Some(Tile::Wall {
            typ: WallType::Vertical,
        }),
        _ => None,
    };
    found("splev-", "typ", |w| retile(w, wall));
    found("splev-", " lit:", |w| {
        let Some(lit) = w.level.lit.as_mut() else {
            return false;
        };
        lit[10][10] = !lit[10][10];
        true
    });
}

#[test]
fn a_planted_room_or_subroom_is_found() {
    found("splev-", "room 0 rtype", |w| {
        w.level.rooms.first_mut().map(|r| r.rtype += 1).is_some()
    });
    found("splev-", "subroom 0 irregular", |w| {
        let sub = w.level.subrooms.first_mut();
        sub.map(|r| r.irregular = !r.irregular).is_some()
    });
}

#[test]
fn a_planted_door_stair_trap_or_region_is_found() {
    found("splev-", "doors", |w| w.level.doors.pop().is_some());
    found("splev-", "stairs", |w| {
        let stair = w.level.stairs.first_mut();
        stair.map(|s| s.up = !s.up).is_some()
    });
    found("splev-", "trap", |w| {
        let at = w.level.traps.keys().next().copied();
        at.and_then(|at| w.level.traps.remove(&at)).is_some()
    });
    found_in_block("regions", |w| w.level.regions.pop().is_some());
    found("splev-", "stairs", |w| {
        let two = w.level.stairs.len() > 1;
        if two {
            w.level.stairs.swap(0, 1);
        }
        two
    });
}

#[test]
fn a_planted_wall_mode_is_found_at_the_end_of_a_level() {
    let t = trace("level-real-01");
    let end = t.levels[0].mark("end").expect("an end mark");
    for door in [false, true] {
        let (mut w, _) = t.c_world(end);
        let squares = (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| Coord::new_unchecked(x, y)));
        let of_kind = |c: &Coord| match w.level.get_tile(*c) {
            Tile::Wall { .. } => !door,
            Tile::SecretDoor { .. } => door,
            _ => false,
        };
        let Some(at) = squares.into_iter().find(of_kind) else {
            assert!(door, "no wall");
            continue;
        };
        let info = w.level.wall_info(at);
        w.level.set_wall_info(at, info ^ 1);
        let (diffs, _) = level_diffs(&t, end, &w);
        let want = format!("sq {},{} wall_mode:", at.x, at.y);
        assert!(diffs.iter().any(|d| d.starts_with(&want)), "{diffs:?}");
    }
}

#[test]
fn a_planted_monster_or_object_is_found() {
    found("splev-", "mon ", |w| {
        let id = w.fmon().into_iter().next();
        let mon = id.and_then(|id| w.arena.actors.get_mut(id));
        mon.map(|a| a.hp += 1).is_some()
    });
    found("splev-", "pile", |w| {
        let floor = |i: &(_, &mut ItemRecord)| matches!(i.1.location, ItemLocation::Floor(_));
        let item = w.arena.items.iter_mut().find(floor);
        item.map(|(_, i)| i.quantity += 1).is_some()
    });
    found_in_block("buried", |w| {
        let buried = |i: &(_, &mut ItemRecord)| matches!(i.1.location, ItemLocation::Buried(_));
        let item = w.arena.items.iter_mut().find(buried);
        item.map(|(_, i)| i.quantity += 1).is_some()
    });
}

#[test]
fn a_planted_flag_area_or_zone_is_found() {
    found("splev-", "flags.has_shop", |w| {
        w.level.flags.has_shop = !w.level.flags.has_shop;
        true
    });
    found("splev-", "updest", |w| w.level.updest.take().is_some());
    found("splev-", "exclusion zones", |w| {
        w.level.exclusion_zones.push(Default::default());
        true
    });
}

/// The first uncompacted `splev` trace and its draws.
fn plain() -> (LevelTrace, Vec<Draw>) {
    let mut all = names("splev-").into_iter().map(|n| trace(&n));
    let with = all.find_map(|t| {
        let calls = calls(&t).filter(|c| c.len() > 250)?;
        Some((t, calls))
    });
    with.expect("an uncompacted trace")
}

#[test]
fn the_first_draw_that_parts_is_named_with_cs_place() {
    let (t, mut calls) = plain();
    let c = calls[7].clone();
    *calls[7].args.last_mut().expect("an argument") += 1;
    let (report, _) = faithful(&t, &calls, |_| true);
    assert_eq!(report.compared, 7);
    let why = report.verdict().expect_err("a draw with other sides");
    assert!(
        why.contains("draw 7: C drew") && why.contains(&c.site),
        "{why}"
    );

    let (t, mut calls) = plain();
    calls.pop();
    let (report, _) = faithful(&t, &calls, |_| true);
    let why = report.verdict().expect_err("a draw short");
    assert!(why.contains("no more draws"), "{why}");
}

/// FNV-1a 64 as `scripts/oracle/levels.py` writes a `level drawhash`.
fn fnv(calls: &[Draw]) -> u64 {
    let line = |d: &Draw| {
        let args: Vec<String> = d.args.iter().map(i64::to_string).collect();
        format!("{}({})={}\n", d.func, args.join(","), d.result)
    };
    let text: String = calls.iter().map(line).collect();
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// [`plain`]'s trace with the draws of its file compacted, and those draws.
fn compacted() -> (LevelTrace, Vec<Draw>) {
    let (mut t, calls) = plain();
    let made = &mut t.levels[0];
    let (from, to) = (
        made.mark("enter").map_or(0, |m| m.at),
        made.mark("leave").map_or(0, |m| m.at),
    );
    let run = |c: &[Draw]| {
        let each = c.iter().map(std::slice::from_ref);
        Seg::Hash {
            n: c.len(),
            hash: fnv(c),
            each: each.map(|d| (fnv(d) % 4093) as u16).collect(),
        }
    };
    let runs: Vec<Seg> = calls.chunks(100).map(run).collect();
    let dropped = (to - from) - runs.len();
    made.segs.splice(from..to, runs);
    for mark in made.marks.iter_mut().filter(|m| m.at >= to) {
        mark.at -= dropped;
    }
    (t, calls)
}

#[test]
fn a_compacted_trace_names_the_first_draw_that_differs() {
    let (t, calls) = compacted();
    let (report, _) = faithful(&t, &calls, |_| true);
    assert_eq!(report.verdict(), Ok(Reach::Whole));
    let mut wrong = calls.clone();
    *wrong[150].args.last_mut().expect("an argument") += 1;
    let (mut report, _) = faithful(&t, &wrong, |_| true);
    assert_eq!(report.compared, 150);
    let why = report
        .verdict()
        .expect_err("another draw in the second run");
    assert!(why.contains("draw 150: C's hashed run"), "{why}");
    // a stub entered later in that run stands nowhere near the fault
    report.stubs = vec![("lspo_trap", 180)];
    assert!(report.verdict().is_err());
    report.stubs = vec![("lspo_trap", 150)];
    let upto = Reach::UpTo {
        stub: "lspo_trap",
        draws: 150,
    };
    assert_eq!(report.verdict(), Ok(upto));
}

#[test]
fn a_dungeon_whose_themes_c_had_loaded_starts_with_their_align() {
    let mut loaded = 0;
    for name in names("level-real-") {
        let t = trace(&name);
        let want = t.levels[0].mark("end").and_then(|m| m.align.clone());
        let mut got = None;
        let mut engine = |w: &mut SimulationWorld, _: &mut Vec<_>| {
            got = (w.dungeon.dungeons.iter()).find_map(|d| d.themes_align.clone());
        };
        replay_level_with(&t, 0, LevelMode::Mklev, &raws(&t, 0), &mut engine);
        assert_eq!(got, want, "{name}");
        loaded += usize::from(want.is_some());
    }
    assert!(loaded > 10, "{loaded} traces with the themes loaded");
}

#[test]
fn a_field_the_engine_cannot_hold_is_named() {
    let t = trace("splev-Cav-goal");
    let leave = t.levels[0].mark("leave").expect("a leave mark");
    let (w, _) = t.c_world(leave);
    let (_, skipped) = level_diffs(&t, leave, &w);
    assert!(
        skipped.iter().any(|s| s.starts_with("header.role Caveman")),
        "{skipped:?}"
    );
}

#[test]
fn a_stub_before_any_draw_of_the_file_fails_and_is_named() {
    let report = LevelReport {
        c_draws: 40,
        compared: 1,
        lead: 1,
        parted: Some("draw 1".into()),
        stubs: vec![("load_special", 1)],
        ..LevelReport::default()
    };
    let why = report.verdict().expect_err("nothing was compared");
    assert!(
        why.contains("reached the stub load_special before any draw"),
        "{why}"
    );
    let later = LevelReport {
        compared: 9,
        stubs: vec![("lspo_room", 9)],
        ..report.clone()
    };
    let upto = Reach::UpTo {
        stub: "lspo_room",
        draws: 9,
    };
    assert_eq!(later.verdict(), Ok(upto));
    let early = LevelReport {
        stubs: vec![("lspo_room", 3)],
        ..later
    };
    assert!(early.verdict().is_err(), "a stub far from the difference");
}

#[test]
fn a_stub_excuses_no_difference_when_every_draw_agrees() {
    let (t, calls) = plain();
    let plant = |w: &mut SimulationWorld| {
        let id = w.fmon().into_iter().next();
        let mon = id.and_then(|id| w.arena.actors.get_mut(id));
        mon.map(|a| a.hp += 1).is_some()
    };
    let (mut report, planted) = faithful(&t, &calls, plant);
    assert!(planted && report.parted.is_none(), "{:?}", report.parted);
    // a stub that draws nothing, entered in the middle of the file
    report.stubs = vec![("lspo_non_diggable", report.compared / 2)];
    let why = report.verdict().expect_err("a wrong monster");
    assert!(
        why.contains("mon ") && why.contains("lspo_non_diggable"),
        "{why}"
    );
}

#[test]
fn a_planted_difference_in_the_dungeon_is_found() {
    let games = trace("dungeon").dungeons;
    assert_eq!(games.len(), 50);
    for (n, game) in games.iter().enumerate() {
        let mut engine = |w: &mut SimulationWorld| {
            game.draws.iter().for_each(|d| draw(w, &d.func, &d.args));
            w.dungeon = game.dungeon();
        };
        let report = replay_dungeon_with(game, &mut engine);
        assert_eq!(report.verdict(), Ok(Reach::Whole), "game {n}");
    }
    let mut engine = |w: &mut SimulationWorld| {
        games[0]
            .draws
            .iter()
            .for_each(|d| draw(w, &d.func, &d.args));
        w.dungeon = games[0].dungeon();
        w.dungeon.topology.oracle_level.dlevel += 1;
        w.dungeon.dungeons[0].num_dunlevs += 1;
    };
    let why = replay_dungeon_with(&games[0], &mut engine).verdict();
    let why = why.expect_err("the planted difference");
    assert!(
        why.contains("dungeon.topology") && why.contains("dungeons[0]"),
        "{why}"
    );
}

#[test]
fn a_planted_level_reached_of_the_dungeon_is_found() {
    let game = &trace("dungeon").dungeons[0];
    let mut engine = |w: &mut SimulationWorld| {
        game.draws.iter().for_each(|d| draw(w, &d.func, &d.args));
        w.dungeon = game.dungeon();
        w.dungeon.dungeons[0].dunlev_ureached = 0;
    };
    let why = replay_dungeon_with(game, &mut engine).verdict();
    let why = why.expect_err("dunlev_ureached of the first dungeon");
    assert!(why.contains("dungeons[0]"), "{why}");
}

#[test]
fn dungeon_replays() {
    for (n, game) in trace("dungeon").dungeons.iter().enumerate() {
        assert_eq!(replay_dungeon(game).verdict(), Ok(Reach::Whole), "game {n}");
    }
}

#[test]
#[ignore = "waits for G1 (load_special) and the cards of wave 1"]
fn splev_replays_from_load_special() {
    for name in names("splev-") {
        assert_replays(&name, LevelMode::Load, true, 0);
    }
}

#[test]
#[ignore = "waits for M1 (makemaz)"]
fn maze_replays_whole_from_makemaz() {
    for name in names("maze-") {
        assert_replays(&name, LevelMode::Steps, true, 0);
    }
}

#[test]
#[ignore = "waits for M2 (makeroguerooms, makerogueghost) and C2 (the rest of makelevel)"]
fn rogue_replays_whole() {
    for name in names("rogue-") {
        assert_replays(&name, LevelMode::Steps, true, 0);
    }
}

#[test]
#[ignore = "waits for C2: mklev's own makelevel (themed rooms, special rooms, real levels)"]
fn ordinary_levels_replay_from_mklev() {
    for prefix in ["themed-", "zoo-", "level-real-"] {
        for name in names(prefix) {
            assert_replays(&name, LevelMode::Mklev, true, 0);
        }
    }
}

#[test]
fn every_block_of_every_trace_agrees_with_itself() {
    for prefix in [
        "splev-",
        "maze-",
        "zoo-",
        "themed-",
        "level-real-",
        "rogue-",
    ] {
        for name in names(prefix) {
            let t = trace(&name);
            assert!(!t.levels.is_empty(), "{name}");
            for made in &t.levels {
                assert!(made.mark("end").is_some(), "{name}");
                for mark in &made.marks {
                    if mark.block.is_empty() {
                        continue;
                    }
                    let (c, _) = t.c_world(mark);
                    let (diffs, _) = level_diffs(&t, mark, &c);
                    assert!(diffs.is_empty(), "{name} {}: {diffs:?}", mark.kind);
                }
            }
        }
    }
}
