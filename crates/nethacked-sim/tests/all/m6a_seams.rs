//! M6a's seams (card X1): the tiles, the traps and what a save keeps of them.

#![allow(clippy::duplicate_mod)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ItemLocation;
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::epitaphs::{EPITAPHS, FILECHUNKSIZE};
use nethacked_data::symbols::{cmap::*, MAP_SYMS};
use nethacked_data::{create_item_record, ItemKindId};
use nethacked_dungeon::level::SqRoom;
use nethacked_dungeon::region::{NhRect, NhRegion, REG_HERO_INSIDE, REG_NOT_HEROS};
use nethacked_sim::carry_over::{migr, utotype, DigInfo, Goto, LaunchPlace, MigratingObj, Xlock};
use nethacked_sim::occupation::Occupation;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Alignment, BranchId, Buc, DoorState, Tile, TrapRecord, TrapType, TrapVl};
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
        (
            Tile::SecretDoor {
                locked: on(0),
                trapped: on(1),
            },
            SDOOR,
        ),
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
        // dbridge.c is_pool: is_moat of a raised bridge over its moat too
        let pools = [POOL, MOAT, WATER, DRAWBRIDGE_UP];
        assert_eq!(tile.is_pool(), pools.contains(&typ), "{tile:?}");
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

#[test]
fn a_save_keeps_the_level_and_world_fields_of_the_milestone() {
    let mut w = room();
    let here = at(5, 5);
    w.level.sq.insert(
        here,
        SqRoom {
            nondiggable: true,
            nonpasswall: true,
            candig: true,
            ..SqRoom::default()
        },
    );
    let flags = &mut w.level.flags;
    (flags.hardfloor, flags.is_cavernous_lev) = (true, true);
    (flags.arboreal, flags.graveyard, flags.temperature) = (true, true, -1);
    (flags.nfountains, flags.nsinks) = (2, 3);
    w.level.regions.push(cloud());
    let grave = Engraving::new("R.I.P.", EngravingMedium::Headstone);
    w.level.set_engraving(here, grave.clone());
    let dagger = || create_item_record(ItemKindId::DAGGER, ItemLocation::Limbo, Buc::Uncursed);
    let item = w.arena.spawn_item(dagger());
    let other = w.arena.spawn_item(dagger());
    w.arena.set_location(item, ItemLocation::Buried(here));
    w.arena.set_location(other, ItemLocation::Migrating);
    w.carry.migrating_objs.push(MigratingObj {
        item: other,
        dst: (0, 3),
        flags: migr::EXACT_XY | migr::NOBREAK,
        place: Some(here),
        species: Some(12),
    });
    w.carry.launchplace = Some(LaunchPlace { item, at: here });
    w.carry.goto = Goto {
        utotype: utotype::PORTAL | utotype::DEFERRED,
        utolev: (1, 2),
        pre_msg: Some("before".into()),
        post_msg: Some("after".into()),
    };
    w.carry.digging = DigInfo {
        effort: 40,
        level: (0, 1),
        pos: Some(here),
        lastdigtime: 9,
        down: true,
        chew: true,
        warned: true,
        quiet: true,
    };
    w.carry.xlock = Xlock {
        door: Some(here),
        container: Some(item),
        picktyp: 1,
        chance: 70,
        usedtime: 2,
        magic_key: true,
    };
    w.plight.uinwater = true;

    let json = w.to_save_json().expect("serialize");
    let back: SimulationWorld = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back.level.sq(here), w.level.sq(here));
    assert_eq!(back.level.flags, w.level.flags);
    assert_eq!(back.level.regions, [cloud()]);
    assert_eq!(back.level.get_engraving(here), Some(&grave));
    assert_eq!(back.arena.items[item].location, ItemLocation::Buried(here));
    assert_eq!(back.arena.items[other].location, ItemLocation::Migrating);
    // C saves no gx.xlock: only a question or an occupation keeps it
    assert_eq!(back.carry.xlock, Xlock::default());
    w.moveloop.occupation = Some(Occupation::ForcingLock);
    let json = w.to_save_json().expect("serialize");
    let back: SimulationWorld = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back.carry, w.carry);
    assert!(back.plight.uinwater);
}

fn cloud() -> NhRegion {
    let rect = NhRect {
        lx: 2,
        ly: 2,
        hx: 4,
        hy: 4,
    };
    NhRegion {
        bounding_box: rect,
        rects: vec![rect],
        attach_2_u: true,
        attach_2_m: 7,
        enter_msg: Some("in".into()),
        leave_msg: Some("out".into()),
        ttl: -1,
        expire_f: 1,
        can_enter_f: 2,
        enter_f: 3,
        can_leave_f: 4,
        leave_f: 5,
        inside_f: 6,
        player_flags: REG_HERO_INSIDE | REG_NOT_HEROS,
        monsters: vec![7, 8],
        visible: true,
        glyph: 9,
        arg: 8,
    }
}

/// makedefs' layout (do_rnd_access_file): the default line first and every
/// line at least `MD_PAD_RUMORS` bytes with its newline.
#[test]
fn the_epitaphs_keep_the_layout_c_draws_over() {
    assert!(EPITAPHS[0].starts_with("No matter where I went, here I am."));
    assert!(EPITAPHS.iter().all(|line| line.len() + 1 >= 60));
    let size: usize = EPITAPHS.iter().map(|line| line.len() + 1).sum();
    assert_eq!(size, FILECHUNKSIZE as usize);
}
