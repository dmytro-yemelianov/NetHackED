//! `#invoke`, eating and tinning what lies here, `#terrain`, `#genocided`.

use nethacked_core::ActionAst;
use nethacked_data::ItemKindId as K;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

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
            ActionAst::Terrain => self.doterrain(),
            ActionAst::ListGenocided => {
                self.list_genocided(if menu { 'a' } else { 'y' }, events);
            }
            other => debug_assert!(false, "{other:?} is not a command of items"),
        }
    }
}
