//! Rubbing (C `apply.c` `dorub`): what the hero is told of the object.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `dorub` of anything but a magic lamp.
    // C: part of `dorub` (apply.c)
    pub(crate) fn rub_in_vain(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        // not modelled: rubbing on a gray stone, and royal jelly (M7)
        let loc = self.locale;
        match (self.oclass(obj), self.otyp(obj)) {
            (Some(ItemClass::Gem | ItemClass::Food), _) => {
                say(events, Messages::dont_know_how_to_use_that(loc));
            }
            (_, Some(K::BRASS_LANTERN)) => {
                for line in Messages::rubbing_the_electric_lamp(loc) {
                    say(events, line);
                }
            }
            _ => say(events, Messages::nothing_happens(loc)),
        }
    }
}
