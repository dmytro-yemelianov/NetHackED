//! `#invoke`, eating and tinning what lies here, `#terrain`, `#genocided`.

use nethacked_core::ActionAst;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::question::{GetobjOk, ItemsAsk};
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
                self.floorfood("eat", 0, events);
            }
            ActionAst::TinHere => {
                let kit = self
                    .invent()
                    .into_iter()
                    .find(|&o| self.otyp(o) == Some(K::TINNING_KIT));
                if let Some(kit) = kit {
                    self.use_tinning_kit(kit, events);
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
