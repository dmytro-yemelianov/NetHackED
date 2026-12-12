//! C `doname` (N2) for a hero who looks at the object.

use nethacked_arena::ItemId;
use nethacked_i18n::objnam;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `doname(obj)` with what it does to the object, as `xname_observe`.
    /// `doname` gives the same text and stores nothing.
    // C: objnam.c doname
    pub fn doname_observe(&mut self, id: ItemId) -> String {
        self.observe_for_name(id);
        objnam::doname(&self.obj_view(id), self.locale)
    }

    /// The number `doname` prints for `id` (a plus or minus, or the charges),
    /// as the hero knows it; none when `doname` prints none.
    // C: objnam.c doname_base
    pub fn doname_number(&self, id: ItemId) -> Option<i32> {
        objnam::doname_number(&self.obj_view(id))
    }
}
