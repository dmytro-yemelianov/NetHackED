//! M5c L1, L2: the levels of C's `mklev` from the seeds of the level traces.

#[path = "support/isaac64.rs"]
mod isaac64;

use isaac64::Isaac64;
use nethacked_arena::ItemLocation;
use nethacked_dungeon::DungeonLevel;
use nethacked_sim::oracle::{self, Loader, TraceEvent};
use nethacked_sim::SimulationWorld;
use nethacked_types::Tile;

const TRACES: [&str; 6] = [
    "level-door-01",
    "level-door-02",
    "level-door-03",
    "level-plain-01",
    "level-plain-02",
    "level-plain-03",
];

/// C's `VAULT` room type.
const VAULT: i8 = 4;

/// The oracle kit's seeds (rnglog.patch, `sys_random_seed`): a splitmix64 stream from the
/// trace's seed, one number per `init_random` and `reseed_random`.
fn splitmix(seed: u64) -> impl Iterator<Item = u64> {
    let mut state = seed;
    std::iter::repeat_with(move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    })
}

/// The core draws of the `n`th `mklev` of the trace: the game seeds the core and display RNGs
/// once, and `mklev` reseeds both as it starts and as it ends.
fn mklev_draws(seed: u64, n: usize) -> Vec<u64> {
    let core = splitmix(seed).nth(2 + 4 * n).unwrap();
    let mut g = Isaac64::new(core);
    (0..40_000).map(|_| g.next_u64()).collect()
}

/// The trace's seed, from its header.
fn seed_of(name: &str) -> u64 {
    let path = format!(
        "{}/../../tests/oracle/traces/{name}.trace",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix("# seed: "))
        .unwrap();
    line.trim().parse().unwrap()
}

/// Each level the trace dumps, as the loader reads it.
pub fn c_levels(name: &str) -> Vec<SimulationWorld> {
    let t = oracle::load(name);
    let mut l = Loader::new(&t);
    let (mut out, mut fresh) = (Vec::new(), false);
    for e in &t.events {
        let begins = matches!(e, TraceEvent::State { tag, text } if tag == "level" && text.starts_with("begin"));
        fresh |= begins;
        let state = matches!(e, TraceEvent::State { .. });
        l.apply_event(e);
        if !state && fresh {
            out.push(l.world.clone());
            fresh = false;
        }
    }
    if fresh {
        l.end_group();
        out.push(l.world);
    }
    out
}

/// C's level `c` made again: its world with no monster but the hero and nothing on the
/// floor, a level of stone, and the draws of `mklev`.
pub fn bare(c: &SimulationWorld, draws: Vec<u64>) -> SimulationWorld {
    let mut w = c.clone();
    w.level = DungeonLevel::new_solid(Tile::Stone);
    let floor = w.arena.items.iter();
    let floor: Vec<_> = floor
        .filter(|(_, i)| matches!(i.location, ItemLocation::Floor(_)))
        .map(|(id, _)| id)
        .collect();
    for id in floor {
        w.arena.items.remove(id);
    }
    let hero = w.player_id;
    let others: Vec<_> = w
        .arena
        .actors
        .iter()
        .map(|(id, _)| id)
        .filter(|id| *id != hero)
        .collect();
    for id in others {
        w.arena.actors.remove(id);
    }
    w.attach_raw(draws);
    w
}

/// The rooms but the vault, by their place: C's `qsort` orders rooms of one `lx` as the C
/// library does, the port as they were made.
pub fn room_lines(w: &SimulationWorld) -> Vec<String> {
    let rooms = w.level.rooms.iter().filter(|r| r.rtype != VAULT);
    let line = |r: &nethacked_dungeon::Room| {
        let (lx, hx, ly, hy) = (r.x1 + 1, r.x2 - 1, r.y1 + 1, r.y2 - 1);
        format!("lx={lx:02} hx={hx} ly={ly:02} hy={hy} rlit={}", r.rlit)
    };
    let mut lines: Vec<String> = rooms.map(line).collect();
    lines.sort();
    lines
}

/// L1: `makerooms` then `sort_rooms` puts the rooms where C's `mklev` does, lit as C's are,
/// on every level of the six traces (C's `getbones` and `makelevel` draw once each first).
#[test]
fn the_rooms_of_each_trace_level_are_c_rooms() {
    for name in TRACES {
        for (n, c) in c_levels(name).iter().enumerate() {
            let mut w = bare(c, mklev_draws(seed_of(name), n).split_off(2));
            w.init_rect();
            w.makerooms();
            w.sort_rooms();
            assert_eq!(room_lines(&w), room_lines(c), "{name} level {}", c.depth);
        }
    }
}

/// Where the port of `mklev` leaves C before the loop that fills each room (mklev.c:1404).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stop {
    /// C's level to that loop: its map, rooms, doors and stairs.
    None,
    /// The engine's Sokoban on depth 4, where C has no branch: `mk_knox_portal` draws in C
    /// and not in the port, so the vault's teleporter niche and later doors part.
    KnoxPortal,
    /// The rooms only: C's `qsort` orders rooms of one `lx` as the C library does (door-01's
    /// depth 4, plain-01's depth 3), and the plain traces' C makes no corridor (F198).
    Rooms,
}

/// The step each trace level stops at, by its trace and depth.
fn stop(name: &str, depth: usize) -> Stop {
    match (name, depth) {
        (n, _) if n.starts_with("level-plain") => Stop::Rooms,
        ("level-door-01", 4) => Stop::Rooms,
        ("level-door-03", 4) => Stop::KnoxPortal,
        _ => Stop::None,
    }
}

