//! The turn of a monster (T2; C monmove.c `dochugw`, `dochug`, `m_arrival`,
//! `disturb`).

use std::sync::Arc;

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::{can_teleport, is_covetous, is_mind_flayer, is_watch};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_types::{AttackType, Coord};

use super::flee::Reach;
use super::post::MON_FLOOR;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mgear::species::attacktype;
use crate::mon_types::MMove;
use crate::monmove::RLOC_MSG;
use crate::mtravel::{STRAT_ARRIVE, STRAT_WAITMASK};
use crate::props::effects::dist2;
use crate::question::MonsterStage;
use crate::world::SimulationWorld;
use nethacked_types::BOLT_LIM;

/// How the move of `dochug` went: C's `status` and `panicattk`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Moved {
    pub(super) status: MMove,
    pub(super) panicattk: bool,
}

impl SimulationWorld {
    /// C `dochugw(mon, chug)`: `dochug` when it moves (`chug`), and a
    /// threat that comes into view stops what the hero is busy with.
    // C: monmove.c dochugw
    pub fn dochugw(&mut self, mon: ActorId, chug: bool, events: &mut Vec<GameEvent>) {
        let Some(m) = self.arena.actors.get(mon) else {
            return;
        };
        let from = m.coord; // its location before dochug()
        let busy = self.moveloop.occupation.is_some();
        let already_saw_mon = chug && busy && self.canspotmon(m);
        let died = chug && self.dochug(mon, events);
        if let Some(r) = self.monster_resume() {
            r.chugw = Some((from, already_saw_mon)); // its question waits
            return;
        }
        self.dochugw_after(mon, from, already_saw_mon, died, events);
    }

    /// The end of C `dochugw`: a threat that came into view in the monster's
    /// turn stops what the hero is busy with.
    // C: monmove.c dochugw
    pub(crate) fn dochugw_after(
        &mut self,
        mon: ActorId,
        from: Coord,
        already_saw_mon: bool,
        died: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // the occupation as it is after the monster's turn
        let busy = self.moveloop.occupation.is_some();
        if !busy || died || self.arena.actors.get(mon).is_none_or(|m| m.hp == 0) {
            return;
        }
        if self.threat_comes_into_view(mon, from, already_saw_mon) {
            self.stop_occupation(events);
        }
    }

    /// C `dochugw`'s test: a hostile that can attack (any monster to a
    /// hallucinating hero) close enough, which she could not see before or
    /// saw too far away, and sees now; not helpless or scared of her square.
    // C: monmove.c dochugw
    fn threat_comes_into_view(&self, mon: ActorId, from: Coord, already_saw: bool) -> bool {
        let m = &self.arena.actors[mon];
        let u = self.hero_coord();
        let near = i64::from((BOLT_LIM + 1) * (BOLT_LIM + 1));
        (self.hallucination() || (!m.is_peaceful && !self.noattacks(m)))
            && dist2(m.coord, u) <= near
            && (!already_saw || !self.couldsee(from) || dist2(from, u) > near)
            && self.canspotmon(m)
            && self.couldsee(m.coord)
            && m.mon.mcanmove
            && !self.onscary(u, mon)
    }

