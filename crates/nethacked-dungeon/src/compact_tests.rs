use super::*;
use crate::compact_tile::{decode_tile, encode_tile, BRANCH_STAIRS};
use nethacked_types::{Alignment, BranchId, DoorState, TrapRecord, TrapType, WallType};

#[test]
fn hex_roundtrip() {
    assert_eq!(hex_encode(&[]), "");
    assert_eq!(hex_encode(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
    assert_eq!(
        hex_decode("000fa5ff").unwrap(),
        vec![0x00, 0x0f, 0xa5, 0xff]
    );
    assert_eq!(hex_decode("").unwrap(), Vec::<u8>::new());
    assert!(hex_decode("0").is_err());
    assert!(hex_decode("zz").is_err());
}

/// Every altar of C's `altarmask`, every drawbridge of its
/// `drawbridgemask`, raised and lowered, and `DBWALL`.
fn altars_and_bridges() -> Vec<Tile> {
    let mut out = vec![Tile::DrawbridgeWall];
    for align in [
        Alignment::Lawful,
        Alignment::Neutral,
        Alignment::Chaotic,
        Alignment::Unaligned,
    ] {
        for bits in 0..4 {
            let (shrine, sanctum) = (bits & 1 != 0, bits & 2 != 0);
            out.push(Tile::Altar {
                align,
                shrine,
                sanctum,
            });
        }
    }
    for mask in (0..4).flat_map(|dir| [0, 4, 8, 16].map(|under| dir | under)) {
        out.push(Tile::drawbridge_of(false, mask));
        out.push(Tile::drawbridge_of(true, mask));
        assert_eq!(Tile::drawbridge_of(true, mask).flags(), mask);
    }
    out
}

#[test]
fn tile_byte_roundtrip_covers_every_variant() {
    let tiles = [
        Tile::Stone,
        Tile::Corr,
        Tile::Room,
        Tile::Door {
            state: DoorState::Open,
            trapped: false,
        },
        Tile::Door {
            state: DoorState::Closed,
            trapped: true,
        },
        Tile::Door {
            state: DoorState::Locked,
            trapped: false,
        },
        Tile::Door {
            state: DoorState::Broken,
            trapped: true,
        },
        Tile::SecretDoor {
            locked: true,
            trapped: true,
        },
        Tile::SecretDoor {
            locked: false,
            trapped: true,
        },
        Tile::SecretDoor {
            locked: true,
            trapped: false,
        },
        Tile::SecretDoor {
            locked: false,
            trapped: false,
        },
        Tile::Stairs { up: true },
        Tile::Stairs { up: false },
        Tile::BranchStairs {
            branch: BranchId::Sokoban,
            level: 300,
            up: true,
        },
        Tile::BranchStairs {
            branch: BranchId::RogueLevel,
            level: 0,
            up: false,
        },
        Tile::Moat,
        Tile::Pool,
        Tile::Lava,
        Tile::SecretCorr,
        Tile::Water,
        Tile::LavaWall,
        Tile::IronBars,
        Tile::Ladder { up: true },
        Tile::Ladder { up: false },
        Tile::Air,
        Tile::Cloud,
    ];
    let flagged = |i: u8| {
        let on = |b: u8| i & (1 << b) != 0;
        [
            Tile::Fountain {
                looted: on(0),
                warned: on(1),
                blessed: on(2),
            },
            Tile::Throne { looted: on(0) },
            Tile::Sink {
                pudding: on(0),
                dishwasher: on(1),
                ring: on(2),
            },
            Tile::Tree {
                looted: on(0),
                swarm: on(1),
            },
            Tile::Grave {
                disturbed: on(0),
                empty: on(1),
            },
            Tile::Ice { was_moat: on(0) },
        ]
    };
    let walls = WallType::ALL.map(|typ| Tile::Wall { typ });
    let tiles: Vec<Tile> = (tiles.into_iter())
        .chain(walls)
        .chain(altars_and_bridges())
        .chain((0..8).flat_map(flagged))
        .collect();
    for tile in &tiles {
        let cell = encode_tile(tile);
        if let Tile::BranchStairs { .. } = tile {
            // the level and `up` ride the side table
            assert_eq!(cell[0], BRANCH_STAIRS);
        } else {
            assert_eq!(&decode_tile(cell).unwrap(), tile);
        }
    }
}

#[test]
fn every_door_state_round_trips() {
    let states = [
        (DoorState::Open, 0),
        (DoorState::Closed, 1),
        (DoorState::Locked, 2),
        (DoorState::Broken, 3),
        (DoorState::NoDoor, 4),
    ];
    for (state, untrapped) in states {
        for trapped in [false, true] {
            let tile = Tile::Door { state, trapped };
            let cell = encode_tile(&tile);
            assert_eq!(cell, [4, untrapped | (u8::from(trapped) << 4)], "{tile:?}");
            assert_eq!(decode_tile(cell).unwrap(), tile);
        }
    }
    assert!(decode_tile([4, 5]).is_err());
}

#[test]
fn decode_rejects_bad_payloads() {
    assert!(decode_tile([27, 0]).is_err());
    assert!(decode_tile([0xf0, 0]).is_err());
    // BranchStairs without a side-table level.
    assert!(decode_tile([BRANCH_STAIRS, 0]).is_err());
    // an altar's alignment, shrine and sanctum end at bit 3
    assert!(decode_tile([8, 0x10]).is_err());
}

#[test]
fn solid_level_cells_are_two_bytes() {
    let level = DungeonLevel::new_solid(Tile::Room);
    let cells: Vec<u8> = (level.tiles.iter().flatten())
        .flat_map(encode_tile)
        .collect();
    assert_eq!(cells.len(), level.tiles.len() * level.tiles[0].len() * 2);
    assert!(cells.chunks(2).all(|c| c == [3, 0]));
}

#[test]
fn traps_keep_c_order_and_one_to_a_square() {
    let at = |x, y| Coord::new_unchecked(x, y);
    let mut traps = nethacked_types::Traps::default();
    for (c, t) in [(at(5, 5), TrapType::Pit), (at(1, 2), TrapType::Fire)] {
        traps.insert(c, TrapRecord::new(t, c));
    }
    // a new trap heads the list; a square's trap is remade where it stands
    traps.insert(at(5, 5), TrapRecord::new(TrapType::Web, at(5, 5)));
    let order: Vec<_> = traps.values().map(|t| (t.coord, t.trap_type)).collect();
    assert_eq!(
        order,
        [(at(1, 2), TrapType::Fire), (at(5, 5), TrapType::Web)]
    );
}
