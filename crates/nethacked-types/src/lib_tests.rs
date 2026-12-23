use super::*;

/// `DoorState::NoDoor` (C `D_NODOOR`, rm.h:233) is an empty doorway:
/// passable and transparent exactly like a broken door.
#[test]
fn no_door_is_passable_and_transparent() {
    let t = Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    };
    assert!(t.is_passable());
    assert!(t.is_transparent());
    let b = Tile::Door {
        state: DoorState::Broken,
        trapped: false,
    };
    assert_eq!(t.is_passable(), b.is_passable());
    assert_eq!(t.is_transparent(), b.is_transparent());
}

/// `Tile::has_intact_door` is true only for doors that still have a door
/// (C `IS_DOOR && !doorless_door`, hack.c:4063).
#[test]
fn has_intact_door_table() {
    let door = |state| Tile::Door {
        state,
        trapped: false,
    };
    assert!(door(DoorState::Open).has_intact_door());
    assert!(door(DoorState::Closed).has_intact_door());
    assert!(door(DoorState::Locked).has_intact_door());
    assert!(!door(DoorState::Broken).has_intact_door());
    assert!(!door(DoorState::NoDoor).has_intact_door());
    assert!(!Tile::SecretDoor {
        locked: false,
        trapped: false
    }
    .has_intact_door());
    assert!(!Tile::Room.has_intact_door());
    assert!(!Tile::Corr.has_intact_door());
    assert!(!Tile::Wall { horizontal: true }.has_intact_door());
}

/// Every `DoorState` survives a JSON round trip, and the pre-NoDoor
/// spelling `"Broken"` of old saves still deserializes.
#[test]
fn door_state_serde_round_trip_including_no_door() {
    for s in [
        DoorState::Open,
        DoorState::Closed,
        DoorState::Locked,
        DoorState::Broken,
        DoorState::NoDoor,
    ] {
        let json = serde_json::to_string(&s).unwrap();
        let back: DoorState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }
    assert_eq!(
        serde_json::to_string(&DoorState::NoDoor).unwrap(),
        "\"NoDoor\""
    );
    let old: DoorState = serde_json::from_str("\"Broken\"").unwrap();
    assert_eq!(old, DoorState::Broken);
    let tile: Tile =
        serde_json::from_str(r#"{"Door":{"state":"Broken","trapped":false}}"#).unwrap();
    assert!(tile.is_passable());
}

/// `MonsterAbility::Breath` lost its dead `range`/`damage_dice` fields;
/// an older save that still has them loads (unknown fields are ignored).
#[test]
fn old_breath_ability_with_range_and_dice_still_loads() {
    let old = r#"{"Breath":{"breath":"Fire","range":8,"damage_dice":[6,6]}}"#;
    let ab: MonsterAbility = serde_json::from_str(old).expect("old save loads");
    assert_eq!(
        ab,
        MonsterAbility::Breath {
            breath: BreathType::Fire
        }
    );
    let round: MonsterAbility = serde_json::from_str(&serde_json::to_string(&ab).unwrap()).unwrap();
    assert_eq!(round, ab);
}

#[test]
fn test_coord_bounds_and_distance() {
    let c1 = Coord::new(10, 10).unwrap();
    let c2 = Coord::new(12, 10).unwrap();
    assert_eq!(c1.chebyshev_distance(c2), 2);
    assert_eq!(c1.manhattan_distance(c2), 2);
    assert!(!c1.is_adjacent(c2));

    let c_adj = Coord::new(11, 11).unwrap();
    assert!(c1.is_adjacent(c_adj));
    assert_eq!(c1.chebyshev_distance(c_adj), 1);
    assert_eq!(c1.manhattan_distance(c_adj), 2);
}

#[test]
fn test_coord_stepping() {
    let origin = Coord::new(0, 0).unwrap();
    assert_eq!(origin.step(Direction::North), None);
    assert_eq!(origin.step(Direction::West), None);
    assert_eq!(origin.step(Direction::East), Coord::new(1, 0));
    assert_eq!(origin.step(Direction::South), Coord::new(0, 1));
    assert_eq!(origin.step(Direction::SouthEast), Coord::new(1, 1));
}

#[test]
fn test_item_class_symbols() {
    assert_eq!(ItemClass::Weapon.symbol(), ')');
    assert_eq!(ItemClass::Potion.symbol(), '!');
    assert_eq!(ItemClass::Wand.symbol(), '/');
    assert_eq!(ItemClass::Coin.symbol(), '$');
}

#[test]
fn coord_deserialize_rejects_out_of_bounds() {
    let ok: Coord = serde_json::from_str(r#"{"x":79,"y":20}"#).unwrap();
    assert_eq!(ok, Coord::new(79, 20).unwrap());
    assert!(serde_json::from_str::<Coord>(r#"{"x":80,"y":0}"#).is_err());
    assert!(serde_json::from_str::<Coord>(r#"{"x":0,"y":21}"#).is_err());
    assert!(serde_json::from_str::<Coord>(r#"{"x":1000,"y":5}"#).is_err());
    let json = serde_json::to_string(&Coord::new(3, 4).unwrap()).unwrap();
    assert_eq!(json, r#"{"x":3,"y":4}"#);
}

// C: dat/dungeon.lua, the order of the dungeons
#[test]
fn each_branch_has_its_c_number() {
    use crate::BranchId::{self, *};
    let c = [
        (DungeonsOfDoom, 0),
        (Gehennom, 1),
        (GnomishMines, 2),
        (Quest, 3),
        (Sokoban, 4),
        (FortLudios, 5),
        (VladsTower, 6),
        (ElementalPlanes, 7),
        (Tutorial, 8),
        (RogueLevel, 9),
        (WizardsTower, 10),
    ];
    for (i, (branch, dnum)) in c.into_iter().enumerate() {
        assert_eq!((branch as usize, BranchId::ALL[i]), (dnum, branch));
    }
}
