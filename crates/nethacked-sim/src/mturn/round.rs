//! The monsters' part of the round (T2; C mon.c `movemon`,
//! `movemon_singlemon`, `mcalcmove`, `mcalcdistress`, `m_calcdistress`,
//! monmove.c `mon_regen`).

use nethacked_arena::{ActorId, MApType, MSpeed};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{is_hider, regenerates};
use nethacked_data::props::intrinsic::I_SPECIAL;
use nethacked_types::BOLT_LIM;

use super::post::MON_FLOOR;
use crate::events::GameEvent;
use crate::mtravel::MON_MIGRATING;
use crate::props::effects::dist2;
use crate::turn_rest::TurnStage;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `movemon()`: every monster of a snapshot of `fmon` with a move left
    /// takes one. True when one of them still has a move (C's
    /// `somebody_can_move`).
    // not modelled: deferred_goto of a hero a monster sent to another level
    // (V1)
    // C: mon.c movemon
    pub(crate) fn movemon(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let mons = self.fmon();
        self.movemon_pass(mons, false, events)
    }

    /// The monsters of `movemon`'s pass after `asker`, which asked the hero
    /// a question in its turn (C's list goes on from its `nmon`).
    pub(crate) fn movemon_rest_of_pass(&self, asker: ActorId) -> Vec<ActorId> {
        let mons = self.fmon();
        let at = mons.iter().position(|m| *m == asker);
        at.map_or_else(Vec::new, |i| mons[i + 1..].to_vec())
    }

    /// C `movemon`'s loop over `mons`, with `somebody_can_move` as the pass
    /// left it. A monster that asks the hero a question stops it: C waits in
    /// the question ([`Self::answer_monster`] goes on).
    // C: mon.c movemon
    pub(crate) fn movemon_pass(
        &mut self,
        mons: Vec<ActorId>,
        mut somebody_can_move: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut mons = mons.into_iter();
        while let Some(mon) = mons.next() {
            // end monster movement early if the hero is gone, or about to
            // leave the level
            if !self.hero_in_play() || self.carry.goto.utotype != 0 {
                somebody_can_move = false;
                break;
            }
            self.movemon_singlemon(mon, &mut somebody_can_move, events);
            if let Some(r) = self.monster_resume() {
                r.somebody_can_move = somebody_can_move;
                return somebody_can_move;
            }
            if self.turn_asks() {
                self.turn_stops(TurnStage::Monsters {
                    left: mons.collect(),
                    can_move: somebody_can_move,
                });
                return somebody_can_move;
            }
        }
        if self.any_light_source() {
            self.vision.full_recalc = true; // in case a mon moved w/ a light source
        }
        // reset obj bypasses after last monster has moved
        if self.zapping.bypasses {
            self.clear_bypasses(events);
        }
        // remove dead monsters; a dead vault guard stays until his corridor
        // is gone
        self.dmonsfree();
        // a monster may have levelported the hero
        if self.goto_if_scheduled(events) {
            somebody_can_move = false; // the monsters of a new level wait
        }
        somebody_can_move
    }

    /// C `movemon_singlemon(mon)`: the dead and those off the map, the effect
    /// of every turn, its movement, the liquid, armor to put on, hiders and
    /// eels, a fight under conflict, then its turn.
    // C: mon.c movemon_singlemon
    fn movemon_singlemon(
        &mut self,
        mon: ActorId,
        somebody_can_move: &mut bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(m) = self.arena.actors.get(mon) else {
            return;
        };
        // a vault guard parked at <0,0>, live or dead, whose corridor may
        // still be on the map: gd_move once a turn, and no other move
        if m.mon.isgd && m.coord.x == 0 && m.mon.mstate & MON_MIGRATING == 0 {
            let moves = self.scheduler.turn as i64;
            if moves > m.mon.mlstmv {
                let _ = self.gd_move(mon, events);
                if let Some(m) = self.arena.actors.get_mut(mon) {
                    m.mon.mlstmv = moves;
                }
            }
            if let Some(m) = self.arena.actors.get_mut(mon) {
                m.movement = 0;
            }
            return;
        }
        if m.hp == 0 || m.is_dead || m.mon.mstate != MON_FLOOR {
            self.arena.actors[mon].movement = 0;
            return;
        }
        self.m_everyturn_effect(mon, events);
        let m = &mut self.arena.actors[mon];
        let speed = NORMAL_SPEED as i32;
        if m.movement < speed {
            return;
        }
        m.movement -= speed;
        if m.movement >= speed {
            *somebody_can_move = true;
        }
        if self.vision.full_recalc {
            self.vision_recalc(); // vision!
            self.newsym_monsters_in_view(); // before the Planes' clouds move
        }
        // reset obj bypasses before next monster moves
        if self.zapping.bypasses {
            self.clear_bypasses(events);
        }
        if self.minliquid(mon, true, events) || self.puts_on_gear(mon, events) {
            return;
        }
        if self.stays_hidden(mon, events) {
            return;
        }
        // fightm must be last: the monster may have died
        if self.fights_in_conflict(mon, events) {
            return;
        }
        self.dochugw(mon, true, events);
    }

    /// Under conflict a monster that sees the hero, where she sees it and
    /// within `BOLT_LIM`, fights its neighbour (`fightm`). Conflict does not
    /// take effect in the first round: a monster that steps into the area
    /// gets to swing at the hero. True when it attacked (it may have died).
    // C: mon.c movemon_singlemon
    fn fights_in_conflict(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mon];
        if !self.conflict() || m.mon.iswiz || !self.m_canseeu(mon) {
            return false;
        }
        let at = m.coord;
        let near = dist2(at, self.hero_coord()) <= i64::from(BOLT_LIM * BOLT_LIM);
        self.cansee(at) && near && self.fightm(mon, events)
    }

    /// After losing equipment it tries to put on a replacement; a hostile
    /// only when it takes the hero to be farther than three squares. True
    /// when that is its move.
    // C: mon.c movemon_singlemon
    fn puts_on_gear(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mon];
        if m.mon.misc_worn_check & I_SPECIAL == 0 {
            return false;
        }
        let far = crate::props::effects::dist2(m.coord, self.mux(mon)) > 3 * 3;
        if !(m.is_peaceful || m.is_tame || far) {
            return false;
        }
        let m = &mut self.arena.actors[mon];
        m.mon.misc_worn_check &= !I_SPECIAL;
        let oldworn = m.mon.misc_worn_check;
        self.m_dowear(mon, false, events);
        let m = &self.arena.actors[mon];
        m.mon.misc_worn_check != oldworn || !m.mon.mcanmove
    }

    /// Unwatched mimics and piercers may hide again; an eel out of the
    /// hero's sight may go under. True when it stays where it hides.
    // C: mon.c movemon_singlemon
    fn stays_hidden(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let Some(ptr) = self.mdat(mon) else {
            return false;
        };
        let (hider, eel) = (is_hider(ptr), ptr.glyph == ';');
        if hider {
            if self.restrap(mon) {
                return true;
            }
            let m = &self.arena.actors[mon].mon;
            return matches!(m.m_ap_type, MApType::Furniture | MApType::Object) || m.mundetected;
        }
        let m = &self.arena.actors[mon];
        let next2u = m.coord.chebyshev_distance(self.hero_coord()) <= 1;
        if eel
            && !m.mon.mundetected
            && (m.is_fleeing || !next2u)
            && !self.canseemon(m)
            && self.rn2(4) == 0
        {
            return self.hideunder(mon, events);
        }
        false
    }

    /// C `mcalcmove(mon, m_moving)`: the monster's movement for a turn, from
    /// its species' speed, slowed or hasted; for a new turn (`m_moving`) it
    /// is rounded to a multiple of `NORMAL_SPEED` by `rn2(12)`.
    // C: mon.c mcalcmove
    pub fn mcalcmove(&mut self, mon: ActorId, m_moving: bool) -> u32 {
        let base = self.mdat(mon).map_or(0, |d| d.speed);
        let mmove = match self.arena.actors[mon].mon.mspeed {
            // slow-monster effects work better against faster monsters
            MSpeed::Slow if base < NORMAL_SPEED => (2 * base + 1) / 3,
            MSpeed::Slow => 4 + base / 3,
            MSpeed::Fast => (4 * base).div_ceil(3), // C's (4 * mmove + 2) / 3
            MSpeed::Normal => base,
        };
        if !m_moving {
            return mmove;
        }
        // average movement is 1.50 times normal
        let gallops = self.is_usteed(mon) && self.hero.ugallop != 0 && self.move_ctx.mv;
        let mmove = match gallops {
            true if self.rn2(2) != 0 => 4 * mmove / 3,
            true => 5 * mmove / 3,
            false => mmove,
        };
        let adj = mmove % NORMAL_SPEED;
        let rounded = mmove - adj;
        if self.rn2(NORMAL_SPEED) < adj {
            rounded + NORMAL_SPEED
        } else {
            rounded
        }
    }

    /// C `mcalcdistress()`: what happens to every living monster once a
    /// turn.
    // C: mon.c mcalcdistress
    pub(crate) fn mcalcdistress(&mut self, events: &mut Vec<GameEvent>) {
        for mon in self.fmon() {
            let alive = self
                .arena
                .actors
                .get(mon)
                .is_some_and(|m| m.hp > 0 && !m.is_dead);
            if alive {
                self.m_calcdistress(mon, events);
            }
        }
    }

    /// C `m_calcdistress(mon)`: one that never moves is checked for water
    /// and lava; then it regenerates, may change shape, and its blindness,
    /// paralysis and flight run down by one.
    // not modelled: mlstmv
    // C: mon.c m_calcdistress
    fn m_calcdistress(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.mdat(mon).is_some_and(|d| d.speed == 0) {
            if self.vision.full_recalc {
                self.vision_recalc();
            }
            // C clears mon_moving before mcalcdistress: a death here is the
            // hero's (xkilled)
            if self.minliquid(mon, false, events) {
                return;
            }
        }
        self.mon_regen(mon, false);
        if self.arena.actors[mon].mon.cham.is_some() {
            self.decide_to_shapeshift(mon, events);
        }
        self.were_change(mon, events); // mon.c:1198
        let Some(m) = self.arena.actors.get_mut(mon) else {
            return;
        };
        let s = &mut m.mon;
        if s.mblinded > 0 {
            s.mblinded -= 1;
            s.mcansee |= s.mblinded == 0;
        }
        if s.mfrozen > 0 {
            s.mfrozen -= 1;
            s.mcanmove |= s.mfrozen == 0;
        }
        if s.mfleetim > 0 {
            s.mfleetim -= 1;
            if s.mfleetim == 0 {
                m.is_fleeing = false;
            }
        }
    }

    /// C `mon_regen(mon, digest_meal)`: a point every twentieth turn or each
    /// turn for one that regenerates; the special attack comes nearer; a meal
    /// is digested.
    // C: monmove.c mon_regen
    pub fn mon_regen(&mut self, mon: ActorId, digest_meal: bool) {
        if self.scheduler.turn % 20 == 0 || self.mdat(mon).is_some_and(regenerates) {
            self.healmon(mon, 1, 0);
        }
        let m = &mut self.arena.actors[mon];
        m.mspec_used = m.mspec_used.saturating_sub(1);
        if digest_meal && m.mon.meating != 0 {
            m.mon.meating -= 1;
            if m.mon.meating <= 0 {
                self.finish_meating(mon);
            }
        }
    }
}
