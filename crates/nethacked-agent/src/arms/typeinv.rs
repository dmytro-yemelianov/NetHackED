//! `I` (C `invent.c dotypeinv`): the pack, one kind of object at a time, and
//! what the hero has not paid for.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_i18n::{objnam, Messages};
use nethacked_sim::SimulationWorld;

use super::{nothing, Arm};
use crate::command::{MenuMode, Plan};
use crate::getobj::{carried_ids, Answers};
use crate::menus::{self, CategoryFlags, MenuAsk, Obj, Objlist, ObjlistFlags, Pick};
use crate::session::AgentSession;

/// C `CONTAINED_SYM`, the letter of what lies in a container.
const CONTAINED_SYM: char = '>';

impl AgentSession {
    /// `x`, what was used up and is still on the bill, is offered in a shop.
    // C: invent.c dotypeinv
    pub(crate) fn type_inventory(&mut self, answers: &mut Answers) -> Arm {
        let w = self.world_mut();
        let pack = menus::pack(w);
        let billed = w.hero_rooms.ushops[0] != 0 && w.doinvbill(0) != 0;
        if pack.is_empty() && !billed {
            let line = Messages::arent_carrying_anything(w.locale);
            return Ok(Plan::Tell(vec![line.into()]));
        }
        let flags = CategoryFlags {
            justpicked: true,
            billed,
            venom: true,
            ..CategoryFlags::default()
        };
        let ask = MenuAsk {
            id: "typeinv_category",
            title: Messages::what_type_of_object(w.locale).into(),
            how: MenuMode::One,
        };
        let picked = menus::query_category(w, &pack, flags, ask, answers)?;
        let Some(&kind) = picked.first() else {
            return nothing();
        };
        if kind == Pick::Unpaid {
            return dounpaid(w, &carried_ids(w), answers);
        }
        if kind == Pick::UsedUp {
            return used_up(w, answers);
        }
        let flags = ObjlistFlags {
            use_invlet: true,
            venom: true,
            this_title: this_title(w, kind),
            ..ObjlistFlags::default()
        };
        let ask = MenuAsk {
            id: "typeinv_objlist",
            title: String::new(),
            how: MenuMode::One,
        };
        let this_type = |w: &SimulationWorld, obj| kind.this_type_only(w, obj);
        match menus::query_objlist(w, &pack, flags, ask, &this_type, answers)? {
            // not modelled: the menu of what to do with the one picked
            // (itemactions, M8)
            Objlist::Picked(_) | Objlist::Nothing | Objlist::Cockatrice => nothing(),
        }
    }
}

/// The used-up objects and debt still on the bill (`doinvbill(1)`), in a window.
// C: shk.c doinvbill
fn used_up(w: &mut SimulationWorld, answers: &mut Answers) -> Arm {
    if answers.take().is_some() {
        return nothing(); // the window is closed
    }
    Err(menus::window("typeinv", w.used_up_window()))
}

/// The line over a list that goes by what the hero knows of the curse, or by
/// what she just picked up.
// C: part of `dotypeinv` (invent.c)
fn this_title(w: &SimulationWorld, kind: Pick) -> Option<&'static str> {
    let known = match kind {
        Pick::Bucx(state) => state,
        Pick::JustPicked => 'P',
        _ => return None,
    };
    Some(Messages::items_by_state(known, w.locale))
}

/// What the hero carries and has not paid for, with the prices: a line for
/// one object, else a window with their sum, at their prices on the bill
/// (`unpaid_cost`).
// not modelled: C's line on unpaid things on or under the floor, which no i18n line has
// (M8)
// C: invent.c dounpaid
fn dounpaid(w: &mut SimulationWorld, pack: &[ItemId], answers: &mut Answers) -> Arm {
    if answers.take().is_some() {
        return nothing(); // the window is closed
    }
    let mut carried = pack.to_vec();
    carried.retain(|id| w.arena.items[*id].obj.unpaid); // C otmp->unpaid
    let mut contained = Vec::new();
    pack.iter()
        .for_each(|id| find_unpaid(w, *id, &mut contained));
    let told = match (carried.as_slice(), contained.as_slice()) {
        ([_], []) => true,
        ([], [id]) => !in_unknown_container(w, *id),
        _ => false,
    };
    let (mut lines, mut total) = (Vec::new(), 0);
    for c in DEF_INV_ORDER.iter().copied() {
        let mut of_class = carried.clone();
        of_class.retain(|id| Obj::Item(*id).class(w) == c);
        if !of_class.is_empty() {
            lines.push(Messages::let_to_name(Some(c), true, w.locale));
        }
        for id in of_class {
            let letter = w.inv_letter(id);
            lines.push(unpaid_line(w, id, letter, &mut total));
        }
    }
    if !contained.is_empty() {
        lines.push(Messages::let_to_name(None, true, w.locale));
    }
    for holder in pack.iter().copied() {
        lines.extend(unpaid_contents(w, holder, &mut total));
    }
    if told {
        // C opens no window for one object
        return Ok(Plan::Tell(lines.split_off(lines.len() - 1)));
    }
    lines.push(String::new());
    let unit = w.currency(total.into());
    lines.push(Messages::total_cost(total, &unit, w.locale));
    Err(menus::window("typeinv", lines))
}

/// Whether `id` lies in a container that the hero has not looked into, at any
/// depth.
// C: invent.c unknwn_contnr_contents
fn in_unknown_container(w: &SimulationWorld, mut id: ItemId) -> bool {
    while let Some(ItemLocation::InContainer(holder)) = w.arena.items.get(id).map(|i| &i.location) {
        if w.arena.items.get(*holder).is_some_and(|i| !i.obj.cknown) {
            return true;
        }
        id = *holder;
    }
    false
}

/// The line of an unpaid object, whose price is added to `total`.
fn unpaid_line(w: &mut SimulationWorld, id: ItemId, letter: char, total: &mut u32) -> String {
    let cost = w.unpaid_cost(id, nethacked_sim::COST_NOCONTENTS);
    let cost = u32::try_from(cost).unwrap_or(0);
    *total += cost;
    w.move_ctx.suppress_price += 1; // suppress "(unpaid)" suffix
    let name = w.distant_name(id, objnam::doname);
    w.move_ctx.suppress_price -= 1;
    let unit = w.currency(cost.into());
    Messages::cost_line(letter, &name, cost, &unit)
}

/// The lines of what is unpaid inside `holder`: each object, or only their
/// sum when the hero does not know what is in it.
// C: part of `dounpaid` (invent.c)
fn unpaid_contents(w: &mut SimulationWorld, holder: ItemId, total: &mut u32) -> Vec<String> {
    let mut unpaid = Vec::new();
    find_unpaid(w, holder, &mut unpaid);
    let before = *total;
    let line = |id| unpaid_line(w, id, CONTAINED_SYM, total);
    let lines: Vec<String> = unpaid.into_iter().map(line).collect();
    if lines.is_empty() || w.arena.items.get(holder).is_some_and(|i| i.obj.cknown) {
        return lines;
    }
    let contents = Messages::contents_of(&w.xname_observe(holder), w.locale);
    let sum = *total - before;
    let unit = w.currency(sum.into());
    vec![Messages::cost_line(CONTAINED_SYM, &contents, sum, &unit)]
}

/// The unpaid objects inside `holder`, in their order, at any depth.
// C: invent.c find_unpaid
fn find_unpaid(w: &SimulationWorld, holder: ItemId, found: &mut Vec<ItemId>) {
    for id in w.arena.items_in_container(holder) {
        found.extend(w.arena.items[id].obj.unpaid.then_some(id));
        find_unpaid(w, id, found);
    }
}
