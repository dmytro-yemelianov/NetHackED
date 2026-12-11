//! Wearing and taking off (C `do_wear.c`).

use nethacked_types::RingHand;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `W`: put on a suit of armor (today's dressing path).
    // C: do_wear.c dowear
    pub(crate) fn wear(&mut self, idx: usize) -> Vec<GameEvent> {
        self.handle_dressing(idx, true)
    }

    /// `T`: take off a worn suit of armor (today's dressing path).
    // C: do_wear.c dotakeoff
    pub(crate) fn take_off(&mut self, idx: usize) -> Vec<GameEvent> {
        self.handle_dressing(idx, false)
    }

    /// `P`: put on a ring, amulet or eyewear. Not yet: no time passes.
    // C: do_wear.c doputon
    pub(crate) fn put_on(&mut self, _item: usize, _hand: Option<RingHand>) -> Vec<GameEvent> {
        self.not_yet()
    }

    /// `T` on any worn item. Not yet: no time passes.
    // C: do_wear.c dotakeoff
    pub(crate) fn take_off_worn(&mut self, _item: usize) -> Vec<GameEvent> {
        self.not_yet()
    }

    /// `A`: take off the listed items. Not yet: no time passes.
    // C: do_wear.c doddoremarm
    pub(crate) fn take_off_all(&mut self, _items: Vec<usize>) -> Vec<GameEvent> {
        self.not_yet()
    }
}