    /// C `dochug(mon)`: its turn. True when it died.
    // C: monmove.c dochug
    pub(crate) fn dochug(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let rules = Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return false;
        };
        // PHASE ONE: Pre-movement adjustments
        if let Some(end) = self.before_moving(mon, mdat, events) {
            return end;
        }
        // PHASE TWO: Special Movements and Actions
        let reach = match self.special_actions(mon, mdat, events) {
            Ok(reach) => reach,
            Err(end) => return end,
        };
        // PHASE THREE: Now the actual movement phase
        let (moved, reach) = match self.movement_phase(mon, mdat, reach, events) {
            Ok(moved) => moved,
            Err(end) => return end,
        };
        // PHASE FOUR: Standard Attacks
        self.standard_attacks(mon, reach, moved, events)
    }

    /// Phase one: it arrives, waits, sleeps, wipes the engraving under it,
    /// shakes off confusion (`rn2(50)`) and stun (`rn2(10)`), teleports away
    /// in flight (`rn2(40)`), responds, regains courage (`rn2(25)`) or lets
    /// the hero go. `Some` ends the turn (true: it died).
    // not modelled: quest_stat_check, quest_talk of the leaders (the quest, M7)
    // C: monmove.c dochug
    fn before_moving(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        events: &mut Vec<GameEvent>,
    ) -> Option<bool> {
        if self.arena.actors[mon].mon.mstrategy & STRAT_ARRIVE != 0 {
            let res = self.m_arrival(mon);
            if res >= 0 {
                return Some(res == 1);
            }
        }
        // check for waitmask status change
        let m = &self.arena.actors[mon];
        if m.mon.mstrategy & STRAT_WAITFORU != 0 && (self.m_canseeu(mon) || m.hp < m.max_hp) {
            self.arena.actors[mon].mon.mstrategy &= !STRAT_WAITFORU;
        }
        let m = &self.arena.actors[mon];
        if !m.mon.mcanmove || m.mon.mstrategy & STRAT_WAITMASK != 0 {
            return Some(false); // other frozen monsters can't do anything
        }
        // there is a chance we will wake it
        if m.mon.msleeping && !self.disturb(mon, events) {
            return Some(false);
        }
        // not frozen or sleeping: wipe out texts written in the dust
        let at = self.arena.actors[mon].coord;
        events.extend(self.wipe_engr_at(at, 1, false));
        self.shakes_off(mon);
        if self.teleports_in_flight(mon, mdat, events) {
            return Some(false); // teleportation costs a turn
        }
        self.m_respond(mon, events);
        let m = &self.arena.actors[mon];
        if m.hp == 0 {
            return Some(true); // m_respond gaze can kill medusa
        }
        // fleeing monsters might regain courage
        if m.is_fleeing && m.mon.mfleetim == 0 && m.hp == m.max_hp && self.rn2(25) == 0 {
            self.arena.actors[mon].is_fleeing = false;
        }
        // cease conflict-induced swallow/grab if conflict has ended
        let m = &self.arena.actors[mon];
        if self.plight.ustuck == Some(mon) && m.is_peaceful && !m.mon.mconf && !self.conflict() {
            self.release_hero(mon, events);
            return Some(false);
        }
        None
    }

    /// Confused monsters get unconfused with small probability, stunned ones
    /// get un-stunned with larger probability.
    // C: monmove.c dochug
    fn shakes_off(&mut self, mon: ActorId) {
        if self.arena.actors[mon].mon.mconf && self.rn2(50) == 0 {
            self.arena.actors[mon].mon.mconf = false;
        }
        if self.arena.actors[mon].mon.mstun && self.rn2(10) == 0 {
            self.arena.actors[mon].mon.mstun = false;
        }
    }

    /// Some monsters teleport when they flee; a leprechaun may then hide its
    /// gold. True when it did, which costs its turn.
    // C: monmove.c dochug
    fn teleports_in_flight(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.arena.actors[mon].is_fleeing || self.rn2(40) != 0 {
            return false;
        }
        let iswiz = self.arena.actors[mon].mon.iswiz;
        if !can_teleport(mdat) || iswiz || self.noteleport_level(mon) {
            return false;
        }
        if self.rloc(mon, RLOC_MSG, events) {
            self.leppie_stash(mon, events);
        }
        true
    }

    /// Phase two: where it thinks the hero is, how near and how scared it
    /// is, its items, a demon's blackmail, the watch or a mind blast, and a
    /// weapon to wield. `Err` ends the turn (true: it died).
    // C: monmove.c dochug
    fn special_actions(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        events: &mut Vec<GameEvent>,
    ) -> Result<Reach, bool> {
        if is_covetous(mdat) {
            self.tactics(mon, events); // monmove.c:783

            // monmove.c:785; one that `mnexto` sent to limbo has left the arena
            if !matches!(self.arena.actors.get(mon), Some(m) if m.mon.mstate == 0) {
                return Err(false);
            }
        }
        self.set_apparxy(mon);
        let reach = self.distfleeck(mon, events);
        let used = if self.find_defensive(mon, false) {
            self.use_defensive(mon, events) // monmove.c:794
        } else if self.find_misc(mon) {
            self.use_misc(mon, events)
        } else {
            0
        };
        if used != 0 || self.demon_blackmail(mon, mdat, reach, events) {
            return Err(true);
        }
        if let Some(r) = self.monster_resume() {
            r.reach = Some((reach.inrange, reach.nearby, reach.scared)); // bribe asks
            return Err(false);
        }
        self.special_actions_rest(mon, mdat, reach, events)
    }

    /// Phase two after the blackmail: the watch or a mind blast, and a
    /// weapon to wield.
    // C: monmove.c dochug
    fn special_actions_rest(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        mut reach: Reach,
        events: &mut Vec<GameEvent>,
    ) -> Result<Reach, bool> {
        if is_watch(mdat) {
            self.watch_on_duty(mon, events);
        } else if is_mind_flayer(mdat) && self.rn2(20) == 0 {
            self.mind_blast(mon, events);
            self.set_apparxy(mon);
            reach = self.distfleeck(mon, events);
        }
        if self.wields_before_it_strikes(mon, mdat, reach, events) {
            return Err(false);
        }
        Ok(reach)
    }

    /// The rest of the turn of a monster that asked the hero a question,
    /// after the asking function returned `ret`. A bribe asked in phase two
    /// (`demon_talk`, monmove.c:823): paid off, the turn ends; else phase two
    /// goes on, then phases three and four. A seduction asked in `mattacku`,
    /// which C's `M_ATTK_AGR_DONE` has ended whatever the answer: the rest of
    /// phase four. True when it died (or was paid off).
    // C: monmove.c dochug
    pub(crate) fn dochug_resume(
        &mut self,
        mon: ActorId,
        stage: &MonsterStage,
        reach: Option<(bool, bool, bool)>,
        ret: i64,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some((inrange, nearby, scared)) = reach else {
            return false;
        };
        let reach = Reach {
            inrange,
            nearby,
            scared,
        };
        if !matches!(stage, MonsterStage::Bribe { .. }) {
            let alive = self.arena.actors.get(mon).is_some_and(|m| m.hp > 0);
            return alive && self.after_attacks(mon, reach, events);
        }
        let rules = Arc::clone(&self.ruleset);
        let mdat = self
            .arena
            .actors
            .get(mon)
            .and_then(|m| rules.monster_for_actor(m));
        let Some(mdat) = mdat.filter(|_| ret == 0) else {
            return true; // you paid it off
        };
        let reach = match self.special_actions_rest(mon, mdat, reach, events) {
            Ok(reach) => reach,
            Err(end) => return end,
        };
        let (moved, reach) = match self.movement_phase(mon, mdat, reach, events) {
            Ok(moved) => moved,
            Err(end) => return end,
        };
        self.standard_attacks(mon, reach, moved, events)
    }

    /// Phase three: a killer bee eats royal jelly, a cube digests; then,
    /// unless it is next to the hero and has nothing that holds it back, it
    /// moves. `Err` ends the turn (true: it died).
    // C: monmove.c dochug
    fn movement_phase(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        mut reach: Reach,
        events: &mut Vec<GameEvent>,
    ) -> Result<(Moved, Reach), bool> {
        let at = self.arena.actors[mon].coord;
        if mdat.id == Some(M::KILLER_BEE) {
            let pile = self.arena.items_at_floor(at).into_iter();
            if let Some(jelly) = pile
                .into_iter()
                .find(|o| self.otyp(*o) == Some(K::LUMP_OF_ROYAL_JELLY))
            {
                let res = self.bee_eat_jelly(mon, jelly, events);
                if res >= 0 {
                    return Err(res == 1);
                }
            }
        }
        if mdat.id == Some(M::GELATINOUS_CUBE) {
            let res = self.gelcube_digests(mon, events);
            if res >= 0 {
                return Err(res == 1);
            }
        }
        let mut moved = Moved {
            status: MMove::Nothing,
            panicattk: false,
        };
        if !self.may_step(mon, mdat, reach) {
            return Ok((moved, reach));
        }
        self.cast_undirected(mon, mdat, &mut moved, events); // monmove.c:890
        if moved.status == MMove::Nothing {
            moved.status = self.m_move(mon, false, events); // a cast bypasses m_move
        }
        let m = self.arena.actors.get(mon);
        if m.is_none_or(|m| m.mon.mstate != MON_FLOOR) {
            return Err(true);
        }
        if moved.status != MMove::Died {
            reach = self.distfleeck(mon, events); // recalc
        }
        self.after_m_move(mon, mdat, reach, moved, events)
            .map(|moved| (moved, reach))
    }

    /// What follows the step: a monster that could not move but is scared
    /// strikes; one that moved lets go of the hero when it wandered off, and
    /// strikes from afar only with a ranged attack or a weapon when it was
    /// not next to her. `Err` ends the turn (true: it died).
    // C: monmove.c dochug
    fn after_m_move(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        reach: Reach,
        mut moved: Moved,
        events: &mut Vec<GameEvent>,
    ) -> Result<Moved, bool> {
        match moved.status {
            _ if moved.status != MMove::Moved && self.guard_vanished(mon) => return Err(true),
            MMove::NoMoves => moved.panicattk = reach.scared,
            MMove::Nothing | MMove::Done => {}
            MMove::Died => return Err(true),
            MMove::Moved => {
                let at = self.arena.actors[mon].coord;
                let next2u = at.chebyshev_distance(self.hero_coord()) <= 1;
                if self.plight.ustuck == Some(mon) && !next2u {
                    self.unstuck(mon, events); // a confused grabber has wandered off
                }
                if self.grounded(mdat) {
                    self.disturb_buried_zombies(self.arena.actors[mon].coord);
                }
                let m = &self.arena.actors[mon].mon;
                if m.msleeping || !m.mcanmove {
                    return Err(false); // it stepped on a trap and fell asleep
                }
                // monsters can move and then shoot on same turn
                let ranged = |w: &mut Self| {
                    w.ranged_attk_available(mon)
                        || attacktype(mdat, AttackType::Weapon)
                        || w.find_offensive(mon) // monmove.c:945
                };
                if !reach.nearby && ranged(self) {
                    return Ok(moved);
                }
                // a monster that's digesting you can move at the same time
                if self.engulfing_u(mon) {
                    return Err(self.mattacku(mon, events));
                }
                return Err(false);
            }
        }
        Ok(moved)
    }

    /// Phase four: it attacks the hero if it can, one attack set per
    /// monster, unless it is done moving; then a vile one may insult her.
    /// True when it died.
    // not modelled: quest_talk (the quest, M7)
    // C: monmove.c dochug
    fn standard_attacks(
        &mut self,
        mon: ActorId,
        reach: Reach,
        moved: Moved,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let peaceful = self.arena.actors[mon].is_peaceful;
        let hostile = !peaceful || (self.conflict() && !self.resist_conflict(mon));
        if moved.status != MMove::Done && hostile {
            let ready = (reach.inrange && !reach.scared) || moved.panicattk;
            let hero_hp = self.arena.actors.get(self.player_id).map_or(0, |p| p.hp);
            if ready
                && !self.noattacks(&self.arena.actors[mon])
                && hero_hp > 0
                && self.mattacku(mon, events)
            {
                return true; // monster died (e.g. exploded)
            }
            if let Some(r) = self.monster_resume() {
                r.reach = Some((reach.inrange, reach.nearby, reach.scared)); // she asks
                return false;
            }
            return self.after_attacks(mon, reach, events);
        }
        self.cuss_at_her(mon, reach, events);
        false
    }

    /// The end of phase four after `mattacku`, also run when the hero has
    /// answered a monster's question: a long worm's tail, and a vile
    /// monster's curse.
    fn after_attacks(&mut self, mon: ActorId, reach: Reach, events: &mut Vec<GameEvent>) -> bool {
        if self.arena.actors[mon].mon.wormno != 0 && self.wormhitu(mon, events) {
            return true; // monmove.c:975
        }
        self.cuss_at_her(mon, reach, events);
        false
    }

    /// C `m_arrival(mon)`: a monster that just came to the level; nothing
    /// special happens. -1: go on.
    // C: monmove.c m_arrival
    fn m_arrival(&mut self, mon: ActorId) -> i32 {
        self.arena.actors[mon].mon.mstrategy &= !STRAT_ARRIVE; // always reset
        -1
    }

    /// C `disturb(mon)`: a sleeping monster wakes only in the hero's line of
    /// sight and within ten squares; stealth, an ettin (`rn2(10)`), a nymph,
    /// jabberwock or leprechaun (`rn2(50)`) and the rest (`rn2(7)`) draw
    /// only when the conditions before them hold. True when it woke.
    // C: monmove.c disturb
    fn disturb(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mon];
        let Some(ptr) = self.ruleset.monster_for_actor(m).cloned() else {
            return false;
        };
        if !self.couldsee(m.coord) || dist2(m.coord, self.hero_coord()) > 100 {
            return false;
        }
        if self.stealth() && !(ptr.id == Some(M::ETTIN) && self.rn2(10) != 0) {
            return false;
        }
        let deep_sleeper = ptr.glyph == 'n' || ptr.id == Some(M::JABBERWOCK) || ptr.glyph == 'l';
        if deep_sleeper && self.rn2(50) != 0 {
            return false;
        }
        let shape = self.arena.actors[mon].mon.m_ap_type;
        let wakes = self.aggravate_monster()
            || ptr.glyph == 'd'
            || ptr.glyph == '@'
            || (self.rn2(7) == 0 && !matches!(shape, MApType::Furniture | MApType::Object));
        if !wakes {
            return false;
        }
        let peaceful = self.arena.actors[mon].is_peaceful;
        self.wake_msg(mon, !peaceful, events);
        self.arena.actors[mon].mon.msleeping = false;
        true
    }
}
