//! The menus about a container (C pickup.c `in_or_out_menu`, `menu_loot`): the
//! engine asks what to do and offers the objects; here the hero names kinds of
//! them first, as in C.

use nethacked_core::Reply as Told;
use nethacked_i18n::Messages;
use nethacked_sim::question::{LootQuestion, LootStage, LootStep};
use nethacked_sim::{ActionAst, SimulationWorld};

use crate::command::{MenuMode, Plan, Reply};
use crate::getobj::{ask_item, carried_ids, Answers, Fit, ItemPick, ItemQuery};
use crate::menus::{self, CategoryFlags, Filter, MenuAsk, Obj, Objlist, ObjlistFlags, Pick};
use crate::question::menu_rows;
use crate::session::AgentSession;

/// `getobj("stash", stash_ok, GETOBJ_PROMPT | GETOBJ_ALLOWCNT)`.
const STASH: ItemQuery = ItemQuery {
    verb: "stash",
    fit: stash_ok,
    gold: Fit::Suggest,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: true,
};

/// The container does not go into itself.
// C: pickup.c stash_ok
fn stash_ok(w: &SimulationWorld, index: usize) -> Fit {
    match (w.looted(), carried_ids(w).get(index)) {
        (Some(container), Some(&id)) if container == id => Fit::Inaccess,
        (_, Some(_)) => Fit::Suggest,
        _ => Fit::Exclude,
    }
}

impl AgentSession {
    /// The answer to a question about a container; `None`: it is a plain one.
    // C: pickup.c doloot_core, in_or_out_menu, menu_loot
    #[allow(clippy::result_large_err)]
    pub(crate) fn answer_loot(
        &mut self,
        q: &LootQuestion,
        answers: &mut Answers,
    ) -> Result<Option<Plan>, Reply> {
        let told = match &q.stage {
            LootStage::Saddle(_) => return Ok(None),
            LootStage::Which(_) => self.loot_menu("loot", MenuMode::Any, answers)?,
            LootStage::Do(_) => self.loot_menu("in_or_out", MenuMode::One, answers)?,
            LootStage::Step(run) if run.steps.first() == Some(&LootStep::Stash) => {
                self.stash_one(q, answers)?
            }
            LootStage::Step(run) => {
                let put_in = run.steps.first() == Some(&LootStep::In);
                menu_loot(self.world_mut(), q, put_in, answers)?
            }
        };
        Ok(Some(Plan::Act(ActionAst::Answer(told))))
    }

    /// A menu whose rows are the engine's.
    #[allow(clippy::result_large_err)]
    pub(super) fn loot_menu(
        &self,
        id: &str,
        how: MenuMode,
        answers: &mut Answers,
    ) -> Result<Told, Reply> {
        let Some(q) = self.pending_question() else {
            return Ok(Told::Quit);
        };
        let ask = MenuAsk {
            id,
            title: q.text.clone(),
            how,
        };
        let picks = ask.select(menu_rows(self.world(), &q), answers)?;
        Ok(picks.map_or(Told::Quit, Told::Picks))
    }

    /// `s`: one thing, by its letter. An answer that is none puts nothing in.
    // C: pickup.c use_container
    #[allow(clippy::result_large_err)]
    fn stash_one(&self, q: &LootQuestion, answers: &mut Answers) -> Result<Told, Reply> {
        let (item, count) = match ask_item(self, "stash", &STASH, answers) {
            Ok(ItemPick::Index(i)) => (Some(i), 0),
            Ok(ItemPick::Count(i, n)) => (Some(i), n),
            Ok(ItemPick::Purse(n)) => (None, n.unwrap_or(0)),
            Err(ask @ Reply::Ask(_)) => return Err(ask),
            Ok(ItemPick::Hands) | Err(_) => return Ok(Told::Quit),
        };
        let w = self.world();
        let obj = item.map_or(Some(Obj::Purse), |i| {
            carried_ids(w).get(i).copied().map(Obj::Item)
        });
        let row = objs(w, q).iter().position(|o| Some(*o) == obj);
        Ok(row.map_or(Told::Quit, |row| Told::Picks(vec![(row, count)])))
    }
}

/// What the rows of a step stand for.
fn objs(w: &SimulationWorld, q: &LootQuestion) -> Vec<Obj> {
    let obj = |item| match w.arena.items.contains_key(item) {
        true => Obj::Item(item),
        false => Obj::Purse,
    };
    q.rows.iter().map(|row| obj(row.item)).collect()
}

/// The kinds, then the objects of those kinds; with `A`, all of them at once.
// not modelled: the count typed before `P` (M8)
// C: pickup.c menu_loot
#[allow(clippy::result_large_err)]
fn menu_loot(
    w: &mut SimulationWorld,
    q: &LootQuestion,
    put_in: bool,
    answers: &mut Answers,
) -> Result<Told, Reply> {
    let all = objs(w, q);
    let flags = CategoryFlags {
        all_types: true,
        justpicked: true,
        choose_all: true,
        ..CategoryFlags::default()
    };
    let ask = MenuAsk {
        id: "loot_category",
        title: Messages::loot_what(put_in, true, w.locale).into(),
        how: MenuMode::Any,
    };
    let kinds = menus::query_category(w, &all, flags, ask, answers)?;
    if kinds.is_empty() {
        return Ok(Told::Quit);
    }
    let everything = kinds.contains(&Pick::All);
    let filter = Filter::of(&kinds);
    let allow = |w: &SimulationWorld, obj: Obj| everything || filter.allows(w, obj);
    let row = |obj: Obj| all.iter().position(|o| *o == obj);
    if kinds.contains(&Pick::Auto) {
        let rows = all.iter().enumerate().filter(|(_, o)| allow(w, **o));
        return Ok(Told::Picks(rows.map(|(i, _)| (i, 0)).collect()));
    }
    if put_in && kinds.contains(&Pick::JustPicked) {
        let mut just = all.iter().enumerate().filter(|(_, o)| o.justpicked(w));
        if let (Some((only, _)), None) = (just.next(), just.next()) {
            return Ok(Told::Picks(vec![(only, 0)]));
        }
    }
    let flags = ObjlistFlags {
        use_invlet: put_in,
        venom: true,
        ..ObjlistFlags::default()
    };
    let ask = MenuAsk {
        id: "loot_objlist",
        title: Messages::loot_what(put_in, false, w.locale).into(),
        how: MenuMode::Any,
    };
    let picked = match menus::query_objlist(w, &all, flags, ask, &allow, answers)? {
        Objlist::Picked(picked) => picked,
        Objlist::Nothing | Objlist::Cockatrice => Vec::new(),
    };
    let rows = picked.into_iter().filter_map(|(o, n)| Some((row(o)?, n)));
    Ok(Told::Picks(rows.collect()))
}
