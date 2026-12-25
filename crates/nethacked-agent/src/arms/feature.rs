//! `q` and `#dip`: C asks about the fountain, the sink or the water at hand
//! before the potion (potion.c `dodrink`, `dodip`). The engine asks; it is
//! heard on a copy of the world, so that nothing moves while an answer is
//! still wanted.

use nethacked_core::Reply as Said;
use nethacked_sim::question::GetobjOk;
use nethacked_sim::{ActionAst, SimulationWorld};

use super::Arm;
use crate::command::{refuse, Answer, Plan, Prompt, PromptKind, Reply};
use crate::filters;
use crate::getobj::{ask_item, carried_ids, Answers, Fit, ItemPick, ItemQuery};
use crate::messages::step_messages;
use crate::session::AgentSession;

const DIP: ItemQuery = ItemQuery {
    verb: "dip",
    fit: dip_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Downplay, // offered when slippery, by `dip`
    allow_count: false,
};

// C: potion.c dip_ok
fn dip_ok(w: &SimulationWorld, index: usize) -> Fit {
    fit(w.dip_ok(carried_ids(w).get(index).copied()))
}

/// The engine's answer of `dip_ok` and `dip_hands_ok`.
fn fit(ok: GetobjOk) -> Fit {
    match ok {
        GetobjOk::Suggest => Fit::Suggest,
        GetobjOk::Downplay => Fit::Downplay,
        GetobjOk::ExcludeSelectable => Fit::Inaccess,
        GetobjOk::Exclude => Fit::Exclude,
    }
}

impl AgentSession {
    // C: potion.c dodrink
    pub(super) fn quaff(&self, answers: &mut Answers) -> Arm {
        let probe = ActionAst::Quaff(None);
        if let Some(steps) = self.at_feature("quaff", probe, answers)? {
            return Ok(queue(steps));
        }
        self.item_arm("quaff", &filters::DRINK, answers, |i| {
            ActionAst::Quaff(Some(i))
        })
    }

    // C: potion.c dodip
    pub(super) fn dip(&self, answers: &mut Answers) -> Arm {
        let hands = fit(self.world().dip_hands_ok(None));
        let item_index = match ask_item(self, "dip", &ItemQuery { hands, ..DIP }, answers)? {
            ItemPick::Index(index) | ItemPick::Count(index, _) => Some(index),
            ItemPick::Hands => None,
            ItemPick::Purse(_) => return Err(refuse("")),
        };
        let probe = |potion| ActionAst::Dip { item_index, potion };
        if let Some(steps) = self.at_feature("dip", probe(None), answers)? {
            return Ok(queue(steps));
        }
        // asked of a copy: C has her look at the object as it names it
        let verb = self.world().clone().dip_into_verb(item_index);
        let into = ItemQuery {
            verb: &verb,
            ..filters::DRINK
        };
        let potion = self.pick("dip_into", &into, answers)?;
        Ok(Plan::Act(probe(Some(potion))))
    }

    /// The engine's questions that `probe` raises, each asked as a yes or no.
    /// The steps to take once one is answered yes; `None`: none was, and the
    /// potion is next. A line the engine says instead ends the command.
    #[allow(clippy::result_large_err)]
    fn at_feature(
        &self,
        cmd: &str,
        probe: ActionAst,
        answers: &mut Answers,
    ) -> Result<Option<Vec<ActionAst>>, Reply> {
        let mut sim = self.world().clone();
        let mut steps = vec![probe.clone()];
        let mut events = sim.step_player_action(probe);
        while let Some(question) = sim.pending_question() {
            let said = match answers.take() {
                None => return Err(ask(cmd, question.text)),
                Some(Answer::YesNo('y')) => Said::Yes,
                // C `y_n`: Escape is no
                Some(Answer::YesNo('n') | Answer::Cancel) => Said::No,
                Some(_) => return Err(refuse("")),
            };
            let yes = said == Said::Yes;
            steps.push(ActionAst::Answer(said));
            if yes {
                return Ok(Some(steps));
            }
            events = sim.step_player_action(ActionAst::Answer(Said::No));
        }
        let lines = step_messages(&events, sim.player_id, sim.locale);
        match lines.is_empty() {
            true => Ok(None),
            false => Err(refuse(lines.join("  "))),
        }
    }
}

fn queue(steps: Vec<ActionAst>) -> Plan {
    Plan::Queue {
        steps,
        shotlimit: None,
    }
}

fn ask(cmd: &str, text: String) -> Reply {
    Reply::Ask(Prompt {
        id: format!("question:{cmd}"),
        text,
        kind: PromptKind::YesNo {
            choices: "yn".into(),
        },
    })
}
