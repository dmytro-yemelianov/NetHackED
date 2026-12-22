//! The carried items as JSON for a page: each named as the hero sees it
//! (C `doname`), with the look of its glyph and no kind.

use nethacked_agent::AgentSession;
use serde_json::{json, Value};

/// One object per carried item, in the order of the list (the purse first,
/// with `index: null`): `name` and
/// `display_name` are the engine's name (the same text, in the session's
/// locale), `class` the class every object shows, `glyph` and `color` its
/// look. The blessing appears once the hero knows it, the enchantment only
/// where `doname` prints a number (`InventoryRow`); a weight or a container flag would name a kind that the hero has
/// not identified, so they are not here.
pub(crate) fn inventory_value(session: &AgentSession) -> Vec<Value> {
    let w = session.world();
    let pack = w.invent();
    session
        .inventory_rows()
        .into_iter()
        .filter(|row| !row.heading)
        .filter_map(|row| {
            // The purse (`$`) has no `index` (no item action takes it); it is
            // still a row of the list, with `index: null` and no unpaid cost.
            let (index, unpaid) = match row.index {
                Some(index) => {
                    let id = *pack.get(index)?;
                    let item = w.arena.items.get(id)?;
                    let cost = || w.unpaid_cost(id, nethacked_sim::COST_CONTENTS);
                    (Some(index), item.obj.unpaid.then(cost))
                }
                None => (None, None),
            };
            Some(json!({
                "index": index,
                "letter": row.letter,
                "name": row.text,
                "display_name": row.text,
                "class": row.class,
                "glyph": row.glyph,
                "color": row.color,
                "buc": row.buc,
                "enchantment": row.enchantment,
                "unpaid_cost": unpaid,
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::WasmGameSession;

    #[test]
    fn discovery_rows_carry_their_number() {
        let mut s = WasmGameSession::new(7).unwrap();
        let rows: serde_json::Value = serde_json::from_str(&s.get_discoveries_json(None)).unwrap();
        for r in rows.as_array().unwrap() {
            assert_eq!(r["number"].is_u64(), r["kind"] == "row", "{r}");
        }
    }

    /// GR2-25: the rows come in class order, and the `index` of a row (not its
    /// position) names the object an action acts on.
    #[test]
    fn a_rows_index_names_the_object_the_action_takes() {
        let roles = [
            "wizard",
            "healer",
            "tourist",
            "monk",
            "archaeologist",
            "valkyrie",
        ];
        let letters = |s: &WasmGameSession| -> Vec<(u64, String)> {
            let rows: serde_json::Value = serde_json::from_str(&s.get_inventory_json()).unwrap();
            let rows = rows.as_array().unwrap().clone();
            rows.iter()
                .filter(|r| !r["index"].is_null())
                .map(|r| {
                    (
                        r["index"].as_u64().unwrap(),
                        r["letter"].as_str().unwrap().into(),
                    )
                })
                .collect()
        };
        let (mut misplaced, mut dropped) = (0, 0);
        for role in roles {
            let probe = WasmGameSession::new_with_character(7, role, "human", "T").unwrap();
            let rows = letters(&probe);
            for (pos, (index, letter)) in rows.iter().enumerate() {
                misplaced += usize::from(pos as u64 != *index);
                let mut s = WasmGameSession::new_with_character(7, role, "human", "T").unwrap();
                s.step("drop", Some(index.to_string()), None, None);
                // worn armor is refused; nothing but this row's object may go
                let left: Vec<String> = letters(&s).into_iter().map(|r| r.1).collect();
                for (_, other) in rows.iter().filter(|(_, l)| l != letter) {
                    assert!(
                        left.contains(other),
                        "{role}: dropping row {pos} ({letter}) took {other}"
                    );
                }
                dropped += usize::from(!left.contains(letter));
            }
        }
        assert!(dropped > 20, "{dropped} objects dropped");
        assert!(misplaced > 10, "{misplaced} rows out of pack order");
    }

    /// GR2-27: the number is there only where `doname` prints it: never for
    /// a bag, a flute, a horn or an unidentified ring.
    #[test]
    fn enchantment_follows_what_doname_prints() {
        let s = WasmGameSession::new_with_character(7, "valkyrie", "human", "T").unwrap();
        let rows: serde_json::Value = serde_json::from_str(&s.get_inventory_json()).unwrap();
        for r in rows.as_array().unwrap() {
            let (name, number) = (r["name"].as_str().unwrap(), &r["enchantment"]);
            assert_eq!(
                !number.is_null(),
                name.contains(['+', '-']),
                "{name}: {number}"
            );
        }
    }

    /// The purse is a row of the list: `$`, no `index`, no unpaid cost.
    #[test]
    fn the_purse_reaches_the_page_without_an_index() {
        let s = WasmGameSession::new_with_character(7, "tourist", "human", "T").unwrap();
        let rows: serde_json::Value = serde_json::from_str(&s.get_inventory_json()).unwrap();
        let purse = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["letter"] == "$")
            .expect("a tourist carries gold");
        assert!(purse["index"].is_null(), "{purse}");
        assert!(purse["unpaid_cost"].is_null(), "{purse}");
        assert!(purse["name"].as_str().unwrap().contains("gold"), "{purse}");
    }

    #[test]
    fn call_floor_takes_a_whole_position_or_none() {
        let mut s = WasmGameSession::new(7).unwrap();
        let half = s.step("call_floor", Some("rock".into()), Some(3), None);
        assert!(half.contains("\"error\""), "{half}");
        let off = s.step("call_floor", Some("rock".into()), Some(500), Some(500));
        assert!(off.contains("off the map"), "{off}");
    }
}
