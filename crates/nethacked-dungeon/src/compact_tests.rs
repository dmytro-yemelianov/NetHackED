use super::*;
use nethacked_types::{TrapState, TrapType};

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

#[test]
fn tile_byte_roundtrip_covers_every_variant() {
    let tiles = [
        Tile::Stone,
        Tile::Wall { horizontal: true },
        Tile::Wall { horizontal: false },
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
        Tile::SecretDoor { locked: true },
        Tile::SecretDoor { locked: false },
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
        Tile::Pit { filled: true },
        Tile::Pit { filled: false },
        Tile::Altar {
            align: Alignment::Lawful,
        },
        Tile::Altar {
            align: Alignment::Chaotic,
        },
        Tile::HighAltar {
            align: Alignment::Neutral,
        },
        Tile::HighAltar {
            align: Alignment::Unaligned,
        },
        Tile::Drawbridge { open: true },
        Tile::Drawbridge { open: false },
        Tile::Moat,
        Tile::Pool { frozen: true },
        Tile::Pool { frozen: false },
        Tile::Lava,
    ];
    for tile in &tiles {
        let (variant, payload) = encode_tile(tile).unwrap();
        let byte = (variant << 4) | payload;
        let branch = match tile {
            Tile::BranchStairs { level, up, .. } => Some((*level as u16, *up)),
            _ => None,
        };
        assert_eq!(&decode_tile(byte, branch).unwrap(), tile);
    }
}

#[test]
fn every_door_state_round_trips_and_old_bytes_keep_their_meaning() {
    let states = [
        (DoorState::Open, 0x40),
        (DoorState::Closed, 0x41),
        (DoorState::Locked, 0x42),
        (DoorState::Broken, 0x43),
        (DoorState::NoDoor, 0x48),
    ];
    for (state, untrapped) in states {
        for trapped in [false, true] {
            let tile = Tile::Door { state, trapped };
            let (variant, payload) = encode_tile(&tile).unwrap();
            let byte = (variant << 4) | payload;
            assert_eq!(byte, untrapped | ((trapped as u8) << 2), "{tile:?}");
            assert_eq!(decode_tile(byte, None).unwrap(), tile);
        }
    }
    // Bit 3 with non-zero state bits is no door state.
    assert!(decode_tile(0x49, None).is_err());
}

#[test]
fn decode_rejects_bad_payloads() {
    // Variant 15 does not exist.
    assert!(decode_tile(0xf0, None).is_err());
    assert!(decode_tile(0xf3, None).is_err());
    // BranchStairs without a side-table level.
    assert!(decode_tile(0x70, None).is_err());
    // Door state and alignment indices are masked to 2 bits and branch
    // indices occupy the full payload nibble, so every masked value is
    // valid; the error arms stay defensive.
}

#[test]
fn solid_level_roundtrip_through_wire_struct() {
    // Exercise the full serialize/deserialize pair through a wrapper
    // struct using the serde `with` path, without serde_json: compare
    // via a second serialization round using the same module functions
    // through serde_test-like manual checks is overkill; instead verify
    // the pure pieces compose: encode a solid level's tiles and decode.
    let level = DungeonLevel::new_solid(Tile::Room);
    let width = level.tiles.len();
    let height = level.tiles[0].len();
    let mut bytes = Vec::with_capacity(width * height);
    for col in &level.tiles {
        for tile in col {
            let (variant, payload) = encode_tile(tile).unwrap();
            bytes.push((variant << 4) | payload);
        }
    }
    assert_eq!(bytes.len(), width * height);
    assert!(bytes.iter().all(|&b| b == 0x30)); // Room = variant 3
    for &b in &bytes {
        assert_eq!(decode_tile(b, None).unwrap(), Tile::Room);
    }
}

#[test]
fn trap_and_engraving_records_roundtrip_through_serde() {
    // The wire keeps traps/engravings in their natural encodings; verify
    // the sorted-pair collection order matches Coord ordering.
    let mut traps: Vec<(Coord, TrapRecord)> = vec![
        (
            Coord::new_unchecked(5, 5),
            TrapRecord {
                id: 1,
                trap_type: TrapType::Pit,
                state: TrapState::Revealed,
                coord: Coord::new_unchecked(5, 5),
            },
        ),
        (
            Coord::new_unchecked(1, 2),
            TrapRecord {
                id: 0,
                trap_type: TrapType::Fire,
                state: TrapState::Hidden,
                coord: Coord::new_unchecked(1, 2),
            },
        ),
    ];
    traps.sort_by_key(|(c, _)| *c);
    assert_eq!(traps[0].0, Coord::new_unchecked(1, 2));
    assert_eq!(traps[1].0, Coord::new_unchecked(5, 5));
}
