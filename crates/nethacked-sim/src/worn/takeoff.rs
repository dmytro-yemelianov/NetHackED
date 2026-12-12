//! C `svc.context.takeoff` and what reads it with `ga.afternmv` (the
//! armor being put on or taken off, [`Worn::dressing`]): do_wear.c
//! `donning`, `doffing`, `cancel_don` and `cancel_doff`.

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::I_SPECIAL;
use nethacked_data::WornMask;
use serde::{Deserialize, Serialize};

use super::Worn;

/// C `struct takeoff_info` (context.h): the `A` command's list (`mask`,
/// with `I_SPECIAL` while `do_takeoff` runs), the item under way (`what`)
/// and its `delay`, and whether the last armor being put on was cancelled
/// (`cancelled_don`).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Takeoff {
    pub(crate) mask: u32,
    pub(crate) what: u32,
    pub(crate) delay: u32,
    pub(crate) cancelled_don: bool,
    /// C `disrobing`: "disarming" when only weapons were listed.
    pub(crate) disarming: bool,
    /// C `cancel_don`'s `gm.multi = 0` and `gn.nomovemsg = 0`, which the
    /// world applies (`SimulationWorld::apply_cancel_don`).
    #[serde(skip)]
    pub(crate) unmul: bool,
    /// C `gi.initial_don`: `set_wear` runs the starting gear's `_on`.
    #[serde(skip)]
    pub(crate) initial_don: bool,
    /// C `u.ualignbase[A_CURRENT]` while the helm of opposite alignment
    /// turned the hero (the only change of alignment the engine has).
    pub(crate) ualignbase: Option<nethacked_types::Alignment>,
}

/// C `donning`'s and `doffing`'s slots, in their order: the armor first.
const ORDER: [WornMask; 14] = [
    WornMask::W_ARM,
    WornMask::W_ARMU,
    WornMask::W_ARMC,
    WornMask::W_ARMF,
    WornMask::W_ARMH,
    WornMask::W_ARMG,
    WornMask::W_ARMS,
    WornMask::W_AMUL,
    WornMask::W_RINGL,
    WornMask::W_RINGR,
    WornMask::W_TOOL,
    WornMask::W_WEP,
    WornMask::W_SWAPWEP,
    WornMask::W_QUIVER,
];

impl Worn {
    /// The first of C's `otmp == uarm`, `otmp == uarmu` .. tests that holds.
    fn first_slot(&self, otmp: ItemId) -> Option<WornMask> {
        ORDER.into_iter().find(|m| self.slot(*m) == Some(otmp))
    }

    /// C `doffing(otmp)`: `otmp` is being taken off, by `T` (`afternmv` is
    /// its `_off`) or by `A` (`takeoff.what`).
    // C: do_wear.c doffing
    pub(crate) fn doffing(&self, otmp: ItemId) -> bool {
        let Some(slot) = self.first_slot(otmp) else {
            return false;
        };
        let off = self
            .dressing
            .as_ref()
            .is_some_and(|d| !d.putting_on && d.item == otmp);
        let what = self.takeoff.what == slot.bits();
        if slot.intersects(WornMask::W_ARMOR) {
            off || what
        } else {
            what
        }
    }

    /// C `donning(otmp)`: `otmp` is being put on (`afternmv` is its `_on`)
    /// or taken off.
    // C: do_wear.c donning
    pub(crate) fn donning(&self, otmp: ItemId) -> bool {
        if self.doffing(otmp) {
            return true;
        }
        let armor = self
            .first_slot(otmp)
            .is_some_and(|m| m.intersects(WornMask::W_ARMOR));
        armor
            && self
                .dressing
                .as_ref()
                .is_some_and(|d| d.putting_on && d.item == otmp)
    }

    /// C `cancel_don`: the armor's `afternmv` and the delay stop (the world
    /// clears `multi` and `nomovemsg`), remembering a cancelled `_on`.
    // C: do_wear.c cancel_don
    pub(crate) fn cancel_don(&mut self) {
        let t = &mut self.takeoff;
        t.cancelled_don = self.dressing.as_ref().is_some_and(|d| d.putting_on);
        self.dressing = None;
        t.unmul = true;
        t.delay = 0;
        t.what = 0;
    }

    /// C `cancel_doff(obj, slotmask)`: an item leaving its slot stops its
    /// wearing or removal, unless `do_takeoff` is removing it, and leaves
    /// the `A` list.
    // C: do_wear.c cancel_doff
    pub(crate) fn cancel_doff(&mut self, obj: ItemId, slotmask: WornMask) {
        if self.takeoff.mask & I_SPECIAL == 0 && self.donning(obj) {
            self.cancel_don();
        }
        self.takeoff.mask &= !slotmask.bits();
    }

    /// C `reset_remarm`: the `A` command's list is forgotten.
    // C: do_wear.c reset_remarm
    pub(crate) fn reset_remarm(&mut self) {
        self.takeoff.what = 0;
        self.takeoff.mask = 0;
        self.takeoff.disarming = false;
    }
}
