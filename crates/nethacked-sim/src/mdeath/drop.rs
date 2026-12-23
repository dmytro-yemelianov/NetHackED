//! What a monster carries falls (D1; C steal.c `relobj`, `mdrop_obj`,
//! `mdrop_special_objs`).
#![allow(clippy::ptr_arg)] // C's `events` vector

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::WornMask;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{objnam, Messages};

use crate::events::GameEvent;
use crate::shk::has_room;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `relobj(mon, show, is_pet)`: `mon` lets go of what it carries, one
    /// object after another, on its square; a pet keeps what it wears and
    /// wields and the tools it uses (`droppables`), and says what it drops.
    // C: steal.c relobj
    pub fn relobj(&mut self, mon: ActorId, _show: i32, is_pet: bool, events: &mut Vec<GameEvent>) {
        // vault guard's gold goes away rather than be dropped...
        let guard_gold = self
            .findgold(mon)
            .filter(|_| self.arena.actors[mon].mon.isgd);
        if let Some(otmp) = guard_gold {
            let m = &self.arena.actors[mon];
            if self.canspotmon(m) {
                let seen = self.canseemon(m);
                let who = nethacked_i18n::monnam::monnam(&self.monster_view(mon), self.locale);
                say(
                    events,
                    &Messages::guard_gold_vanishes(&who, seen, self.locale),
                );
            }
            self.extract_from_minvent(mon, otmp, false, true, events);
            self.obfree(otmp);
        }
        loop {
            let otmp = if is_pet {
                self.droppables(mon)
            } else {
                self.minvent(mon).first().copied()
            };
            let Some(otmp) = otmp else { break };
            // flags.verbose: the engine is always verbose
            self.mdrop_obj(mon, otmp, is_pet, events);
        }
        // not modelled: newsym, the map is drawn from the world
    }

    /// C `mdrop_obj(mon, obj, verbosely)`: one object leaves the pack of a
    /// monster, perhaps a dead one, and falls on its square; the line comes
    /// only when asked for and seen.
    // C: steal.c mdrop_obj
    pub fn mdrop_obj(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        verbosely: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let at = self.arena.actors[mon].coord;
        let unwornmask = self.arena.items[obj].obj.owornmask;
        // call distant_name() for its possible side-effects even if the result
        // might not be printed, and do it before extracting obj from minvent
        let obj_name = self.distant_name(obj, objnam::doname);
        self.extract_from_minvent(mon, obj, false, true, events);
        // don't charge for an owned saddle on dead steed (provided that the
        // hero is within the same shop at the time)
        if unwornmask & WornMask::W_SADDLE.bits() != 0
            && self.arena.actors[mon].tameness > 0
            && !self.arena.items[obj].obj.unpaid
            && self.costly_spot(at)
            && has_room(
                &self.in_rooms(self.hero_coord(), SHOPBASE),
                self.level.roomno(at),
            )
        {
            self.arena.items[obj].obj.no_charge = true;
        }
        if verbosely && self.cansee(at) {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_drops(&view, &obj_name, self.locale));
        }
        if !self.flooreffects(obj, at, "fall", events) {
            self.place_object_with(obj, at, events);
            self.stackobj(obj, events);
        }
        // do this last, after placing obj on floor
        if self.arena.actors[mon].hp > 0 && unwornmask != 0 {
            self.update_mon_extrinsics(mon, obj, false, true, events);
        }
    }

    /// C `mdrop_special_objs(mon)`: before `mon` leaves the game, it drops the
    /// Amulet, the invocation items, a Rider's corpse and the hero's quest
    /// artifact. Every other object draws for C's `obj_resists(obj, 0, 0)`.
    // C: steal.c mdrop_special_objs
    pub fn mdrop_special_objs(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        for obj in self.minvent(mon) {
            if self.obj_resists(obj, 0, 0) || self.is_quest_artifact(obj) {
                if self.arena.actors[mon].coord.x != 0 {
                    self.mdrop_obj(mon, obj, false, events);
                } else {
                    // migrating monster not on map
                    self.extract_from_minvent(mon, obj, true, true, events);
                    self.rloco(obj, events);
                }
            }
        }
    }

    /// C `is_quest_artifact(obj)`: the artifact of the hero's own quest.
    // C: questpgr.c is_quest_artifact
    pub(crate) fn is_quest_artifact(&self, obj: ItemId) -> bool {
        let quest = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let art = super::detach::nemesis_artifact(quest.role_name);
        self.otyp(obj) == Some(art)
    }
}
