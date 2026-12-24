//! `q` and `#dip`: C asks about the fountain, the sink or the water at hand
//! before the potion (potion.c `dodrink`, `dodip`). The engine asks; it is
//! heard on a copy of the world, so that nothing moves while an answer is
//! still wanted.

use nethacked_core::Reply as Said;
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::ItemClass;

use super::Arm;
use crate::command::{refuse, Answer, Plan, Prompt, PromptKind, Reply};
use crate::filters;
use crate::getobj::{carried, Answers, Fit, ItemQuery};
use crate::messages::step_messages;
use crate::session::AgentSession;

const DIP: ItemQuery = ItemQuery {
    verb: "dip",
    fit: dip_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    // not modelled: `-`, the hands (dip_hands_ok, M7)
    hands: Fit::Exclude,
    allow_count: false,
};

// C: potion.c dip_ok
fn dip_ok(w: &SimulationWorld, index: usize) -> Fit {
    match carried(w, index) {
        Some(item) if item.class == ItemClass::Coin => Fit::Exclude,
        // not modelled: inaccessible_equipment (M7)
        _ => Fit::Suggest,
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
        let item_index = self.pick("dip", &DIP, answers)?;
        let probe = ActionAst::Dip {
            item_index: Some(item_index),
            potion: None,
        };
        match self.at_feature("dip", probe, answers)? {
            Some(steps) => Ok(queue(steps)),
            // not modelled: the potion to dip into, `getobj` of dodip (M7)
            None => Err(refuse(Messages::not_yet(self.world().locale))),
        }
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
