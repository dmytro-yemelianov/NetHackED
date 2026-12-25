//! The one command of the hero, handed to the family that runs it. The `match`
//! below has no catch-all arm: an action that no family takes does not compile.
//! That the family has an arm for it is the test
//! `every_action_has_an_arm_in_its_family`.

mod items;
mod magic;
mod names;
mod pack;
mod shops;
mod travel;
mod worn;

use nethacked_core::ActionAst as A;

use crate::events::GameEvent;
use crate::run::UDir;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// Runs one command: it goes to the family of its kind (moving and the
    /// doors, the pack and the shops, names and the answer, magic and prayer,
    /// worn and thrown things), each with its own `match`.
    #[rustfmt::skip]
    pub(super) fn dispatch(&mut self, action: A, u: &mut UDir, events: &mut Vec<GameEvent>) {
        match action {
            A::Move(_) | A::Run(..) | A::Travel(_) | A::Retravel => self.move_command(action, u, events),
            A::MeleeAttack(_) | A::OpenDoor(_) | A::CloseDoor(_) | A::Kick(_)
            | A::Descend | A::Ascend | A::Search | A::Untrap(_) | A::Wait | A::Mount(_)
            | A::Dismount | A::Sit | A::Force | A::Loot | A::Tip
            | A::Teleport => self.dispatch_travel(action, u.menu_requested, events),
            A::Chat(_) | A::InventoryBill => self.dispatch_shops(action, events),
            A::PickUp | A::PickUpSome { .. } | A::Drop(_) | A::DropCount { .. }
            | A::Gold(_) | A::PutInContainer { .. } | A::TakeFromContainer { .. } | A::Eat(_) | A::Pay
            => self.dispatch_pack(action, events),
            A::CallType { .. } | A::NameItem { .. } | A::CallFloor { .. }
            | A::RenameDiscovery { .. } | A::Adjust { .. } | A::Engrave { .. }
            | A::Answer(_) | A::Overview | A::Annotate => self.dispatch_names(action, events),
            A::Wield(_) | A::Wear(_) | A::Remove(_) | A::Quiver(_) | A::Fire(_)
            | A::PutOn { .. } | A::TakeOff(_) | A::TakeOffAll(_) | A::WieldHands
            | A::WieldCount { .. } | A::QuiverEmpty | A::QuiverCount { .. } | A::Swap
            | A::TwoWeapon | A::Throw { .. } | A::FireRefill { .. }
            | A::Enhance(_) => self.dispatch_worn(action, events),
            A::Quaff(_) | A::Read(_) | A::Cast { .. } | A::ZapWand { .. }
            | A::ZapSelectedWand { .. } | A::CancelZapSelection | A::Wish(_) | A::Pray
            | A::Sacrifice(_) | A::Rub(_) | A::Apply(_)
            | A::Dip { .. } | A::CastAt { .. } | A::CastAsk(_) | A::TurnUndead | A::Jump | A::KnownSpells
            | A::OfferHere | A::EngraveWith { .. }
            | A::BreakWand(_) => self.dispatch_magic(action, u.menu_requested, events),
            A::Invoke(_) | A::EatHere | A::TinHere | A::Terrain
            | A::ListGenocided => self.dispatch_items(action, u.menu_requested, events),
        }
    }
}