/// A square's kind as the trace's rows tell it (the loader's `Tile` of C's `typ`); the
/// furniture is `fill_ordinary_room`'s, after the loop.
fn kind(t: &Tile) -> char {
    match t {
        Tile::Stone => ' ',
        Tile::SecretCorr => 's',
        Tile::Wall { .. } => '-',
        Tile::Room | Tile::Altar { .. } | Tile::Fountain { .. } => '.',
        Tile::Sink { .. } | Tile::Grave { .. } => '.',
        Tile::Corr => '#',
        Tile::Door { .. } => '+',
        Tile::SecretDoor { .. } => 'S',
        Tile::Stairs { .. } | Tile::BranchStairs { .. } => '>',
        _ => '?',
    }
}

/// The trace's stairs of each level, as [`stair_lines`] writes them.
fn c_stairs(name: &str) -> Vec<Vec<String>> {
    let path = format!(
        "{}/../../tests/oracle/traces/{name}.trace",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("level begin") {
            out.push(Vec::new());
        } else if let Some(rest) = line.strip_prefix("level stair ") {
            let f: Vec<&str> = rest.split(' ').collect();
            let to = f[3].trim_start_matches("to=");
            let to = if to.starts_with("0,") { to } else { "branch" };
            out.last_mut()
                .unwrap()
                .push(format!("{} {} {to} {}", f[0], f[1], f[4]));
        }
    }
    out
}

/// The level's stairways, first to last: a branch's (into another dungeon: the engine's
/// numbers of dungeons are not C's) by its place only.
fn stair_lines(w: &SimulationWorld) -> Vec<String> {
    let line = |s: &nethacked_dungeon::Stairway| {
        let to = match s.tolev.0 {
            0 => format!("{},{}", s.tolev.0, s.tolev.1),
            _ => "branch".to_string(),
        };
        let t = u8::from(s.u_traversed);
        format!("{},{} up={} {to} traversed={t}", s.sx, s.sy, u8::from(s.up))
    };
    w.level.stairs.iter().map(line).collect()
}

/// The squares whose kind differs, but those of a branch's stairs (`skip`) and, with
/// `doors`, a door's.
fn map_diffs(
    w: &SimulationWorld,
    c: &SimulationWorld,
    skip: &[String],
    doors: bool,
) -> Vec<String> {
    let mut out = Vec::new();
    for y in 0..21 {
        for x in 1..80 {
            let at = nethacked_types::Coord::new_unchecked(x, y);
            let (g, e) = (kind(w.level.get_tile(at)), kind(c.level.get_tile(at)));
            // a niche has its door and its secret corridor
            let door = |k: char| "+Ss".contains(k);
            let skipped = skip.iter().any(|s| s.starts_with(&format!("{x},{y} ")));
            if g != e && !skipped && !(doors && (door(g) || door(e))) {
                out.push(format!("{x},{y} got '{g}' C '{e}'"));
            }
        }
    }
    out
}

/// The rooms by their place, with their kind unless `do_mkroom` chose it.
fn rooms_of(w: &SimulationWorld, rtype: bool) -> Vec<String> {
    let line = |r: &nethacked_dungeon::Room| {
        let (lx, hx, ly, hy) = (r.x1 + 1, r.x2 - 1, r.y1 + 1, r.y2 - 1);
        let special = r.rtype != 0 && r.rtype != VAULT;
        let rtype = if rtype || !special { r.rtype } else { 0 };
        format!(
            "lx={lx:02} hx={hx} ly={ly:02} hy={hy} rlit={} rtype={rtype}",
            r.rlit
        )
    };
    let mut lines: Vec<String> = w.level.rooms.iter().map(line).collect();
    lines.sort();
    lines
}

/// L2: C's `mklev` from the seed of each trace level makes C's level, to the loop that
/// fills each room (mklev.c:1404) or the step [`stop`] names: its rooms and vault, doors,
/// corridors, niches and stairs, its branch's stairs and the stairs the hero came by.
#[test]
fn each_trace_level_is_c_level_to_the_loop_that_fills_each_room() {
    for name in TRACES {
        let stairs = c_stairs(name);
        for (n, c) in c_levels(name).iter().enumerate() {
            let at = format!("{name} level {}", c.depth);
            let mut w = bare(c, mklev_draws(seed_of(name), n));
            w.mklev(&mut Vec::new());
            let stop = stop(name, c.depth);
            if stop == Stop::Rooms {
                // the vault comes after the corridors
                assert_eq!(room_lines(&w), room_lines(c), "{at}");
                continue;
            }
            assert_eq!(
                rooms_of(&w, stop == Stop::None),
                rooms_of(c, stop == Stop::None),
                "{at}"
            );
            let (got, exp) = (stair_lines(&w), &stairs[n]);
            let ours = |v: &[String]| {
                v.iter()
                    .filter(|s| !s.contains("branch"))
                    .cloned()
                    .collect::<Vec<_>>()
            };
            if stop == Stop::None {
                // the engine's Sokoban is on depth 4, where C has no branch (M6b)
                let sokoban = c.depth == 4 && !exp.iter().any(|s| s.contains("branch"));
                let got = if sokoban { ours(&got) } else { got.clone() };
                assert_eq!(&got, exp, "{at}");
                assert_eq!(w.level.doors, c.level.doors, "{at}");
            } else {
                assert_eq!(ours(&got), ours(exp), "{at}");
            }
            let skip: Vec<String> = got
                .iter()
                .chain(exp)
                .filter(|s| s.contains("branch"))
                .cloned()
                .collect();
            let diffs = map_diffs(&w, c, &skip, stop == Stop::KnoxPortal);
            assert!(diffs.is_empty(), "{at}: {diffs:?}");
        }
    }
}
