//! M6a's seams (card X1): the tiles, the traps and what a save keeps of them.

#![allow(clippy::duplicate_mod)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_data::symbols::{cmap::*, MAP_SYMS};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Alignment, BranchId, DoorState, Tile, TrapRecord, TrapType, TrapVl};
use walk::{at, room};

/// rm.h `enum levl_typ_types`.
const STONE: u8 = 0;
const VWALL: u8 = 1;
const HWALL: u8 = 2;
const DBWALL: u8 = 12;
const TREE: u8 = 13;
const SDOOR: u8 = 14;
const SCORR: u8 = 15;
const POOL: u8 = 16;
const MOAT: u8 = 17;
const WATER: u8 = 18;
const DRAWBRIDGE_UP: u8 = 19;
const LAVAPOOL: u8 = 20;
const LAVAWALL: u8 = 21;
const IRONBARS: u8 = 22;
const DOOR: u8 = 23;
const CORR: u8 = 24;
const ROOM: u8 = 25;
const STAIRS: u8 = 26;
const LADDER: u8 = 27;
const FOUNTAIN: u8 = 28;
const THRONE: u8 = 29;
const SINK: u8 = 30;
const GRAVE: u8 = 31;
const ALTAR: u8 = 32;
const ICE: u8 = 33;
const DRAWBRIDGE_DOWN: u8 = 34;
const AIR: u8 = 35;
const CLOUD: u8 = 36;

/// Every variant of `Tile`, with every value of its flags, and C's `typ`.
fn every_tile() -> Vec<(Tile, u8)> {
    let mut all = vec![
        (Tile::Stone, STONE),
        (Tile::Wall { horizontal: false }, VWALL),
        (Tile::Wall { horizontal: true }, HWALL),
        (Tile::Corr, CORR),
        (Tile::Room, ROOM),
        (Tile::Moat, MOAT),
        (Tile::Pool, POOL),
        (Tile::Lava, LAVAPOOL),
        (Tile::SecretCorr, SCORR),
        (Tile::Water, WATER),
        (Tile::LavaWall, LAVAWALL),
        (Tile::IronBars, IRONBARS),
        (Tile::Air, AIR),
        (Tile::Cloud, CLOUD),
        (Tile::Drawbridge { open: false }, DRAWBRIDGE_UP),
        (Tile::Drawbridge { open: true }, DRAWBRIDGE_DOWN),
    ];
    for state in [
        DoorState::Open,
        DoorState::Closed,
        DoorState::Locked,
        DoorState::Broken,
        DoorState::NoDoor,
    ] {
        for trapped in [false, true] {
            all.push((Tile::Door { state, trapped }, DOOR));
        }
    }
    for align in [
        Alignment::Lawful,
        Alignment::Neutral,
        Alignment::Chaotic,
        Alignment::Unaligned,
    ] {
        all.push((Tile::Altar { align }, ALTAR));
        all.push((Tile::HighAltar { align }, ALTAR));
    }
    for i in 0..8u8 {
        all.extend(flagged_tiles(i));
    }
    all
}

/// The tiles with flags, their flags the bits of `i`.
fn flagged_tiles(i: u8) -> [(Tile, u8); 10] {
    let on = |bit: u8| i & (1 << bit) != 0;
    let branch = Tile::BranchStairs {
        branch: BranchId::Sokoban,
        level: 3,
        up: on(0),
    };
    [
        (Tile::SecretDoor { locked: on(0) }, SDOOR),
        (Tile::Stairs { up: on(0) }, STAIRS),
        (branch, STAIRS),
        (Tile::Ladder { up: on(0) }, LADDER),
        (
            Tile::Fountain {
                looted: on(0),
                warned: on(1),
                blessed: on(2),
            },
            FOUNTAIN,
        ),
        (Tile::Throne { looted: on(0) }, THRONE),
        (
            Tile::Sink {
                pudding: on(0),
                dishwasher: on(1),
                ring: on(2),
            },
            SINK,
        ),
        (
            Tile::Tree {
                looted: on(0),
                swarm: on(1),
            },
            TREE,
        ),
        (
            Tile::Grave {
                disturbed: on(0),
                empty: on(1),
            },
            GRAVE,
        ),
        (Tile::Ice { was_moat: on(0) }, ICE),
    ]
}

