//! The turn of a monster (T2; C monmove.c `dochugw`, `dochug`, `m_arrival`,
//! `disturb`).

use std::sync::Arc;

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::{can_teleport, is_mind_flayer, is_wanderer, is_watch};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Skill};
use nethacked_types::{AttackType, Coord};

use super::flee::Reach;
use super::post::MON_FLOOR;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mtravel::{STRAT_ARRIVE, STRAT_WAITMASK};
use crate::mgear::species::attacktype;
use crate::mgear::{NEED_HTH_WEAPON, NEED_WEAPON};
use crate::mon_types::MMove;
use crate::monmove::RLOC_MSG;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;
use nethacked_types::BOLT_LIM;

/// How the move of `dochug` went: C's `status` and `panicattk`.
#[derive(Debug, Clone, Copy)]
struct Moved {
    status: MMove,
    panicattk: bool,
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
    // not modelled: quest_stat_check, quest_talk of the leaders (M5c)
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
        // not modelled: noteleport_level's demon court and stronghold (M6)
        if !self.arena.actors[mon].is_fleeing || self.rn2(40) != 0 {
            return false;
        }
        let iswiz = self.arena.actors[mon].mon.iswiz;
        if !can_teleport(mdat) || iswiz || self.level.no_teleport {
            return false;
        }
        if self.rloc(mon, RLOC_MSG, events) {
            self.leppie_stash(mon, events);
        }
        true
    }

    /// Phase two: where it thinks the hero is, how near and how scared it
    /// is, its items, the watch or a mind blast, and a weapon to wield.
    /// `Err` ends the turn (true: it died).
    // not modelled: tactics of the covetous, use_defensive and use_misc of
    // what find_defensive and find_misc found (M5b); demons that ask for
    // money (MS_BRIBE, M5c)
    // C: monmove.c dochug
    fn special_actions(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        events: &mut Vec<GameEvent>,
    ) -> Result<Reach, bool> {
        self.set_apparxy(mon);
        let mut reach = self.distfleeck(mon, events);
        if !self.find_defensive(mon, false) {
            self.find_misc(mon);
        }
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

    /// Near the hero, within distance 8 of where it thinks she is, it wields
    /// the weapon it wants; that costs the move. Not a pick that would keep
    /// a scared monster switching, nor in a trap when it has a missile.
    // C: monmove.c dochug
    fn wields_before_it_strikes(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        reach: Reach,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &self.arena.actors[mon];
        let close = dist2(m.coord, self.mux(mon)) <= 8;
        if (m.is_peaceful && !self.conflict()) || !reach.inrange || !close {
            return false;
        }
        if !attacktype(mdat, AttackType::Weapon) {
            return false;
        }
        let pick = m.mon.mw.is_some_and(|w| self.is_tool_of(w, Skill::PickAxe));
        if (reach.scared && pick) || m.mon.weapon_check != NEED_WEAPON {
            return false;
        }
        if m.mon.mtrapped && !reach.nearby && self.select_rwep(mon).0.is_some() {
            return false;
        }
        self.arena.actors[mon].mon.weapon_check = NEED_HTH_WEAPON;
        self.mon_wield_item(mon, events)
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
        // not modelled: castmu of an undirected spell before the step (M5b)
        moved.status = self.m_move(mon, false, events);
        if self
            .arena
            .actors
            .get(mon)
            .is_none_or(|m| m.mon.mstate != MON_FLOOR)
        {
            return Err(true);
        }
        if moved.status != MMove::Died {
            reach = self.distfleeck(mon, events); // recalc
        }
        self.after_m_move(mon, mdat, reach, moved, events)
            .map(|moved| (moved, reach))
    }

    /// C's condition of a step: it is not next to the hero, flees, is scared,
    /// confused or stunned, invisible (`rn2(3)`), a leprechaun after gold
    /// (`rn2(2)`), a wanderer (`rn2(4)`), blind (`rn2(4)`), or peaceful; the
    /// draws come from left to right and stop at the first that holds.
    // C: monmove.c dochug
    fn may_step(&mut self, mon: ActorId, mdat: &MonsterDef, reach: Reach) -> bool {
        let m = &self.arena.actors[mon];
        if !reach.nearby || m.is_fleeing || reach.scared || m.mon.mconf || m.mon.mstun {
            return true;
        }
        if m.mon.minvis && self.rn2(3) == 0 {
            return true;
        }
        if mdat.glyph == 'l' && self.findgold(self.player_id).is_none() {
            let m_gold = self.findgold(mon).is_some();
            if m_gold || self.rn2(2) != 0 {
                return true;
            }
        }
        if is_wanderer(mdat) && self.rn2(4) == 0 {
            return true;
        }
        let m = &self.arena.actors[mon];
        if self.conflict() && !m.mon.iswiz {
            return true;
        }
        if !m.mon.mcansee && self.rn2(4) == 0 {
            return true;
        }
        self.arena.actors[mon].is_peaceful
    }

    /// What follows the step: a monster that could not move but is scared
    /// strikes; one that moved lets go of the hero when it wandered off, and
    /// strikes from afar only with a ranged attack or a weapon when it was
    /// not next to her. `Err` ends the turn (true: it died).
    // not modelled: a vault guard that vanished (M5c); disturb_buried_zombies
    // (M6); find_offensive (M5b)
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
            MMove::NoMoves => moved.panicattk = reach.scared,
            MMove::Nothing | MMove::Done => {}
            MMove::Died => return Err(true),
            MMove::Moved => {
                let m = &self.arena.actors[mon];
                let next2u = m.coord.chebyshev_distance(self.hero_coord()) <= 1;
                if self.plight.ustuck == Some(mon) && !next2u {
                    self.unstuck(mon, events); // a confused grabber has wandered off
                }
                let m = &self.arena.actors[mon].mon;
                if m.msleeping || !m.mcanmove {
                    return Err(false); // it stepped on a trap and fell asleep
                }
                // monsters can move and then shoot on same turn
                let ranged = |w: &mut Self| {
                    w.ranged_attk_available(mon) || attacktype(mdat, AttackType::Weapon)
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
    /// monster. True when it died.
    // not modelled: wormhitu of a long worm's tail (M5b); quest_talk (M5c);
    // cuss, the insults of a vile monster (M5c)
    // C: monmove.c dochug
    fn standard_attacks(
        &mut self,
        mon: ActorId,
        reach: Reach,
        moved: Moved,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if moved.status == MMove::Done {
            return false;
        }
        let peaceful = self.arena.actors[mon].is_peaceful;
        if peaceful && (!self.conflict() || self.resist_conflict(mon)) {
            return false;
        }
        let ready = (reach.inrange && !reach.scared) || moved.panicattk;
        let hero_hp = self.arena.actors.get(self.player_id).map_or(0, |p| p.hp);
        if ready
            && !self.noattacks(&self.arena.actors[mon])
            && hero_hp > 0
            && self.mattacku(mon, events)
        {
            return true; // monster died (e.g. exploded)
        }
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
