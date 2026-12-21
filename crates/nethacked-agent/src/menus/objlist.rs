//! The menu of objects (C `pickup.c query_objlist`).

// Every error is an Ask or a Refused reply, never the large Done.
#![allow(clippy::result_large_err)]

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_i18n::Messages;
use nethacked_sim::{SimulationWorld, SortLoot};
use nethacked_types::ItemClass;

use super::{auto_line, heading, line, MenuAsk, Obj, Row};
use crate::command::Reply;
use crate::getobj::Answers;

/// How an object menu lists and picks (C's `qflags` of `query_objlist`, with
/// `INVORDER_SORT`, which every caller passes).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ObjlistFlags {
    /// `AUTOSELECT_SINGLE`: one object is picked without asking.
    pub autoselect_single: bool,
    /// `USE_INVLET`: the rows have the letters of the pack, and go by them.
    pub use_invlet: bool,
    /// `INCLUDE_VENOM`.
    pub venom: bool,
    /// `FEEL_COCKATRICE`.
    pub feel_cockatrice: bool,
    /// C `gt.this_title`: a line above the first heading.
    pub this_title: Option<&'static str>,
}

/// What came of an object menu.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Objlist {
    /// Nothing may be picked, and nothing was asked.
    Nothing,
    /// The picks and how many of each. Empty: the menu was closed.
    Picked(Vec<(Obj, u32)>),
    /// A blind hero would feel a cockatrice corpse: C drops the menu and
    /// looks at what is here.
    Cockatrice,
}

/// Asks which of the objects `objs` that `allow` lets through the hero means.
/// They stand under the headings of their classes, by letter or as `sortloot`
/// has them; one worn by the engulfer the hero is inside is not picked
/// alone. Not modelled: what `doname_with_price` adds on a shop's floor
/// (M5c).
// C: pickup.c query_objlist
pub(crate) fn query_objlist(
    w: &mut SimulationWorld,
    objs: &[Obj],
    flags: ObjlistFlags,
    ask: MenuAsk,
    allow: &dyn Fn(&SimulationWorld, Obj) -> bool,
    answers: &mut Answers,
) -> Result<Objlist, Reply> {
    let allowed: Vec<Obj> = objs.iter().copied().filter(|obj| allow(w, *obj)).collect();
    let worn_inside = objs.first().and_then(|o| o.item()).is_some_and(|id| {
        let item = &w.arena.items[id];
        let carrier = match item.location {
            ItemLocation::CarriedBy(mon) => Some(mon),
            _ => None,
        };
        carrier.is_some_and(|mon| w.engulfing_u(mon)) && item.obj.owornmask != 0
    });
    match allowed.as_slice() {
        [] => return Ok(Objlist::Nothing),
        [one] if flags.autoselect_single && !worn_inside => {
            return Ok(Objlist::Picked(vec![(*one, one.quan(w))]));
        }
        _ => {}
    }
    // also a corpse that `allow` does not let through
    let mut items = objs.iter().filter_map(|obj| obj.item());
    if flags.feel_cockatrice && items.any(|id| w.will_feel_cockatrice(id, false)) {
        return Ok(Objlist::Cockatrice);
    }
    let rows = objlist_rows(w, &allowed, flags);
    let picked = ask.select(rows, answers)?.unwrap_or_default();
    let counted = |(obj, count): (Obj, u32)| match obj.quan(w) {
        quan if count == 0 || count > quan => (obj, quan),
        _ => (obj, count),
    };
    Ok(Objlist::Picked(picked.into_iter().map(counted).collect()))
}

// C: part of `query_objlist` (pickup.c)
fn objlist_rows(w: &mut SimulationWorld, allowed: &[Obj], flags: ObjlistFlags) -> Vec<Row<Obj>> {
    let by = match flags.use_invlet {
        true => SortLoot::Invlet,
        false => SortLoot::Loot,
    };
    // the gold of the pack has the first letter
    let mut sorted: Vec<Obj> = allowed.to_vec();
    sorted.retain(|obj| *obj == Obj::Purse);
    let items: Vec<ItemId> = allowed.iter().filter_map(|obj| obj.item()).collect();
    sorted.extend(w.sortloot(&items, by).into_iter().map(Obj::Item));
    let title = flags.this_title.map(|title| (None, line(title, "")));
    let mut rows: Vec<Row<Obj>> = title.into_iter().collect();
    let venom = flags.venom.then_some(ItemClass::Venom);
    let mut first = true;
    for c in DEF_INV_ORDER.iter().copied().chain(venom) {
        let mut of_class = sorted.clone();
        of_class.retain(|obj| obj.class(w) == c);
        if of_class.is_empty() {
            continue;
        }
        rows.push((
            None,
            heading(Messages::let_to_name(Some(c), false, w.locale)),
        ));
        for obj in of_class {
            let mut text = obj.doname(w);
            if let Some(cost) = obj.item().and_then(|id| w.get_unpaid_cost(id)) {
                let zm = w.currency(cost.into());
                text.push_str(&Messages::unpaid_cost(cost, &zm, w.locale));
            }
            let item = match flags.use_invlet {
                true => line(text, keys(obj.letter(w), c)),
                false if first && c == ItemClass::Coin => line(text, keys('$', c)),
                false => auto_line(text, Some(c.symbol())),
            };
            first = false;
            rows.push((Some(obj), item));
        }
    }
    rows
}

/// The letter of a row, then the symbol of its class unless they are the same.
fn keys(letter: char, class: ItemClass) -> String {
    let symbol = Some(class.symbol()).filter(|symbol| *symbol != letter);
    [Some(letter), symbol].into_iter().flatten().collect()
}
