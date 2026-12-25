//! The hero uses a tool (C apply.c `doapply`).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::nohands;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod switch;

impl SimulationWorld {
    /// C `doapply` of the object `idx` of the pack.
    // C: apply.c doapply
    pub(crate) fn handle_apply(&mut self, idx: usize, events: &mut Vec<GameEvent>) {
        if self.cannot_apply(events) {
            return;
        }
        let Some(&item_id) = self.invent().get(idx) else {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item in your pack.".into(),
            });
            return;
        };
        let mut objp = Some(item_id);
        // evading your grasp costs a turn; just be grateful that you don't
        // drop it as well
        if !self.retouch_object(&mut objp, false, events) {
            self.scheduler.hero_act(NORMAL_SPEED);
            return;
        }
        if let Some(took) = self.apply_tool(item_id, events) {
            self.applied(item_id, took, events);
        }
    }

    /// `doapply`'s refusals before it asks what to use: a form without
    /// hands, a hero who carries too much.
    // C: part of `doapply` (apply.c)
    pub(crate) fn cannot_apply(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.youmonst_data().is_some_and(nohands) {
            say(events, Messages::cant_apply_tools(self.locale));
            return true;
        }
        self.check_capacity(events)
    }

    /// The end of `doapply`, which a question puts off to its answer: an
    /// artifact that was used and is still there may speak, which takes time.
    // C: part of `doapply` (apply.c)
    pub(crate) fn applied(&mut self, obj: ItemId, took: bool, events: &mut Vec<GameEvent>) {
        if self.pending.is_some() {
            return;
        }
        let artifact = self
            .arena
            .items
            .get(obj)
            .is_some_and(|i| i.artifact_id.is_some());
        let spoke = artifact && self.arti_speak(obj, events);
        if took || spoke {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// `doapply` of a blindfold or lenses: she puts them on, or takes them
    /// off.
    // C: part of `doapply` (apply.c)
    fn apply_eyewear(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let Some(worn) = self.worn.ublindf else {
            self.blindf_on(obj, events);
            return;
        };
        if worn != obj {
            let blindfold = match self.otyp(worn) {
                Some(K::TOWEL) => None,
                kind => Some(kind == Some(K::BLINDFOLD)),
            };
            say(
                events,
                Messages::already_on_your_eyes(blindfold, self.locale),
            );
        } else if !self.cursed(obj, events) {
            self.blindf_off(Some(obj), events);
        }
    }
}
