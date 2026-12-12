//! The menu of objects (C `pickup.c query_objlist`).

// Every error is an Ask or a Refused reply, never the large Done.
#![allow(clippy::result_large_err)]

use nethacked_arena::ItemId;
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_i18n::Messages;
use nethacked_sim::{SimulationWorld, SortLoot};
use nethacked_types::ItemClass;

use super::{auto_line, class, heading, line, MenuAsk, Row};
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
    Picked(Vec<(ItemId, u32)>),
    /// A blind hero would feel a cockatrice corpse: C drops the menu and
    /// looks at what is here.
    Cockatrice,
}

/// Asks which of the objects `ids` that `allow` lets through the hero means.
/// They stand under the headings of their classes, by letter or as `sortloot`
/// has them. Not modelled: the hero inside an engulfer (M5), and what
/// `doname_with_price` adds on a shop's floor (M5).
// C: pickup.c query_objlist
pub(crate) fn query_objlist(
    w: &mut SimulationWorld,
    ids: &[ItemId],
    flags: ObjlistFlags,
    ask: MenuAsk,
    allow: &dyn Fn(&SimulationWorld, ItemId) -> bool,
    answers: &mut Answers,
) -> Result<Objlist, Reply> {
    let allowed: Vec<ItemId> = ids.iter().copied().filter(|id| allow(w, *id)).collect();
    match allowed.as_slice() {
        [] => return Ok(Objlist::Nothing),
        [one] if flags.autoselect_single => {
            return Ok(Objlist::Picked(vec![(*one, quan(w, *one))]));
        }
        _ => {}
    }
    // also a corpse that `allow` does not let through
    if flags.feel_cockatrice && ids.iter().any(|id| w.will_feel_cockatrice(*id)) {
        return Ok(Objlist::Cockatrice);
    }
    let rows = objlist_rows(w, &allowed, flags);
    let picked = ask.select(rows, answers)?.unwrap_or_default();
    let counted = |(id, count): (ItemId, u32)| match quan(w, id) {
        quan if count == 0 || count > quan => (id, quan),
        _ => (id, count),
    };
    Ok(Objlist::Picked(picked.into_iter().map(counted).collect()))
}

// C: part of `query_objlist` (pickup.c)
fn objlist_rows(
    w: &mut SimulationWorld,
    allowed: &[ItemId],
    flags: ObjlistFlags,
) -> Vec<Row<ItemId>> {
    let by = match flags.use_invlet {
        true => SortLoot::Invlet,
        false => SortLoot::Loot,
    };
    let sorted = w.sortloot(allowed, by);
    let title = flags.this_title.map(|title| (None, line(title, "")));
    let mut rows: Vec<Row<ItemId>> = title.into_iter().collect();
    let venom = flags.venom.then_some(ItemClass::Venom);
    let mut first = true;
    for c in DEF_INV_ORDER.iter().copied().chain(venom) {
        let mut of_class = sorted.iter().filter(|id| class(w, **id) == c).peekable();
        if of_class.peek().is_none() {
            continue;
        }
        let of_class: Vec<ItemId> = of_class.copied().collect();
        rows.push((
            None,
            heading(Messages::let_to_name(Some(c), false, w.locale)),
        ));
        for id in of_class {
            let mut text = w.doname_observe(id);
            if let Some(cost) = w.get_unpaid_cost(id) {
                text.push_str(&Messages::unpaid_cost(cost, w.locale));
            }
            let item = match flags.use_invlet {
                true => line(text, keys(w.inv_letter(id), c)),
                false if first && c == ItemClass::Coin => line(text, keys('$', c)),
                false => auto_line(text, Some(c.symbol())),
            };
            first = false;
            rows.push((Some(id), item));
        }
    }
    rows
}

/// The letter of a row, then the symbol of its class unless they are the same.
fn keys(letter: char, class: ItemClass) -> String {
    let symbol = Some(class.symbol()).filter(|symbol| *symbol != letter);
    [Some(letter), symbol].into_iter().flatten().collect()
}

fn quan(w: &SimulationWorld, id: ItemId) -> u32 {
    w.arena.items.get(id).map_or(0, |item| item.quantity)
}
