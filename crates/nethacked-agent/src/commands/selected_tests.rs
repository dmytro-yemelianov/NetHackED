//! `zap_selected` and `cancel_zap_selection`.

use super::*;
use nethacked_sim::{ActionAst, Coord, Direction};
use nethacked_types::SlotId;

#[test]
fn selected_parser_bounds_defaults_tokens_and_legacy_compatibility() {
    use serde_json::json;
    let request = json!({"action":"zap_selected", "index":4294967295u32});
    let args = action_args_from_json(&request, None).unwrap();
    assert_eq!(
        parse_action("zap_selected", &args).unwrap(),
        ActionAst::ZapSelectedWand {
            item_index: u32::MAX,
            expected_item: None,
            dir: Direction::East,
            energy: 6,
        }
    );
    for index in [
        json!(null),
        json!("0"),
        json!(-1),
        json!(1.5),
        json!(true),
        json!([]),
        json!({}),
        json!(4294967296u64),
    ] {
        let request = json!({"action":"zap_selected", "index": index});
        let expected = if index.is_null() {
            "zap_selected requires index"
        } else if index == json!(4294967296u64) {
            "zap_selected index exceeds u32 range"
        } else {
            "'index' must be a non-negative integer"
        };
        assert_eq!(action_args_from_json(&request, None).unwrap_err(), expected);
    }
    assert_eq!(
        action_args_from_json(&json!({"action":"zap_selected"}), None).unwrap_err(),
        "zap_selected requires index"
    );
    assert_eq!(
        parse_action("zap_selected", &ActionArgs::default()).unwrap_err(),
        "zap_selected requires index"
    );
}

#[test]
fn selected_parser_reads_item_tokens_and_keeps_the_legacy_zap() {
    use serde_json::json;
    let token = json!({"idx": 4, "version": 3});
    let args = action_args_from_json(
        &json!({"action":"zap_selected", "index":0, "expected_item":token, "direction":"south"}),
        None,
    )
    .unwrap();
    let expected_item: SlotId = serde_json::from_value(token).unwrap();
    assert_eq!(
        parse_action("zap_selected", &args).unwrap(),
        ActionAst::ZapSelectedWand {
            item_index: 0,
            expected_item: Some(expected_item),
            dir: Direction::South,
            energy: ZAP_ENERGY,
        }
    );
    for token in [
        json!(4),
        json!("4"),
        json!({}),
        json!({"idx":4294967296u64,"version":3}),
        json!({"idx":4,"version":4294967296u64}),
        json!({"idx":-1,"version":3}),
        json!({"idx":1.5,"version":3}),
        json!({"idx":4,"version":2}),
    ] {
        assert_eq!(
            action_args_from_json(
                &json!({"action":"zap_selected","index":0,"expected_item":token}),
                None
            )
            .unwrap_err(),
            "'expected_item' must be an item token"
        );
    }
    let null = action_args_from_json(
        &json!({"action":"zap_selected","index":0,"expected_item":null}),
        None,
    )
    .unwrap();
    assert_eq!(null.expected_item, None);
    let bad_dir = action_args_from_json(
        &json!({"action":"zap_selected","index":0,"direction":"up"}),
        None,
    )
    .unwrap();
    assert_eq!(
        parse_action("zap_selected", &bad_dir).unwrap_err(),
        "invalid direction 'up'"
    );
    let legacy = action_args_from_json(
        &json!({"action":"zap","index":99,"expected_item":"malformed"}),
        None,
    )
    .unwrap();
    assert_eq!(
        parse_action("zap", &legacy).unwrap(),
        ActionAst::ZapWand {
            dir: Direction::East,
            energy: 6
        }
    );
}

#[test]
fn explicit_cancel_rejects_all_nonnull_args_and_keeps_context_only() {
    use serde_json::json;
    let player = Coord::new(10, 10);
    let request = json!({"action":"cancel_zap_selection", "index":null,"expected_item":null,"direction":null,"text":null});
    let args = action_args_from_json(&request, player).unwrap();
    assert_eq!(args.player, player);
    assert_eq!(
        parse_action("cancel_zap_selection", &args).unwrap(),
        ActionAst::CancelZapSelection
    );
    for key in [
        "index",
        "expected_item",
        "direction",
        "target",
        "x",
        "y",
        "target_x",
        "target_y",
        "text",
    ] {
        let mut request = json!({"action":"cancel_zap_selection"});
        request[key] = json!(0);
        assert_eq!(
            action_args_from_json(&request, player).unwrap_err(),
            "cancel_zap_selection takes no arguments"
        );
    }
    for args in [
        ActionArgs {
            index: Some(0),
            ..Default::default()
        },
        ActionArgs {
            direction: Some("east".into()),
            ..Default::default()
        },
        ActionArgs {
            target: Some((1, 1)),
            ..Default::default()
        },
        ActionArgs {
            text: Some("".into()),
            ..Default::default()
        },
        ActionArgs {
            expected_item: Some(serde_json::from_value(json!({"idx":4,"version":3})).unwrap()),
            ..Default::default()
        },
    ] {
        assert_eq!(
            parse_action("cancel_zap_selection", &args).unwrap_err(),
            "cancel_zap_selection takes no arguments"
        );
    }
}
