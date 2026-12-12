//! The carried items as JSON for a page: each named as the hero sees it
//! (C `doname`), with the look of its glyph and no kind.

use nethacked_agent::AgentSession;
use serde_json::{json, Value};

/// One object per carried item, in the order of the pack: `name` and
/// `display_name` are the engine's name (the same text, in the session's
/// locale), `class` the class every object shows, `glyph` and `color` its
/// look. The blessing and the enchantment appear only once the hero knows
/// them; a weight or a container flag would name a kind that the hero has
/// not identified, so they are not here.
pub(crate) fn inventory_value(session: &AgentSession) -> Vec<Value> {
    let w = session.world();
    let pack = w.invent();
    session
        .inventory_rows()
        .into_iter()
        .filter_map(|row| {
            let index = row.index?;
            let id = *pack.get(index)?;
            let it = w.arena.items.get(id)?;
            Some(json!({
                "index": index,
                "letter": row.letter,
                "name": row.text,
                "display_name": row.text,
                "class": format!("{:?}", it.class),
                "glyph": row.glyph,
                "color": row.color,
                "buc": it.obj.bknown.then(|| format!("{:?}", it.buc)),
                "enchantment": it.obj.known.then_some(it.enchantment),
                "unpaid_cost": w.get_unpaid_cost(id),
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::WasmGameSession;

    #[test]
    fn discovery_rows_carry_their_obj_idx() {
        let mut s = WasmGameSession::new(7).unwrap();
        let rows: serde_json::Value = serde_json::from_str(&s.get_discoveries_json(None)).unwrap();
        for r in rows.as_array().unwrap() {
            assert_eq!(r["idx"].is_u64(), r["kind"] == "row", "{r}");
        }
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
