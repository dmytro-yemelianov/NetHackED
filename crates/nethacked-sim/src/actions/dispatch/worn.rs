//! Wearing, wielding, quivering, throwing and the skills.

use nethacked_core::ActionAst;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The commands of what the hero has on, in hand, or throws.
    pub(super) fn dispatch_worn(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Wield(idx) => events.extend(self.wield(idx)),
            ActionAst::Wear(idx) => events.extend(self.wear(idx)),
            ActionAst::Remove(idx) => events.extend(self.take_off(idx)),
            ActionAst::Quiver(idx) => events.extend(self.quiver(idx)),
            ActionAst::Fire(dir) => events.extend(self.fire(dir)),
            ActionAst::PutOn { item, hand } => events.extend(self.put_on(item, hand)),
            ActionAst::TakeOff(idx) => events.extend(self.take_off_worn(idx)),
            ActionAst::TakeOffAll(items) => events.extend(self.take_off_all(items)),
            ActionAst::WieldHands => events.extend(self.wield_hands()),
            ActionAst::WieldCount { item, count } => events.extend(self.wield_count(item, count)),
            ActionAst::QuiverEmpty => events.extend(self.quiver_empty()),
            ActionAst::QuiverCount { item, count } => events.extend(self.quiver_count(item, count)),
            ActionAst::Swap => events.extend(self.swap_weapon()),
            ActionAst::TwoWeapon => events.extend(self.two_weapon()),
            ActionAst::Throw {
                item,
                count,
                shotlimit,
                dir,
            } => events.extend(self.throw(item, count, shotlimit, dir)),
            ActionAst::FireRefill {
                item,
                count,
                shotlimit,
                dir,
            } => events.extend(self.fire_refill(item, count, shotlimit, dir)),
            ActionAst::Enhance(skill) => events.extend(self.enhance(skill)),
            other => debug_assert!(false, "{other:?} is not a worn-things command"),
        }
    }
}
