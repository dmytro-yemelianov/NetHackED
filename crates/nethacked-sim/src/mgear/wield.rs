//! A monster's weapon (G1; C weapon.c).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::monster_tables::ThrowAndReturn;

use crate::events::GameEvent;
use crate::mon_types::Launcher;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mon_wield_item(mon)` (weapon.c): `mon` takes the weapon it chose
    /// (`weapon_check`). True when it used its move. Stub (G1): false.
    // C: weapon.c mon_wield_item
    pub fn mon_wield_item(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("mon_wield_item");
        false
    }

    /// C `select_rwep(mon)` (weapon.c): the missile `mon` throws or fires,
    /// and what it needs to launch it. Stub (G1): none, nothing needed.
    // C: weapon.c select_rwep
    pub fn select_rwep(&mut self, _mon: ActorId) -> (Option<ItemId>, Launcher) {
        self.entered_stub("select_rwep");
        (None, Launcher::NoneNeeded)
    }

    /// C `autoreturn_weapon(obj)` (weapon.c): the entry of the table of
    /// weapons that come back (Mjollnir, an Amulet-bearing aklys), if `obj`
    /// is one. Stub (G1): none.
    // C: weapon.c autoreturn_weapon
    pub fn autoreturn_weapon(&self, _obj: ItemId) -> Option<ThrowAndReturn> {
        self.entered_stub("autoreturn_weapon");
        None
    }
}