/// Each predicate answers as rm.h's macro of the tile's `typ` does, and
/// sight as `does_block` (vision.c).
#[test]
fn every_predicate_answers_as_rm_h_does() {
    for (tile, typ) in every_tile() {
        let closed = matches!(
            tile,
            Tile::Door {
                state: DoorState::Closed | DoorState::Locked,
                ..
            }
        );
        assert_eq!(tile.typ(), typ, "{tile:?}");
        assert_eq!(tile.is_wall(), typ != STONE && typ <= DBWALL, "{tile:?}");
        assert_eq!(tile.is_obstructed(), typ < POOL, "{tile:?}");
        assert_eq!(tile.zap_pos(), typ >= POOL, "{tile:?}");
        assert_eq!(tile.accessible(), typ >= DOOR, "{tile:?}");
        assert_eq!(tile.is_room(), typ >= ROOM, "{tile:?}");
        assert_eq!(tile.is_furniture(), (STAIRS..=ALTAR).contains(&typ));
        assert_eq!(tile.is_air(), typ == AIR || typ == CLOUD, "{tile:?}");
        assert_eq!(tile.is_pool(), [POOL, MOAT, WATER].contains(&typ));
        assert_eq!(tile.is_lava(), typ == LAVAPOOL || typ == LAVAWALL);
        assert_eq!(tile.is_ice(), typ == ICE, "{tile:?}");
        assert_eq!(tile.is_passable(), typ >= DOOR && !closed, "{tile:?}");
        // the engine's raised bridge stands for its gate wall too
        let blocks = typ < POOL || [CLOUD, LAVAWALL, WATER, DRAWBRIDGE_UP].contains(&typ);
        assert_eq!(tile.is_transparent(), !(blocks || closed), "{tile:?}");
    }
}

/// trap.h `enum trap_types`, and the `defsym.h` name of each.
#[test]
fn every_trap_has_c_number_and_symbol() {
    let c = [
        "arrow trap",
        "dart trap",
        "falling rock trap",
        "squeaky board",
        "bear trap",
        "land mine",
        "rolling boulder trap",
        "sleeping gas trap",
        "rust trap",
        "fire trap",
        "pit",
        "spiked pit",
        "hole",
        "trap door",
        "teleportation trap",
        "level teleporter",
        "magic portal",
        "web",
        "statue trap",
        "magic trap",
        "anti-magic field",
        "polymorph trap",
        "vibrating square",
    ];
    let mut w = room();
    for (n, (trap_type, name)) in TrapType::ALL.into_iter().zip(c).enumerate() {
        assert_eq!(trap_type.ttyp() as usize, n + 1, "{trap_type:?}");
        assert_eq!(TrapType::from_ttyp(trap_type.ttyp()), Some(trap_type));
        let here = at(6, 6);
        let mut trap = TrapRecord::new(trap_type, here);
        trap.tseen = true;
        w.level.traps.insert(here, trap);
        let sym = w.seen_trap_sym(here).expect("seen");
        assert_eq!(MAP_SYMS[sym].explain, name);
    }
    assert_eq!(TrapType::from_ttyp(0), None);
    assert_eq!(TrapType::from_ttyp(24), None);
}

#[test]
fn every_tile_has_its_map_symbol() {
    let mut w = room();
    let here = at(6, 6);
    let cases = [
        (Tile::SecretCorr, S_stone),
        (Tile::Water, S_water),
        (Tile::LavaWall, S_lavawall),
        (Tile::IronBars, S_bars),
        (Tile::Ladder { up: true }, S_upladder),
        (Tile::Ladder { up: false }, S_dnladder),
        (Tile::Air, S_air),
        (Tile::Cloud, S_cloud),
        (Tile::Pool, S_pool),
        (Tile::Ice { was_moat: false }, S_ice),
    ];
    for (tile, sym) in cases {
        w.level.set_tile(here, tile.clone());
        assert_eq!(w.terrain_sym(here), sym, "{tile:?}");
    }
    for (tile, name) in [
        (every_flag(FOUNTAIN), "fountain"),
        (every_flag(THRONE), "opulent throne"),
        (every_flag(SINK), "sink"),
        (every_flag(TREE), "tree"),
        (every_flag(GRAVE), "grave"),
    ] {
        w.level.set_tile(here, tile.clone());
        assert_eq!(MAP_SYMS[w.terrain_sym(here)].explain, name);
        assert_eq!(w.dfeature_at(here).as_deref(), Some(name), "{tile:?}");
    }
}

/// The tile of `typ` with all its flags set.
fn every_flag(typ: u8) -> Tile {
    let found = flagged_tiles(7).into_iter().find(|(_, t)| *t == typ);
    found.expect("a flagged tile").0
}

#[test]
fn a_save_keeps_every_tile_and_the_traps_in_their_order() {
    let mut w = room();
    let tiles = every_tile();
    let square = |i: usize| at(1 + i % 70, 1 + i / 70);
    for (i, (tile, _)) in tiles.iter().enumerate() {
        w.level.set_tile(square(i), tile.clone());
    }
    let mut first = TrapRecord::new(TrapType::RollingBoulder, at(9, 9));
    first.launch = Some(at(9, 12));
    first.vl = TrapVl::Launch2(at(9, 6));
    let mut second = TrapRecord::new(TrapType::Hole, at(3, 3));
    second.dst = Some((0, 7));
    (second.once, second.madeby_u) = (true, true);
    w.level.traps.insert(first.coord, first);
    w.level.traps.insert(second.coord, second);

    let json = w.to_save_json().expect("serialize");
    let back: SimulationWorld = serde_json::from_str(&json).expect("deserialize");
    for (i, (tile, _)) in tiles.iter().enumerate() {
        assert_eq!(back.level.get_tile(square(i)), tile);
    }
    let order: Vec<TrapRecord> = back.level.traps.values().copied().collect();
    assert_eq!(order, [second, first]);
}
