//! The questions the engine asks in the middle of a command, answered for the
//! agent: its actions hold no answer.

use nethacked_agent::GameObservation;
use nethacked_core::ast::ActionAst;
use nethacked_core::Reply;
use nethacked_sim::question::{PendingQuestion, QuestionKind};
use nethacked_sim::GameEvent;

use crate::NetHackEDEnv;

impl NetHackEDEnv {
    /// Runs `action`. No action answers a question, so the one it may lead to
    /// is settled here as for the arena's bots: yes to a heavy load and to the
    /// fountain or sink she chose to use, no to a way out of the dungeon that
    /// she did not choose herself, no name, no menu, and no tune: to improvise
    /// (C music.c `do_play_instrument`) may spend a charge. A scroll of charging
    /// she reads is spent, and charges nothing (C read.c `seffect_charging`).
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
            let pending = &self.session.world().pending;
            let reply = match question.kind {
                _ if matches!(pending, Some(PendingQuestion::Music(_))) => Reply::Quit,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn staged(items: &str) -> NetHackEDEnv {
        let mut env = NetHackEDEnv::new(Some(19), None, None).expect("env");
        env.session.set_dev(true);
        env.session.stage(items).expect("stage");
        env
    }

    /// The staged item's (quantity, charges).
    fn of(env: &NetHackEDEnv, index: usize) -> (u32, i8) {
        let w = env.session.world();
        let item = &w.arena.items[w.invent()[index]];
        (item.quantity, item.enchantment)
    }

    #[test]
    fn settle_spends_no_item_by_surprise() {
        for items in [
            r#"{"items":[{"name":"magic flute","spe":3}]}"#,
            r#"{"items":[{"name":"Candelabrum of Invocation","spe":0},
                {"name":"wax candle","qty":3}]}"#,
        ] {
            let mut env = staged(items);
            let last = env.session.world().invent().len() - 1;
            let before = of(&env, last);
            env.step_and_settle(ActionAst::Apply(last)).expect("apply");
            assert!(env.session.pending_question().is_none());
            assert_eq!(of(&env, last), before, "{items}");
        }
    }

    /// The scroll of charging goes by the reading; no wand is touched.
    #[test]
    fn settle_charges_nothing_by_surprise() {
        let mut env =
            staged(r#"{"items":[{"name":"wand of light","spe":3},{"name":"scroll of charging"}]}"#);
        let last = env.session.world().invent().len() - 1;
        let wand = of(&env, last - 1);
        env.step_and_settle(ActionAst::Read(last)).expect("read");
        assert!(env.session.pending_question().is_none());
        assert_eq!(env.session.world().invent().len(), last);
        assert_eq!(of(&env, last - 1), wand);
    }

    /// The stairs she chose to climb take her out; a plain step asks nothing.
    #[test]
    fn settle_climbs_out_only_by_the_climb() {
        let mut env = staged("{}");
        env.step_and_settle(ActionAst::Ascend).expect("ascend");
        assert!(env.session.world().game_end().is_some());
    }
}
