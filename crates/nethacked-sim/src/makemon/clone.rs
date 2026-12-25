//! A monster that becomes two (C makemon.c `clone_mon`): a gremlin in water,
//! a pudding hit with iron, a long worm cut in two.

use crate::mvitals::G_EXTINCT;
use std::sync::Arc;

use nethacked_arena::{ActorId, MonState};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::peace::alignment_type;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `clone_mon(mon, x, y)`: another one like `mon`, at `at` or next to
    /// it (`None`: next to `mon`), with half of its hit points and none of
    /// its things. `None` when it is too weak, extinct or has no room.
    /// `mon_moving` is C's `svc.context.mon_moving`: the monsters' turn, when
    /// the hero's luck has no say.
    // C: makemon.c clone_mon
    pub fn clone_mon(
        &mut self,
        mon: ActorId,
        at: Option<Coord>,
        mon_moving: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let rules = Arc::clone(&self.ruleset);
        let old = self.arena.actors[mon].clone();
        let def = rules.monster_for_actor(&old)?;
        if old.hp <= 1 || def.id.is_some_and(|i| self.mvflags(i) & G_EXTINCT != 0) {
            return None;
        }
        let mut mm = at.unwrap_or(old.coord);
        if self.mon_at(mm).is_some() {
            mm = self.enexto(mm, def)?;
        }
        let mut new = old.clone();
        new.coord = mm;
        // the original keeps the odd point
        new.hp = old.hp / 2;
        self.arena.actors[mon].hp -= new.hp;
        new.mon = MonState {
            m_id: self.next_ident(),
            mundetected: false,
            mtrapped: false,
            mcloned: true,
            mw: None,
            isshk: false,
            isgd: false,
            ispriest: false,
            eshk: None,
            epri: None,
            egd: None,
            edog: None,
            emin: None,
            mcorpsenm: None,
            ..old.mon.clone()
        };
        let clone = self.arena.spawn_actor(new);
        self.mon_track_clear(clone);
        if old.mon.isshk && old.mon.mgivenname.is_none() {
            let name = self.shkname(mon);
            self.christen_monst(clone, &name);
        }
        self.not_all_stay_friends(mon, clone, mon_moving);
        let tameness = self.arena.actors[clone].tameness;
        if self.arena.actors[clone].mon.isminion {
            self.clone_emin(clone, old.mon.emin.clone());
        } else if tameness > 0 {
            // tamedog() does not tame a tame one again
            let m = &mut self.arena.actors[clone];
            (m.is_tame, m.tameness) = (false, 0);
            if self.tamedog(clone, None, false, events) {
                self.arena.actors[clone].mon.edog = old.mon.edog.clone();
            }
        }
        self.set_malign(clone);
        Some(clone)
    }

    /// The god of a minion's clone, a renegade when its peace and its god's
    /// alignment disagree with the hero's.
    // C: makemon.c clone_mon
    fn clone_emin(&mut self, clone: ActorId, emin: Option<nethacked_arena::Emin>) {
        self.newemin(clone);
        let us = alignment_type(self.hero_alignment());
        let m = &mut self.arena.actors[clone];
        let peaceful = m.is_peaceful;
        if let (Some(e), Some(old)) = (m.mon.emin.as_mut(), emin) {
            *e = old;
            e.renegade = (i32::from(e.min_align) != us) ^ !peaceful;
        }
    }

    /// A clone that the hero caused may be no pet or no friend of hers.
    // C: makemon.c clone_mon
    fn not_all_stay_friends(&mut self, mon: ActorId, clone: ActorId, mon_moving: bool) {
        let old = &self.arena.actors[mon];
        let (tame, peaceful) = (old.tameness > 0, old.is_peaceful);
        if mon_moving || !peaceful {
            return;
        }
        let stays = self.rn2((2 + self.luck()).max(2) as u32) != 0;
        let m = &mut self.arena.actors[clone];
        if !tame {
            m.is_peaceful = stays;
        } else if !stays {
            (m.is_tame, m.tameness) = (false, 0);
        }
    }
}
