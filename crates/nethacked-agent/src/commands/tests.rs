use super::*;
use nethacked_sim::{ActionAst, Coord, Direction};

#[test]
fn action_args_from_json_validates_types() {
    use serde_json::json;
    let ok = action_args_from_json(&json!({"index": 3, "direction": "north"}), None).unwrap();
    assert_eq!(ok.index, Some(3));
    assert_eq!(ok.direction.as_deref(), Some("north"));
    assert!(action_args_from_json(&json!({"index": "3"}), None).is_err());
    assert!(action_args_from_json(&json!({"direction": 5}), None).is_err());
    assert!(action_args_from_json(&json!({"text": 5}), None).is_err());
    let t = action_args_from_json(&json!({"x": 4, "y": 7}), None).unwrap();
    assert_eq!(t.target, Some((4, 7)));
    let t = action_args_from_json(&json!({"target_x": 1, "target_y": 2}), None).unwrap();
    assert_eq!(t.target, Some((1, 2)));
    assert_eq!(
        action_args_from_json(&json!({"x": 1}), None)
            .unwrap()
            .target,
        None
    );
}

#[test]
fn target_pair_selection_and_mixing() {
    use serde_json::json;
    // Malformed target_x is ignored when x/y are used.
    let t = action_args_from_json(&json!({"x": 1, "y": 2, "target_x": "bad"}), None).unwrap();
    assert_eq!(t.target, Some((1, 2)));
    // x/y wins over a well-formed target pair too.
    let t = action_args_from_json(&json!({"x": 1, "y": 2, "target_x": 8, "target_y": 9}), None)
        .unwrap();
    assert_eq!(t.target, Some((1, 2)));
    // Mixing x with target_y is an error.
    assert!(action_args_from_json(&json!({"x": 1, "target_y": 2}), None).is_err());
    assert!(action_args_from_json(&json!({"target_x": 1, "y": 2}), None).is_err());
    // Malformed x/y still errors.
    assert!(action_args_from_json(&json!({"x": "a", "y": 2}), None).is_err());
}

#[test]
fn every_mcp_step_action_parses() {
    let p = ActionArgs {
        player: Coord::new(10, 10),
        direction: Some("north".into()),
        index: Some(0),
        expected_item: None,
        target: Some((10, 9)),
        text: Some("x".into()),
    };
    for n in crate::mcp::STEP_ACTIONS {
        assert!(
            parse_action(n, &p).is_ok(),
            "STEP_ACTIONS entry {n} rejected"
        );
    }
    for n in crate::mcp::TOOL_STEP_ACTIONS {
        assert!(
            parse_action(n, &p).is_ok(),
            "TOOL_STEP_ACTIONS entry {n} rejected"
        );
    }
}

fn a() -> ActionArgs {
    ActionArgs::default()
}
fn with_dir(d: &str) -> ActionArgs {
    ActionArgs {
        direction: Some(d.into()),
        ..a()
    }
}
fn with_idx(i: usize) -> ActionArgs {
    ActionArgs {
        index: Some(i),
        ..a()
    }
}
fn at(x: usize, y: usize) -> ActionArgs {
    ActionArgs {
        player: Coord::new(x, y),
        ..a()
    }
}

#[test]
fn moves_in_all_spellings() {
    assert_eq!(
        parse_action("move_north", &a()).unwrap(),
        ActionAst::Move(Direction::North)
    );
    assert_eq!(
        parse_action("Move_NorthEast", &a()).unwrap(),
        ActionAst::Move(Direction::NorthEast)
    );
    assert_eq!(
        parse_action("move", &with_dir("sw"))
            .unwrap_err()
            .contains("direction"),
        true
    );
    assert_eq!(
        parse_action("move", &with_dir("southwest")).unwrap(),
        ActionAst::Move(Direction::SouthWest)
    );
    assert_eq!(
        parse_action("north", &a()).unwrap(),
        ActionAst::Move(Direction::North)
    );
    assert_eq!(
        parse_action("k", &a()).unwrap(),
        ActionAst::Move(Direction::North)
    );
    assert!(parse_action("move", &a()).is_err());
}

#[test]
fn indexed_actions_default_to_zero() {
    assert_eq!(
        parse_action("drop", &with_idx(3)).unwrap(),
        ActionAst::Drop(3)
    );
    assert_eq!(parse_action("eat", &a()).unwrap(), ActionAst::Eat(0));
    // without an item `quaff` is the fountain or the sink underfoot
    assert_eq!(parse_action("quaff", &a()).unwrap(), ActionAst::Quaff(None));
    for (n, v) in [
        ("wield", ActionAst::Wield(2)),
        ("read", ActionAst::Read(2)),
        ("eat", ActionAst::Eat(2)),
        ("sacrifice", ActionAst::Sacrifice(2)),
        ("apply", ActionAst::Apply(2)),
        ("light", ActionAst::Apply(2)),
        ("rub", ActionAst::Rub(2)),
    ] {
        assert_eq!(parse_action(n, &with_idx(2)).unwrap(), v, "{n}");
    }
}

