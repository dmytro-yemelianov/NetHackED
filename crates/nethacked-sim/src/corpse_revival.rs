//! The troll or the Rider that gets up again (C do.c `revive_mon`, zap.c
//! `revive` and `montraits`), when its corpse's timer runs out.

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation, ItemRecord, MonState};
use nethacked_data::corpses::CorpseDefinition;
use nethacked_data::mondata::{is_displacer, is_rider};
use nethacked_data::monsters::DamageType;
use nethacked_types::Coord;

use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{Bumped, Messages};

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::monmove::aggress::zombie_form;
use crate::mtravel::RLOC_NOMSG;
use crate::props::effects::dist2;
use crate::world::say;
use crate::{ObjectTimerKind, ObjectTimerTarget, SimulationWorld};

mod lines;
pub(crate) mod revive;
mod unturn;

/// What every creature that returns from the dead is made with.
const REVIVED: MmFlags =
    MmFlags(MmFlags::NO_MINVENT.0 | MmFlags::NOWAIT.0 | MmFlags::NOMSG.0 | MmFlags::NOCOUNTBIRTH.0);

impl SimulationWorld {
    /// C `revive_mon(body)`: the timer of the corpse `id` ran out. The dead
    /// one revives, or else its corpse rots away; a Rider's usually tries
    /// again.
    // C: do.c revive_mon
    pub(crate) fn revive_mon(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        let Some(item) = self.arena.items.get(id).filter(|i| i.is_corpse()) else {
            return;
        };
        let CorpseDefinition::Owned(body) = self.ruleset.corpse_body_definition(item) else {
            return; // a corpse without a species has no such timer
        };
        let (rider, displacer) = (is_rider(body), is_displacer(body));
        if let (true, &ItemLocation::Floor(at)) = (displacer, &item.location) {
            self.bump_for_corpse(at, events);
        }
        // if we succeed, the corpse is gone
        if self.revive_corpse(id, events) {
            return;
        }
        let target = ObjectTimerTarget::Active(id);
        if rider && self.rn2(99) != 0 {
            // Rider usually tries again
            let when = self.rider_revival_time(id, true) as u64;
            if !self.obj_has_timer(id, ObjectTimerKind::ReviveMonster) {
                self.start_object_timer(target, ObjectTimerKind::ReviveMonster, when)
                    .expect("a Rider's next try fits the world clock");
            }
            return;
        }
        // rot this corpse away
        if !self.obj_has_timer(id, ObjectTimerKind::RotCorpse) {
            say(events, Messages::less_hassled(rider, self.locale));
        }
        let age = i64::from(self.arena.items[id].corpse_age);
        let when = (i64::from(self.d(5, 50)) - age).max(1) as u64;
        if !self.obj_has_timer(id, ObjectTimerKind::RotCorpse) {
            self.start_object_timer(target, ObjectTimerKind::RotCorpse, when)
                .expect("revival rot deadline fits");
        }
    }

    /// The corpse of a Rider or another displacer at `at` bumps the monster
    /// there out of its way.
    // C: part of revive_mon (do.c)
    fn bump_for_corpse(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let stasis = self.level.flags.stasis_until >= self.scheduler.turn as i64;
        let Some(mtmp) = self.m_at(at).filter(|_| !stasis) else {
            return;
        };
        let notice_it = self.canseemon(&self.arena.actors[mtmp]); // before rloc()
        let monname = monnam_cap(&self.monster_view(mtmp), self.locale);
        if !self.rloc(mtmp, RLOC_NOMSG, events) {
            return;
        }
        let seen = self.canseemon(&self.arena.actors[mtmp]);
        let far = dist2(self.arena.actors[mtmp].coord, at) > 2;
        let (who, how) = match (notice_it, seen) {
            (true, false) => (monname, Bumped::Vanishes),
            (false, true) => {
                let view = self.monster_view(mtmp); // not pre-rloc monname
                (monnam_cap(&view, self.locale), Bumped::Appears)
            }
            (true, true) if far => (monname, Bumped::Teleports),
            _ => return,
        };
        say(events, &Messages::bumped_by_corpse(&who, how, self.locale));
    }

