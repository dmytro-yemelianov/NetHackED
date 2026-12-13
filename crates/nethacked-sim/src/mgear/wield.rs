//! A monster's weapon (G1; C weapon.c).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::monster_tables::ThrowAndReturn;
use nethacked_data::WornMask;
use nethacked_i18n::{Messages, MonHand};

use super::species;
use crate::events::GameEvent;
use crate::mon_types::Launcher;
use crate::world::{say, SimulationWorld};

/// C `NEED_WEAPON` (monst.h:30) in `weapon_check`: the monster is to choose a
/// weapon again.
const NEED_WEAPON: u8 = 1;

impl SimulationWorld {
    /// C `mwepgone(mon)`: `mon` has lost hold of the weapon it wielded.
    // C: weapon.c mwepgone
    pub fn mwepgone(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if let Some(mwep) = self.arena.actors[mon].mon.mw {
            self.setmnotwielded(mon, mwep, events);
            self.arena.actors[mon].mon.weapon_check = NEED_WEAPON;
        }
    }

    /// C `setmnotwielded(mon, obj)`: `mon` no longer wields `obj`; an
    /// artifact's light goes out.
    // C: weapon.c setmnotwielded
    pub fn setmnotwielded(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.artifact_light(obj) && self.arena.items[obj].obj.lamplit {
            self.end_artifact_light(obj);
            if self.canseemon(&self.arena.actors[mon]) {
                let name = self.xname_observe(obj);
                let plural = self.is_plural(obj);
                let (view, hand) = (self.monster_view(mon), self.mon_hand(mon));
                let line =
                    Messages::mon_weapon_stops_shining(&name, plural, &view, hand, self.locale);
                say(events, &line);
            }
        }
        let m = &mut self.arena.actors[mon].mon;
        if m.mw == Some(obj) {
            m.mw = None;
        }
        self.arena.items[obj].obj.owornmask &= !WornMask::W_WEP.bits();
    }

    /// C `mbodypart(mon, HAND)`.
    // C: polyself.c mbodypart
    pub fn mon_hand(&self, mon: ActorId) -> MonHand {
        let data = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        data.map_or(MonHand::Hand, species::mon_hand)
    }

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
