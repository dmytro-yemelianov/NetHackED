//! What a monster carries falls (D1; C steal.c `relobj`, `mdrop_obj`,
//! `mdrop_special_objs`).
#![allow(clippy::ptr_arg)] // C's `events` vector

use nethacked_arena::{ActorId, ItemId};
use nethacked_i18n::{objnam, Messages};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `relobj(mon, show, is_pet)`: `mon` lets go of what it carries, one
    /// object after another, on its square.
    // C: steal.c relobj
    pub fn relobj(&mut self, mon: ActorId, _show: i32, is_pet: bool, events: &mut Vec<GameEvent>) {
        self.entered_stub("relobj");
        // not modelled: a vault guard's gold, which vanishes (M5c)
        if is_pet {
            // Pet drops its inventory (C's droppables logic is in dog_invent,
            // here we just drop what the pet carries).
            while let Some(&otmp) = self.minvent(mon).first() {
                self.mdrop_obj(mon, otmp, false, events);
            }
            return;
        }
        while let Some(&otmp) = self.minvent(mon).first() {
            self.mdrop_obj(mon, otmp, false, events);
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
        // not modelled: an owned saddle on a dead steed in a shop (M5c)
        if verbosely && self.cansee(at) {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_drops(&view, &obj_name, self.locale));
        }
        // not modelled: flooreffects, water, lava and pits under it (M6)
        self.place_object(obj, at);
        self.stackobj(obj, events);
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
                // not modelled: rloco of a migrating monster's, which is on no
                // map (M6)
                self.mdrop_obj(mon, obj, false, events);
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
