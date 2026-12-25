//! What comes back to the hero's hand: C `return_throw_to_inv`.

use nethacked_arena::ItemId;
use nethacked_data::WornMask;

use super::Shot;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `return_throw_to_inv`: the missile back in the pack, in the slot it
    /// left, or back in the stack it was split from. It merges with no other.
    // C: dothrow.c return_throw_to_inv
    pub(crate) fn return_throw_to_inv(
        &mut self,
        obj: ItemId,
        wep_mask: WornMask,
        twoweap: bool,
        shot: &Shot,
        events: &mut Vec<GameEvent>,
    ) {
        if self.undo_split(obj, shot, events) {
            self.encumber_msg(events);
            return;
        }
        let obj = self.addinv_nomerge(obj, events);
        self.arena.items[obj].obj.nomerge = false;
        // in case addinv() autoquivered
        let wep = WornMask::W_WEP | WornMask::W_SWAPWEP;
        let quivered = self.uquiver() == Some(obj);
        if quivered && (self.owornmask(obj) | wep_mask).intersects(wep) {
            self.set_uquiver(None);
        }
        if wep_mask.intersects(WornMask::W_WEP) && self.uwep().is_none() {
            self.setuwep(Some(obj), events);
        } else if wep_mask.intersects(WornMask::W_SWAPWEP) && self.uswapwep().is_none() {
            self.set_uswapwep(Some(obj));
        } else if wep_mask.intersects(WornMask::W_QUIVER) && self.uquiver().is_none() {
            self.set_uquiver(Some(obj));
        }
        if twoweap && !self.worn().twoweap() {
            self.set_twoweap(true);
        }
        self.encumber_msg(events);
    }

    /// Undoes the volley's last split if `obj` is a half of it and the pack
    /// has the other, so that it cannot merge with some other stack. Whether it did.
    // C: dothrow.c return_throw_to_inv
    fn undo_split(&mut self, obj: ItemId, shot: &Shot, events: &mut Vec<GameEvent>) -> bool {
        let Some((child, parent)) = shot.split else {
            return false;
        };
        let other = if obj == child { parent } else { child };
        (obj == child || obj == parent)
            && self.invent().contains(&other)
            && self.unsplitobj(child, parent, events)
    }
}
