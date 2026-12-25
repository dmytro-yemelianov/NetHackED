//! `#invoke`, eating and tinning what lies here, `#terrain`, `#genocided`.

use nethacked_core::ActionAst;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;

use crate::eat::FloorFor;
use crate::events::GameEvent;
use crate::question::ItemsAsk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The commands of M7b's items, which their port cards run.
    pub(super) fn dispatch_items(
        &mut self,
        action: ActionAst,
        menu: bool,
        events: &mut Vec<GameEvent>,
    ) {
        match action {
            ActionAst::Invoke(index) => {
                if let Some(&obj) = self.invent().get(index) {
                    self.arti_invoke(obj, events);
                }
            }
            ActionAst::EatHere => {
                if !self.too_strangled_to_eat(events) {
                    self.floorfood(FloorFor::Eat, menu, events);
                }
            }
            ActionAst::TinHere => {
                let is_kit = |&o: &_| self.otyp(o) == Some(K::TINNING_KIT);
                match self.invent().iter().position(is_kit) {
                    Some(kit) => events.extend(self.handle_apply(kit)),
                    None => {
                        say(events, &Messages::nothing_to("use or apply", self.locale));
                    }
                }
            }
            // not modelled: the maps of explore and debug modes (M8)
            ActionAst::Terrain => {
                let rows =
                    Self::text_rows(Messages::terrain_choices(self.locale).map(str::to_string));
                let prompt = Messages::view_which(self.locale).into();
                self.ask_items(ItemsAsk::Terrain, prompt, rows);
            }
            ActionAst::ListGenocided => {
                self.list_genocided(if menu { 'a' } else { 'y' }, false, events);
            }
            other => debug_assert!(false, "{other:?} is not a command of items"),
        }
    }
}
