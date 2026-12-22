//! The questions the engine asks in the middle of a command, answered for the
//! agent: its actions hold no answer.

use nethacked_agent::GameObservation;
use nethacked_core::ast::ActionAst;
use nethacked_core::Reply;
use nethacked_sim::question::QuestionKind;
use nethacked_sim::GameEvent;

use crate::NetHackEDEnv;

impl NetHackEDEnv {
    /// Runs `action`. No action answers a question, so the one it may lead to
    /// is settled here as for the arena's bots: yes to a heavy load and to the
    /// fountain or sink she chose to use, no to a way out of the dungeon that
    /// she did not choose herself, and no name, no menu.
    pub(crate) fn step_and_settle(
        &mut self,
        action: ActionAst,
    ) -> Result<(GameObservation, Vec<GameEvent>), String> {
        let chosen = matches!(
            action,
            ActionAst::Ascend
                | ActionAst::Quaff(None)
                | ActionAst::Dip {
                    into_water: None,
                    ..
                }
        );
        let mut observation = self.session.step(action)?;
        let mut events = self.session.last_events.clone();
        while let Some(question) = self.session.pending_question() {
            let reply = match question.kind {
                QuestionKind::YesNoQuit => Reply::Yes,
                QuestionKind::YesNo if chosen => Reply::Yes,
                QuestionKind::YesNo => Reply::No,
                QuestionKind::Text | QuestionKind::Menu | QuestionKind::Position => Reply::Quit,
            };
            observation = self.session.step(ActionAst::Answer(reply))?;
            events.extend(self.session.last_events.iter().cloned());
        }
        Ok((observation, events))
    }
}
