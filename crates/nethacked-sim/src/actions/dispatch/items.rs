//! `#invoke`, eating and tinning what lies here, `#terrain`, `#genocided`.

use nethacked_core::ActionAst;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;

use crate::eat::FloorFor;
use crate::events::GameEvent;
use crate::question::GetobjOk;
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
                    let ok = self.invoke_ok(obj) != GetobjOk::Exclude;
                    if !ok {
                        let line = self.silly_thing("invoke", obj);
                        say(events, &line);
                    }
                    let took = ok && self.doinvoke(obj, events);
                    self.command_time(took);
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
                    Some(kit) => self.handle_apply(kit, events),
                    None => {
                        say(events, &Messages::nothing_to("use or apply", self.locale));
                    }
                }
            }
            ActionAst::Terrain => self.doterrain(),
            ActionAst::ListGenocided => {
                self.list_genocided(if menu { 'a' } else { 'y' }, events);
            }
            other => debug_assert!(false, "{other:?} is not a command of items"),
        }
    }
}