#[test]
fn directional_actions() {
    assert_eq!(
        parse_action("cast", &with_dir("west")).unwrap(),
        ActionAst::Cast {
            spell_index: 0,
            dir: Direction::West
        }
    );
    assert_eq!(
        parse_action("cast", &a()).unwrap(),
        ActionAst::Cast {
            spell_index: 0,
            dir: Direction::East
        }
    );
    assert_eq!(
        parse_action("zap", &with_dir("n")).unwrap(),
        ActionAst::ZapWand {
            dir: Direction::SouthEast,
            energy: ZAP_ENERGY
        }
    );
    assert_eq!(
        parse_action("fire", &with_dir("north")).unwrap(),
        ActionAst::Fire(Direction::North)
    );
    assert!(parse_action("fire", &a()).is_err());
    assert!(parse_action("cast", &with_dir("up")).is_err());
}

#[test]
fn targeted_actions() {
    let p = at(10, 10);
    assert_eq!(
        parse_action("kick_east", &p).unwrap(),
        ActionAst::Kick(Coord::new(11, 10).unwrap())
    );
    assert_eq!(
        parse_action(
            "kick",
            &ActionArgs {
                direction: Some("north".into()),
                ..p.clone()
            }
        )
        .unwrap(),
        ActionAst::Kick(Coord::new(10, 9).unwrap())
    );
    assert_eq!(
        parse_action(
            "open_door",
            &ActionArgs {
                target: Some((3, 4)),
                ..a()
            }
        )
        .unwrap(),
        ActionAst::OpenDoor(Coord::new(3, 4).unwrap())
    );
    assert_eq!(
        parse_action(
            "close_door",
            &ActionArgs {
                direction: Some("w".into()),
                ..p.clone()
            }
        )
        .unwrap_err()
        .contains("direction"),
        true
    );
    assert_eq!(
        parse_action(
            "untrap",
            &ActionArgs {
                direction: Some("west".into()),
                ..p.clone()
            }
        )
        .unwrap(),
        ActionAst::Untrap(Coord::new(9, 10).unwrap())
    );
    assert!(parse_action("kick_east", &at(79, 0)).is_err());
    assert!(parse_action(
        "open_door",
        &ActionArgs {
            target: Some((500, 4)),
            ..a()
        }
    )
    .is_err());
    assert!(
        parse_action("kick_east", &a()).is_err(),
        "needs player position"
    );
}

#[test]
fn text_actions() {
    assert_eq!(
        parse_action(
            "wish",
            &ActionArgs {
                text: Some("long sword".into()),
                ..a()
            }
        )
        .unwrap(),
        ActionAst::Wish("long sword".into())
    );
    assert!(parse_action("wish", &a()).is_err());
    let ok = "ж".repeat(MAX_WISH_LEN);
    assert!(parse_action(
        "wish",
        &ActionArgs {
            text: Some(ok),
            ..a()
        }
    )
    .is_ok());
    let long = "ж".repeat(MAX_WISH_LEN + 1);
    assert!(parse_action(
        "wish",
        &ActionArgs {
            text: Some(long),
            ..a()
        }
    )
    .is_err());
    assert!(
        matches!(parse_action("engrave", &a()).unwrap(), ActionAst::Engrave { ref text, .. } if text == "Elbereth")
    );
    assert!(matches!(
        parse_action(
            "dip",
            &ActionArgs {
                text: Some("2:here".into()),
                ..a()
            }
        )
        .unwrap(),
        ActionAst::Dip {
            item_index: Some(2),
            potion: None
        }
    ));
}

#[test]
fn simple_and_unknown() {
    for (n, v) in [
        ("pickup", ActionAst::PickUp),
        ("search", ActionAst::Search),
        ("pay", ActionAst::Pay),
        ("pray", ActionAst::Pray),
        ("ascend", ActionAst::Ascend),
        ("descend", ActionAst::Descend),
        ("wait", ActionAst::Wait),
    ] {
        assert_eq!(parse_action(n, &a()).unwrap(), v);
    }
    assert!(parse_action("dance", &a()).is_err());
    assert!(parse_action("", &a()).is_err());
}