    /// C `zombify_mon(body)`: the corpse `id` gets up as a zombie, or rots
    /// away.
    // C: do.c zombify_mon
    pub(crate) fn zombify_mon(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        let form = self.corpsenm(id).and_then(|m| {
            let zmon = zombie_form(&self.ruleset.monsters[m])?;
            self.species_index(zmon)
        });
        let Some(zmon) = form.filter(|&m| !self.is_genod(m)) else {
            self.rot_corpse(id, events);
            return;
        };
        let item = &mut self.arena.items[id];
        item.obj.free_omid();
        item.saved_monster_traits = None; // C free_omonst
        self.set_corpsenm(id, Some(zmon), self.birthplace());
        self.revive_mon(id, events);
    }

    /// C `montraits(obj, cc, adjacentok)`: the very creature that died, healed
    /// and whole, in the place of a new one of its species at `at`, or next to
    /// it if `adjacentok`.
    // C: zap.c montraits
    pub(crate) fn montraits(
        &mut self,
        corpse: &ItemRecord,
        species: Mndx,
        (at, adjacentok): (Coord, bool),
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let mut old = corpse.saved_monster_traits.as_ref()?.actor.clone();
        if old.max_hp == 0 {
            return None;
        }
        let near = match adjacentok {
            true => MmFlags::ADJACENTOK,
            false => MmFlags::NONE,
        };
        let flags = REVIVED | MmFlags::NOTAIL | near;
        let new = self.makemon(Some(species), Some(at), flags, events)?;
        let rules = Arc::clone(&self.ruleset);
        let def = &rules.monsters[species];
        // a drained one may get some of its levels back
        if self.arena.actors[new].level < def.level {
            let level = self.rnd(def.level + 1);
            if level > self.arena.actors[new].level {
                while self.arena.actors[new].level < level {
                    self.arena.actors[new].level += 1;
                    let gain = self.monhp_per_lvl(new);
                    self.arena.actors[new].max_hp += gain;
                }
                old.level = level;
            }
        }
        let made = &self.arena.actors[new];
        old.max_hp = old.max_hp.max(made.max_hp);
        old.hp = old.max_hp;
        old.coord = made.coord;
        old.is_dead = false;
        old.is_fleeing = made.is_fleeing;
        old.mon = mon_state_of_revived(&old.mon, &made.mon);
        // most that were cancelled are so no more
        let seduces = |ad| matches!(ad, DamageType::Seduce | DamageType::SeduceSex);
        old.is_cancelled &= def.attacks.iter().any(|a| seduces(a.ad));
        old.intrinsics.blind = false;
        self.arena.actors[new] = old;
        // might be bringing the quest leader back to life
        if self.is_quest_leader(self.arena.actors[new].mon.m_id) {
            self.quest_state.leader_is_dead = false;
        }
        if self.arena.actors[new].mon.isshk {
            self.replshk(new, new); // C replmon: he is his shop's resident again
        }
        // in case protection from shape changers is different now than it was
        // when the traits were stored
        self.restore_cham(new, events);
        Some(new)
    }
}

/// What C `montraits` leaves of the dead one's state `old`, with the place and
/// number of `new`.
// C: zap.c montraits
fn mon_state_of_revived(old: &MonState, new: &MonState) -> MonState {
    MonState {
        birth: new.birth,
        m_id: new.m_id,
        mux: new.mux,
        muy: new.muy,
        mw: new.mw,
        wormno: new.wormno,
        misc_worn_check: new.misc_worn_check,
        weapon_check: new.weapon_check,
        mtrapseen: new.mtrapseen,
        mundetected: new.mundetected,
        mfleetim: new.mfleetim,
        mlstmv: new.mlstmv,
        m_ap_type: new.m_ap_type,
        m_ap_dknown: new.m_ap_dknown,
        mrevived: true,
        mavenge: false,
        meating: 0,
        mtrapped: false,
        mleashed: false,
        msleeping: false,
        mfrozen: 0,
        mcanmove: true,
        mcansee: true,
        mblinded: 0,
        mstun: false,
        mconf: false,
        ..old.clone()
    }
}
