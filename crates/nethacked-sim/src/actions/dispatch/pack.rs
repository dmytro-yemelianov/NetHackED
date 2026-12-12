//! The pack and the floor: picking up, dropping, containers, eating, shops.

use nethacked_core::ActionAst;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The commands of what the hero carries and pays for.
    pub(super) fn dispatch_pack(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::PickUp => self.dopickup(events),
            ActionAst::PickUpSome { picks } => self.dopickup_some(&picks, events),
            ActionAst::Drop(idx) => events.extend(self.dodrop(idx, None)),
            ActionAst::DropCount { item, count } => events.extend(self.dodrop(item, Some(count))),
            ActionAst::Gold(gold) => self.use_gold(gold, events),
            ActionAst::PutInContainer {
                item_index,
                container_index,
            } => events.extend(self.handle_put_in_container(item_index, container_index)),
            ActionAst::TakeFromContainer {
                container_index,
                item_index,
            } => events.extend(self.handle_take_from_container(container_index, item_index)),
            // C eat.c doeat
            ActionAst::Eat(_) if self.check_capacity(events) => {}
            ActionAst::Eat(idx) => events.extend(self.doeat(idx)),
            ActionAst::Pay => events.extend(self.handle_pay()),
            ActionAst::PriceCheck(idx) => events.extend(self.handle_price_check(idx)),
            ActionAst::Donate(amt) => events.extend(self.handle_donate(amt)),
            other => debug_assert!(false, "{other:?} is not a pack command"),
        }
    }
}
