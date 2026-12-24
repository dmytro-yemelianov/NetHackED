//! The questions of `#tip` (C pickup.c `dotip`): its menus are the engine's,
//! and a thing of the pack is asked for as every other (`getobj`).

use nethacked_core::Reply as Told;
use nethacked_data::ItemKindId as K;
use nethacked_sim::question::{TipQuestion, TipStage};
use nethacked_sim::{ActionAst, SimulationWorld};

use crate::command::{MenuMode, Plan, Reply};
use crate::getobj::{ask_item, carried_ids, Answers, Fit, ItemPick, ItemQuery};
use crate::session::AgentSession;

/// `getobj("tip", tip_ok, GETOBJ_PROMPT)`.
const TIP: ItemQuery = ItemQuery {
    verb: "tip",
    fit: tip_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// Containers and a known horn of plenty are offered; anything else may be
/// named, for what little spills out of it.
// C: pickup.c tip_ok
fn tip_ok(w: &SimulationWorld, index: usize) -> Fit {
    let Some(&id) = carried_ids(w).get(index) else {
        return Fit::Exclude;
    };
    let item = &w.arena.items[id];
    let horn = w.otyp(id) == Some(K::HORN_OF_PLENTY)
        && item.obj.dknown
        && w.oc_name_known(K::HORN_OF_PLENTY);
    match item.is_container || horn {
        true => Fit::Suggest,
        false => Fit::Downplay,
    }
}

impl AgentSession {
    /// The answer to a menu of `#tip`; `None` for its yes or no, which is
    /// asked as any other.
    // C: pickup.c dotip, choose_tip_container_menu, tipcontainer_gettarget
    #[allow(clippy::result_large_err)]
    pub(crate) fn answer_tip(
        &mut self,
        q: &TipQuestion,
        answers: &mut Answers,
    ) -> Result<Option<Plan>, Reply> {
        let told = match q.stage {
            TipStage::Here(_) => return Ok(None),
            TipStage::Which(_) => self.loot_menu("tip", MenuMode::One, answers)?,
            TipStage::Into(_) => self.loot_menu("tip_into", MenuMode::One, answers)?,
            TipStage::What => self.tip_what(q, answers)?,
        };
        Ok(Some(Plan::Act(ActionAst::Answer(told))))
    }

    #[allow(clippy::result_large_err)]
    fn tip_what(&self, q: &TipQuestion, answers: &mut Answers) -> Result<Told, Reply> {
        let index = match ask_item(self, "tip", &TIP, answers) {
            Ok(ItemPick::Index(i)) => i,
            Err(ask @ Reply::Ask(_)) => return Err(ask),
            _ => return Ok(Told::Quit),
        };
        let id = carried_ids(self.world()).get(index).copied();
        let row = q.rows.iter().position(|r| Some(r.item) == id);
        Ok(row.map_or(Told::Quit, |row| Told::Picks(vec![(row, 0)])))
    }
}
