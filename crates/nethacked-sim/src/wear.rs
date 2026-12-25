//! Wearing and taking off (C `do_wear.c`): the commands `W`, `T`, `P`, `R`
//! and `A`, the slot rules, the armor's delay and each item's effects.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_i18n::Messages;
use nethacked_types::RingHand;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod accessory;
mod amulet;
pub(crate) use amulet::STRANGLE_TURNS;
mod body;
mod delay;
mod dust;
mod form;
mod inaccessible;
mod limbs;
mod names;
mod off;
mod on;
mod ring;
mod slippery;
pub use slippery::Slips;
mod takeoff_all;

/// C `ECMD_OK` (no time) or `ECMD_TIME` (the move is spent).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ecmd {
    Ok,
    Time,
}

impl SimulationWorld {
    /// The carried item at `idx` (C `getobj`'s pick).
    fn invent_at(&self, idx: usize) -> Option<ItemId> {
        self.invent().get(idx).copied()
    }

    /// Spends the move for `ECMD_TIME`.
    fn spend(&mut self, res: Ecmd) {
        if res == Ecmd::Time {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// Runs one wear command on the item at `idx`: C `getobj` refuses an
    /// item the hero does not have.
    fn wear_command(
        &mut self,
        idx: usize,
        run: impl FnOnce(&mut Self, ItemId, &mut Vec<GameEvent>) -> Ecmd,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(obj) = self.invent_at(idx) else {
            say(&mut events, Messages::no_such_object(self.locale));
            return events;
        };
        let res = run(self, obj, &mut events);
        // C find_ac runs once per player input, after the monsters
        // (allmain.c moveloop_core), not here
        self.spend(res);
        events
    }

    /// `W`: C `dowear` on the item at `idx`.
    // C: do_wear.c dowear
    pub(crate) fn wear(&mut self, idx: usize) -> Vec<GameEvent> {
        self.wear_command(idx, |w, obj, ev| w.dowear(obj, None, ev))
    }

    /// `R` (the agent's `Remove`): C `doremring` on the item at `idx`.
    // C: do_wear.c doremring
    pub(crate) fn take_off(&mut self, idx: usize) -> Vec<GameEvent> {
        self.wear_command(idx, |w, obj, ev| w.doremring(obj, ev))
    }

    /// `P`: C `doputon` on the item at `idx`; `hand` answers the ring-finger
    /// question.
    // C: do_wear.c doputon
    pub(crate) fn put_on(&mut self, item: usize, hand: Option<RingHand>) -> Vec<GameEvent> {
        self.wear_command(item, |w, obj, ev| w.doputon(obj, hand, ev))
    }

    /// `T`: C `dotakeoff` on the item at `idx`.
    // C: do_wear.c dotakeoff
    pub(crate) fn take_off_worn(&mut self, item: usize) -> Vec<GameEvent> {
        self.wear_command(item, |w, obj, ev| w.dotakeoff(obj, ev))
    }

    /// `A`: C `doddoremarm` with the listed items picked (no time; the
    /// taking off is an occupation).
    // C: do_wear.c doddoremarm
    pub(crate) fn take_off_all(&mut self, items: Vec<usize>) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let picked: Vec<ItemId> = items.iter().filter_map(|i| self.invent_at(*i)).collect();
        self.doddoremarm(&picked, &mut events);
        events
    }
}
