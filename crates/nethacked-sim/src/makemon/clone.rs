//! A monster that becomes two (C makemon.c `clone_mon`): a gremlin in water,
//! a pudding hit with iron, a long worm cut in two.

use std::sync::Arc;

use nethacked_arena::{ActorId, MonState};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `clone_mon(mon, x, y)`: another one like `mon`, at `at` or next to
    /// it (`None`: next to `mon`), with half of its hit points and none of
    /// its things. `None` when it is too weak, extinct or has no room.
    /// `mon_moving` is C's `svc.context.mon_moving`: the monsters' turn, when
    /// the hero's luck has no say.
    // not modelled: C `emin` of a minion (M5b) and a shopkeeper's name (M5c)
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
        if old.hp <= 1 || def.id.is_some_and(|i| self.extinct.contains(&i)) {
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
            edog: None,
            mcorpsenm: None,
            ..old.mon.clone()
        };
        let clone = self.arena.spawn_actor(new);
        self.mon_track_clear(clone);
        self.not_all_stay_friends(mon, clone, mon_moving);
        let tameness = self.arena.actors[clone].tameness;
        if tameness > 0 && !self.arena.actors[clone].mon.isminion {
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

    /// A clone that the hero caused may be no pet or no friend of hers.
    // C: makemon.c clone_mon
    fn not_all_stay_friends(&mut self, mon: ActorId, clone: ActorId, mon_moving: bool) {
        let old = &self.arena.actors[mon];
        let (tame, peaceful) = (old.tameness > 0, old.is_peaceful);
        if mon_moving || !peaceful {
            return;
        }
        let stays = self.rn2((2 + self.player_luck).max(2) as u32) != 0;
        let m = &mut self.arena.actors[clone];
        if !tame {
            m.is_peaceful = stays;
        } else if !stays {
            (m.is_tame, m.tameness) = (false, 0);
        }
    }
}
