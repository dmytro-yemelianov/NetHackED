//! GR2-27: a row's `enchantment` is present only where C's `doname` prints a
//! number, so it never tells apart two types that share a look (a sack and a
//! bag of tricks, a wooden and a magic flute, two rings).
//!
//! C reference: `mkobj.c unknow_object` (`known = !oc_uses_known`),
//! `objnam.c doname_base` (the `%+d` and the charges).

use std::collections::BTreeMap;

use nethacked_agent::{AgentSession, InventoryRow};
use nethacked_arena::ItemLocation;
use nethacked_data::ObjIdx;
use nethacked_sim::SimulationWorld;
use nethacked_types::Buc;

/// The row of one carried object of `idx`, born as `mksobj` births it: known
/// only when its type does not use the flag, its look seen.
fn carried_row(idx: ObjIdx) -> Option<(String, String, InventoryRow)> {
    let t = SimulationWorld::new_with_seed(7).type_view(idx);
    let (descr, class) = (t.descr?, t.class);
    if t.name_known || t.actual.as_deref() == Some(descr.as_str()) {
        return None;
    }
    let mut w = SimulationWorld::new_with_seed(7);
    let me = ItemLocation::CarriedBy(w.player_id);
    let mut item = w
        .ruleset
        .create_item_record_by_id(idx.kind()?, me, Buc::Uncursed)?;
    (item.obj.known, item.obj.dknown, item.obj.bknown) = (!t.uses_known, true, false);
    w.arena.spawn_item(item);
    let s = AgentSession::new_with_world(w).unwrap();
    let row = s.inventory_rows().into_iter().rfind(|r| !r.heading)?;
    Some((format!("{class:?}"), descr, row))
}

#[test]
fn types_with_one_look_show_the_same_fields() {
    let mut groups: BTreeMap<(String, String), Vec<(ObjIdx, InventoryRow)>> = BTreeMap::new();
    for idx in ObjIdx::all() {
        if let Some((class, descr, row)) = carried_row(idx) {
            groups.entry((class, descr)).or_default().push((idx, row));
        }
    }
    let mut wrong = Vec::new();
    let mut shared = 0;
    for ((class, descr), rows) in &groups {
        shared += usize::from(rows.len() > 1);
        let first = &rows[0].1;
        for (idx, r) in &rows[1..] {
            let same = (r.enchantment.is_some(), &r.buc, &r.class, &r.glyph, r.color)
                == (
                    first.enchantment.is_some(),
                    &first.buc,
                    &first.class,
                    &first.glyph,
                    first.color,
                );
            if !same {
                wrong.push(format!("{class} {descr}: {idx:?} {r:?} vs {first:?}"));
            }
        }
    }
    assert!(shared > 10, "{shared} looks shared by several types");
    assert!(
        wrong.is_empty(),
        "{} differ, first: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(3)]
    );
}
