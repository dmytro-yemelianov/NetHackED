//! The hero's wielded weapon and quiver (C `uwep`, `uquiver`). The weapons
//! code reads and sets them only through these accessors.

use nethacked_types::SlotId;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `uwep`: the wielded weapon, if any.
    pub fn uwep(&self) -> Option<SlotId> {
        self.wielded_item
    }

    /// Sets the wielded weapon (C `setuwep`, the slot only).
    // C: wield.c setuwep
    pub fn set_uwep(&mut self, obj: Option<SlotId>) {
        self.wielded_item = obj;
    }

    /// C `uquiver`: the readied missiles or ammunition, if any.
    pub fn uquiver(&self) -> Option<SlotId> {
        self.hero.quivered_item
    }

    /// Sets the quiver (C `setuqwep`, the slot only).
    // C: wield.c setuqwep
    pub fn set_uquiver(&mut self, obj: Option<SlotId>) {
        self.hero.quivered_item = obj;
    }
}
