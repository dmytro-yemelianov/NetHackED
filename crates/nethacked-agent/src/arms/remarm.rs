//! `A`, taking off several things (C `do_wear.c doddoremarm`, `menu_remarm`
//! with C's default `menustyle:full`): the menu of categories, then the menu
//! of what is worn in the picked ones ([`crate::menus`]). The picks go to the
//! engine as `TakeOffAll`, which runs `select_off` on each and starts the
//! taking off.

use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, SimulationWorld};

use super::Arm;
use crate::command::{MenuMode, Plan, Reply};
use crate::getobj::{carried_ids, Answers};
use crate::menus::{self, CategoryFlags, Filter, MenuAsk, Obj, Objlist, ObjlistFlags, Pick};
use crate::session::AgentSession;

impl AgentSession {
    // C: do_wear.c doddoremarm
    pub(crate) fn take_off_all(&mut self, answers: &mut Answers) -> Arm {
        let w = self.world_mut();
        let worn = menus::pack(w).into_iter().any(|obj| obj.is_worn(w));
        if w.takeoff_under_way() || !worn {
            // no menu: the engine says "You continue %s." and resumes
            // (takeoff.what || takeoff.mask), or that nothing is worn
            return Ok(Plan::Act(ActionAst::TakeOffAll(Vec::new())));
        }
        menu_remarm(w, answers)
    }
}

/// Not modelled: a retry after `ggetobj`, which only the other menu styles
/// make (M8).
// C: do_wear.c menu_remarm
fn menu_remarm(w: &mut SimulationWorld, answers: &mut Answers) -> Arm {
    let loc = w.locale;
    let pack = menus::pack(w);
    let picks = worn_categories(w, &pack, answers)?;
    if picks.is_empty() {
        return Ok(Plan::Show(Vec::new()));
    }
    let filter = Filter::of(&picks);
    let all = picks.contains(&Pick::All) && !filter.beyond_classes();
    // C `is_worn`, or `is_worn_by_type`
    let allow = |w: &SimulationWorld, obj: Obj| obj.is_worn(w) && (all || filter.allows(w, obj));
    let ask = MenuAsk {
        id: "takeoff_objlist",
        title: Messages::takeoff_what(loc).into(),
        how: MenuMode::Any,
    };
    let flags = ObjlistFlags {
        use_invlet: true,
        ..ObjlistFlags::default()
    };
    let items: Vec<usize> = match menus::query_objlist(w, &pack, flags, ask, &allow, answers)? {
        Objlist::Picked(picked) => {
            let ids = carried_ids(w);
            let index = |(obj, _): &(Obj, u32)| ids.iter().position(|id| Obj::Item(*id) == *obj);
            picked.iter().filter_map(index).collect()
        }
        Objlist::Nothing | Objlist::Cockatrice => {
            let text = Messages::nothing_else_to_remove(loc);
            return Ok(Plan::Tell(vec![text.into()]));
        }
    };
    Ok(match items.is_empty() {
        true => Plan::Show(Vec::new()),
        false => Plan::Act(ActionAst::TakeOffAll(items)),
    })
}

/// `query_category(..., WORN_TYPES | ALL_TYPES | UNPAID_TYPES | BUCX_TYPES)`.
// C: part of `menu_remarm` (do_wear.c)
fn worn_categories(
    w: &mut SimulationWorld,
    pack: &[Obj],
    answers: &mut Answers,
) -> Result<Vec<Pick>, Reply> {
    let ask = MenuAsk {
        id: "takeoff_category",
        title: Messages::takeoff_what_type(w.locale).into(),
        how: MenuMode::Any,
    };
    let flags = CategoryFlags {
        worn: true,
        all_types: true,
        ..CategoryFlags::default()
    };
    menus::query_category(w, pack, flags, ask, answers)
}