#[test]
fn every_legacy_name_still_parses() {
    // Names accepted by MCP STEP_ACTIONS, JSON-RPC nethacked.step, bin/jsonrpc.rs, GraphQL stepAction, WASM step
    let p = at(10, 10);
    let legacy = [
        "move_north",
        "move_east",
        "move_south",
        "move_west",
        "move_northeast",
        "move_northwest",
        "move_southeast",
        "move_southwest",
        "wait",
        "pickup",
        "pay",
        "pray",
        "sacrifice",
        "eat",
        "cast",
        "ascend",
        "descend",
        "kick_north",
        "kick_east",
        "kick_south",
        "kick_west",
        "north",
        "east",
        "south",
        "west",
        "k",
        "l",
        "j",
        "h",
        "drop",
        "wield",
        "quaff",
        "read",
        "rub",
        "engrave",
        "apply",
        "light",
    ];
    for n in legacy {
        assert!(parse_action(n, &p).is_ok(), "legacy name {n} rejected");
    }
    assert!(parse_action(
        "move",
        &ActionArgs {
            direction: Some("north".into()),
            ..p.clone()
        }
    )
    .is_ok());
    assert!(parse_action(
        "open_door",
        &ActionArgs {
            target: Some((10, 9)),
            ..p.clone()
        }
    )
    .is_ok());
    assert!(parse_action("zap", &p).is_ok());
    assert!(parse_action(
        "wish",
        &ActionArgs {
            text: Some("x".into()),
            ..p
        }
    )
    .is_ok());
}

#[test]
fn character_parsing() {
    let c = parse_character(1, None, None, None, None, None).unwrap();
    assert_eq!(c.name, "Hero");
    let c = parse_character(
        1,
        Some("Ann"),
        Some("WIZARD"),
        Some("elf"),
        Some("male"),
        Some("chaotic"),
    )
    .unwrap();
    assert_eq!(c.role, nethacked_data::RoleId::Wizard);
    assert_eq!(c.race, nethacked_data::RaceId::Elf);
    assert_eq!(c.gender, nethacked_data::Gender::Male);
    assert_eq!(c.alignment, nethacked_types::Alignment::Chaotic);
    assert!(parse_character(1, None, Some("convict"), None, None, None)
        .unwrap_err()
        .contains("convict"));
    assert!(parse_character(1, None, None, Some("hobbit"), None, None).is_err());
    assert!(parse_character(1, None, None, None, Some("other"), None).is_err());
    assert!(parse_character(1, None, None, None, None, Some("evil")).is_err());
}

/// What C refuses is refused; `random` draws what fits; an open field keeps the default.
// C: role.c ok_role, ok_race, ok_gend, ok_align
#[test]
fn a_character_c_refuses_is_refused_and_random_fits() {
    let p = |role, race, gender, align| parse_character(3, None, role, race, gender, align);
    assert!(p(Some("knight"), Some("dwarf"), None, None).is_err());
    assert!(p(Some("valkyrie"), None, Some("male"), None).is_err());
    assert!(p(Some("monk"), None, None, Some("evil")).is_err());
    let knight = p(Some("knight"), None, None, None).unwrap();
    assert_eq!(knight.race, nethacked_data::RaceId::Human);
    assert_eq!(knight.alignment, nethacked_types::Alignment::Lawful);
    let orc = p(Some("barbarian"), Some("orc"), None, None).unwrap();
    assert_eq!(orc.alignment, nethacked_types::Alignment::Chaotic);
    let mut roles = std::collections::HashSet::new();
    for seed in 0..40 {
        let c = parse_character(seed, None, Some("random"), None, None, None).unwrap();
        let (race, gend, align) = (c.race, c.gender, c.alignment);
        assert!(nethacked_data::choice_ok::validrace(c.role, race));
        assert!(nethacked_data::choice_ok::validgend(c.role, race, gend));
        assert!(nethacked_data::choice_ok::validalign(c.role, race, align));
        roles.insert(format!("{:?}", c.role));
    }
    assert!(roles.len() > 5, "{roles:?}");
}

/// Every role and race of the ruleset is named by its own name.
#[test]
fn every_role_and_race_name_is_known() {
    let rs = nethacked_data::ruleset::Ruleset::vanilla();
    for role in &rs.roles {
        let c = parse_character(1, None, Some(&role.name), None, None, None).unwrap();
        assert_eq!(c.role, role.id);
    }
    for race in &rs.races {
        let c = parse_character(1, None, Some("random"), Some(&race.name), None, None).unwrap();
        assert_eq!(c.race, race.id);
    }
}
