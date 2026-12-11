//! Rings, amulets and eyewear: C do_wear.c `doputon`, `Ring_on`,
//! `Ring_off`, `Ring_gone`, `Amulet_on`, `Amulet_off`, `Blindf_on` and
//! `Blindf_off`. Their slots only; the effects come with S4.

use nethacked_arena::ItemId;
use nethacked_data::WornMask;
use nethacked_types::RingHand;

use super::Ecmd;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `doputon` once `getobj` picked `obj`.
    // C: do_wear.c doputon
    pub(crate) fn doputon(
        &mut self,
        obj: ItemId,
        hand: Option<RingHand>,
        events: &mut Vec<GameEvent>,
    ) -> Ecmd {
        self.accessory_or_armor_on(obj, hand, events)
    }

    /// C `Ring_on(obj)`, which `setworn` precedes.
    // C: do_wear.c Ring_on
    #[allow(clippy::ptr_arg)] // S4 pushes its lines
    pub(crate) fn ring_on(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        // not modelled: each ring's effect (M3, S4)
    }

    /// C `Ring_off(obj)`.
    // C: do_wear.c Ring_off
    pub(crate) fn ring_off(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.ring_gone(obj, events);
    }

    /// C `Ring_gone(obj)`.
    // C: do_wear.c Ring_gone
    #[allow(clippy::ptr_arg)] // S4 pushes its lines
    pub(crate) fn ring_gone(&mut self, obj: ItemId, _events: &mut Vec<GameEvent>) {
        let mask = self.worn.owornmask(obj);
        if mask.intersects(WornMask::W_RING) {
            self.setworn(None, WornMask(mask.bits() & WornMask::W_RING.bits()));
        }
        // not modelled: each ring's effect (M3, S4)
    }

    /// C `Amulet_on(obj)`.
    // C: do_wear.c Amulet_on
    pub(crate) fn amulet_on(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.worn.owornmask(obj).intersects(WornMask::W_WEAPONS) {
            self.remove_worn_item(obj, events);
        }
        self.setworn(Some(obj), WornMask::W_AMUL);
        // not modelled: each amulet's effect (M3, S4)
        self.on_msg(obj, events);
    }

    /// C `Amulet_off()`.
    // C: do_wear.c Amulet_off
    pub(crate) fn amulet_off(&mut self, events: &mut Vec<GameEvent>) {
        self.worn.takeoff.mask &= !WornMask::W_AMUL.bits();
        let Some(amul) = self.worn.uamul else { return };
        // not modelled: each amulet's effect (M3, S4)
        self.setworn(None, WornMask::W_AMUL);
        self.off_msg(amul, events);
    }

    /// C `Blindf_on(obj)`.
    // C: do_wear.c Blindf_on
    #[allow(clippy::ptr_arg)] // S4 pushes its lines
    pub(crate) fn blindf_on(&mut self, obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.setworn(Some(obj), WornMask::W_TOOL);
        // not modelled: blindness and the lenses (M3, S4)
    }

    /// C `Blindf_off(obj)`.
    // C: do_wear.c Blindf_off
    #[allow(clippy::ptr_arg)] // S4 pushes its lines
    pub(crate) fn blindf_off(&mut self, _obj: Option<ItemId>, _events: &mut Vec<GameEvent>) {
        self.worn.takeoff.mask &= !WornMask::W_TOOL.bits();
        self.setworn(None, WornMask::W_TOOL);
    }
}
