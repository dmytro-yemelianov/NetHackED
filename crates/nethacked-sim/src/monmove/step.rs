//! The monster's step (W2; C monmove.c `m_move`, `m_move_aggress`).

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_types::Coord;

use super::apparxy::isok;
use super::flags::{ALLOW_M, ALLOW_MDISP, ALLOW_ROCK, ALLOW_U, NOTONL};
use super::goal::Aim;
use crate::events::GameEvent;
use crate::mon_types::{DoorTools, MAttk, MMove, MTrap, MonSquare};
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::mtravel::RLOC_MSG;
use crate::mturn::post::{SEEN, SPOTTED};
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

/// C `MTSZ` (monst.h): how many squares of its own track a monster keeps.
const MTSZ: usize = 4;

/// What `m_move` hands to `postmov`: the start of the step, how the hero saw
/// it, and the monster's tools, as they are at that point.
#[derive(Debug, Clone, Copy)]
struct Step {
    mon: ActorId,
    /// `omx`, `omy`.
    from: Coord,
    /// C `seenflgs`: [`SEEN`] and [`SPOTTED`].
    seenflgs: u8,
    can: DoorTools,
}

impl SimulationWorld {
    /// C `m_move(mon, after)`: `mon` takes its step. It does not attack the
    /// hero: where it would, it stays (`MMOVE_NOTHING`) and knows where she is.
    // C: monmove.c m_move
    pub fn m_move(&mut self, mon: ActorId, after: bool, events: &mut Vec<GameEvent>) -> MMove {
        if let Some(stays) = self.does_not_move(mon, events) {
            return stays;
        }
        let m = &self.arena.actors[mon];
        let from = m.coord;
        let seenflgs = (if self.canseemon(m) { SEEN } else { 0 })
            | (if self.canspotmon(m) { SPOTTED } else { 0 });
        self.set_apparxy(mon);
        // mintrap() may have changed its type
        let rules = Arc::clone(&self.ruleset);
        let Some(ptr) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return MMove::Nothing;
        };
        let open = !(nohands(ptr) || verysmall(ptr));
        let m = &self.arena.actors[mon].mon;
        let mut step = Step {
            mon,
            from,
            seenflgs,
            can: DoorTools {
                tunnel: tunnels(ptr) && !self.is_rogue_level(),
                unlock: (open && self.monhaskey(mon, true)) || m.iswiz || is_rider(ptr),
                open,
            },
        };
        // a long worm goes to not_special
        let worm = self.arena.actors[mon].mon.wormno != 0;
        if !worm && self.arena.actors[mon].tameness > 0 {
            let mmoved = self.dog_move(mon, after, events);
            return self.after_step(step, mmoved, events);
        }
        if let Some(moved) = (!worm)
            .then(|| self.special_step(step, ptr, events))
            .flatten()
        {
            return moved;
        }
        // inside an engulfer the hero is out of reach of the others
        let flees = self.arena.actors[mon].is_fleeing;
        if self.plight.uswallow && !flees && self.plight.ustuck != Some(mon) {
            return MMove::Moved;
        }
        let mut aim = self.aim(mon, ptr);
        if self.looks_for_items(mon, &aim) && self.m_search_items(mon, &mut aim) {
            return self.after_step(step, MMove::Done, events);
        }
        step.can.tunnel = self.may_tunnel(mon, ptr);
        self.ordinary_step(step, ptr, aim, events)
    }

    /// The call of `postmov`.
    // C: monmove.c m_move
    fn after_step(&mut self, step: Step, mmoved: MMove, events: &mut Vec<GameEvent>) -> MMove {
        self.postmov(step.mon, step.from, mmoved, step.seenflgs, step.can, events)
    }

    /// The start of `m_move`: it is caught in a trap, eats, or stays in its
    /// hiding place. `None` when it may move.
    // C: monmove.c m_move
    fn does_not_move(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Option<MMove> {
        if self.arena.actors[mon].mon.mtrapped {
            match self.mintrap(mon, NO_TRAP_FLAGS, events) {
                MTrap::Killed => return Some(MMove::Died),
                MTrap::Caught => return Some(MMove::Nothing),
                _ => {}
            }
        }
        if self.arena.actors[mon].mon.meating != 0 {
            self.arena.actors[mon].mon.meating -= 1;
            if self.arena.actors[mon].mon.meating <= 0 {
                self.finish_meating(mon);
            }
            return Some(MMove::Done);
        }
        let pile = self.arena.items_at_floor(self.arena.actors[mon].coord);
        let hides = self.mdat(mon).is_some_and(hides_under)
            && pile
                .first()
                .is_some_and(|top| self.can_hide_under_obj(*top))
            && self.rn2(10) != 0;
        hides.then_some(MMove::Nothing)
    }

    /// The monsters with a way of their own: those that covet, shopkeepers,
    /// guards and priests, the mail daemon, tengu. `None` for the ordinary
    /// step.
    // C: monmove.c m_move
    fn special_step(
        &mut self,
        step: Step,
        ptr: &MonsterDef,
        events: &mut Vec<GameEvent>,
    ) -> Option<MMove> {
        let mon = step.mon;
        if is_covetous(ptr) {
            if let Some((intruder, goal)) = self.intruder(mon) {
                self.attack.bhitpos = Some(goal);
                self.attack.notonhead = self.arena.actors[intruder].coord != goal;
                let status = self.mattackm(mon, intruder, events);
                return Some(if status.contains(MAttk::AGR_DIED) {
                    MMove::Died
                } else {
                    self.after_step(step, MMove::Moved, events)
                });
            }
        }
        // likewise for shopkeeper, guard, or priest
        if let Some(moved) = self.keeper_step(step, events) {
            return Some(moved);
        }
        if ptr.id == Some(M::MAIL_DAEMON) {
            if !self.deaf() && self.canseemon(&self.arena.actors[mon]) {
                say(events, nethacked_i18n::Messages::mail_is_late(self.locale));
            }
            self.mongone(mon, events);
            return Some(MMove::Died);
        }
        // teleport if that lies in its nature
        let tengu = ptr.id == Some(M::TENGU) && self.rn2(5) == 0;
        if !tengu || self.arena.actors[mon].is_cancelled || self.tele_restrict(mon, events) {
            return None;
        }
        let m = &self.arena.actors[mon];
        if m.hp < 7 || m.is_peaceful || self.rn2(2) != 0 {
            self.rloc(mon, RLOC_MSG, events);
        } else {
            self.mnexto(mon, RLOC_MSG, events);
        }
        Some(self.after_step(step, MMove::Moved, events))
    }

    /// `m_move`'s shopkeeper, guard or priest, who moves by its own mover:
    /// `None` for any other monster and for a shopkeeper who follows the
    /// hero out of his shop (`-1`).
    // C: monmove.c m_move
    fn keeper_step(&mut self, step: Step, events: &mut Vec<GameEvent>) -> Option<MMove> {
        let (mon, m) = (step.mon, &self.arena.actors[step.mon].mon);
        let xm = if m.isshk {
            self.shk_move(mon, events)
        } else if m.isgd {
            self.gd_move(mon, events)
        } else if m.ispriest {
            self.pri_move(mon, events)
        } else {
            return None;
        };
        match xm {
            -2 => Some(MMove::Died),
            -1 => None, // shk follow hero outside shop
            // C's impossible() of another value falls through to 0
            xm => {
                let mmoved = if xm != 1 {
                    MMove::Nothing
                } else {
                    MMove::Moved
                };
                Some(self.after_step(step, mmoved, events))
            }
        }
    }

    /// The monster on the object that `mon` covets, or with it, if it is
    /// next to `mon`, and its square.
    // C: monmove.c m_move
    fn intruder(&self, mon: ActorId) -> Option<(ActorId, Coord)> {
        let m = &self.arena.actors[mon];
        let goal = isok(i32::from(m.mon.mgoal.x), i32::from(m.mon.mgoal.y))?;
        let intruder = self.m_at(goal).filter(|i| *i != mon)?;
        (dist2(m.coord, goal) <= 2).then_some((intruder, goal))
    }

    /// Where an ordinary monster goes: to or from where it takes the hero to
    /// be, along her track, or anywhere.
    // C: monmove.c m_move
    fn aim(&mut self, mon: ActorId, ptr: &MonsterDef) -> Aim {
        let m = &self.arena.actors[mon];
        let (om, flees) = (m.coord, m.is_fleeing);
        let mut aim = Aim {
            goal: self.mux(mon),
            appr: if flees { -1 } else { 1 },
            range: (0, 0),
        };
        if m.mon.mconf || self.engulfing_u(mon) {
            aim.appr = 0;
            return aim;
        }
        let should_see = self.couldsee(om)
            && (self.level.lit_at(aim.goal) || !self.level.lit_at(om))
            && dist2(om, aim.goal) <= 36;
        if self.wanders(mon, ptr, should_see) {
            aim.appr = 0;
        }
        if aim.appr == 1 && self.leppie_avoidance(mon) {
            aim.appr = -1;
        }
        // hostiles with a ranged weapon or attack try to stay away
        (aim.appr, aim.range) = self.m_balks_at_approaching(aim.appr, mon);
        if !should_see && self.can_track(ptr) {
            if let Some(track) = self.gettrack(om) {
                aim.goal = track;
            }
        }
        aim
    }

    /// Whether it goes nowhere in particular: it is blind, does not see the
    /// invisible, hidden or mimicking hero, is peaceful, or flutters.
    // C: monmove.c m_move
    fn wanders(&mut self, mon: ActorId, ptr: &MonsterDef, should_see: bool) -> bool {
        let m = &self.arena.actors[mon];
        let blind = !m.mon.mcansee;
        let peaceful = m.is_peaceful && !m.mon.isshk;
        let flutters = ptr.id == Some(M::STALKER) || ptr.glyph == 'B' || ptr.glyph == 'y';
        blind
            || (should_see && self.invis() && !perceives(ptr) && self.rn2(11) != 0)
            || self.hero_poses_as(None) // STRANGE_OBJECT
            || self.plight.uundetected
            || (self.hero_poses_as(Some(K::GOLD_PIECE)) && !likes_gold(ptr))
            || peaceful
            || (flutters && self.rn2(3) == 0)
    }

    /// C's `getitems`: it looks for objects unless it fights: it comes nearer
    /// and is in line for a missile of the hero.
    // C: monmove.c m_move
    fn looks_for_items(&mut self, mon: ActorId, aim: &Aim) -> bool {
        if self.arena.actors[mon].is_peaceful && self.rn2(10) != 0 {
            return false;
        }
        if self.is_rogue_level() {
            return false;
        }
        let range = match self.youmonst_data().is_some_and(throws_rocks) {
            true => 20,
            false => self.acurrstr() / 2 + 1,
        };
        let m_at = self.arena.actors[mon].coord;
        let in_line = self.lined_up(mon) && m_at.chebyshev_distance(self.mux(mon)) as i32 <= range;
        aim.appr != 1 || !in_line
    }

    /// The choice of a square and the move there.
    // C: monmove.c m_move
    fn ordinary_step(
        &mut self,
        step: Step,
        ptr: &MonsterDef,
        aim: Aim,
        events: &mut Vec<GameEvent>,
    ) -> MMove {
        let mon = step.mon;
        let flag = self.mon_allowflags(mon);
        let data = self.mfndpos(mon, flag);
        if data.is_empty() && !is_unicorn(ptr) {
            let saved = self.find_defensive(mon, true) && self.use_defensive(mon, events) != 0;
            return if saved { MMove::Done } else { MMove::NoMoves }; // monmove.c:1927
        }
        if let Some(to) = self.choose_square(mon, ptr, aim, &data) {
            if let Some(stays) = self.steps_to(step, to, events) {
                return stays;
            }
            return self.after_step(step, MMove::Moved, events);
        }
        if is_unicorn(ptr) && self.rn2(2) != 0 && !self.tele_restrict(mon, events) {
            self.rloc(mon, RLOC_MSG, events);
            return MMove::Moved;
        }
        // a long worm that failed to move drops the end of its tail
        if self.arena.actors[mon].mon.wormno != 0 {
            self.worm_nomove(mon); // C: monmove.c m_move
        }
        self.after_step(step, MMove::Nothing, events)
    }

    /// Monsters are shortsighted on some levels, for balance: whether a goal
    /// at the squared distance `dist` is too far for `mon`.
    // C: monmove.c m_move
    fn too_far_to_see(&mut self, mon: ActorId, dist: i64) -> bool {
        let m = &self.arena.actors[mon];
        if m.is_peaceful || !self.level.shortsighted {
            return false;
        }
        let sees = self.couldsee(m.coord);
        dist > if sees { 144 } else { 36 }
    }

    /// The square of `data` that the step goes to: the nearest to the goal or
    /// the farthest from it, or one by chance. The first that is allowed is
    /// taken even if it is worse than where `mon` is.
    // C: monmove.c m_move
    fn choose_square(
        &mut self,
        mon: ActorId,
        ptr: &MonsterDef,
        mut aim: Aim,
        data: &[MonSquare],
    ) -> Option<MonSquare> {
        let cnt = data.len();
        let jcnt = MTSZ.min(cnt.saturating_sub(1));
        let mut nidist = dist2(self.arena.actors[mon].coord, aim.goal);
        if aim.appr == 1 && self.too_far_to_see(mon, nidist) {
            aim.appr = 0;
        }
        // on a level without teleport a unicorn may not be able to keep off
        // the hero's lines (C's `avoid` is set when it can)
        let avoid = is_unicorn(ptr)
            && self.noteleport_level(mon)
            && data.iter().any(|s| s.info & NOTONL == 0);
        let better_with_displacing = self.should_displace(mon, data, aim.goal);
        let track = self.arena.actors[mon].mon.mtrack;
        let (mut chosen, mut chcnt) = (None, 0);
        for s in data {
            if (avoid && s.info & NOTONL != 0) || self.m_avoid_kicked_loc(mon, s.at) {
                continue;
            }
            let displaces = s.info & ALLOW_MDISP != 0 && s.info & ALLOW_M == 0;
            if displaces && !better_with_displacing && self.m_at(s.at).is_some() {
                continue;
            }
            let was_here = |j: &usize| {
                (i32::from(track[*j].x), i32::from(track[*j].y)) == (s.at.x as i32, s.at.y as i32)
            };
            if aim.appr != 0
                && (0..jcnt)
                    .filter(was_here)
                    .any(|j| self.rn2(4 * (cnt - j) as u32) != 0)
            {
                continue;
            }
            let ndist = dist2(s.at, aim.goal);
            let nearer = ndist < nidist;
            let better = match aim.appr {
                1 => nearer,
                -1 => !nearer,
                0 => {
                    chcnt += 1;
                    self.rn2(chcnt) == 0
                }
                _ => (ndist <= aim.range.0 && !nearer) || (ndist >= aim.range.1 && nearer),
            };
            if better || chosen.is_none() {
                nidist = ndist;
                chosen = Some(*s);
            }
        }
        chosen
    }

    /// The move to `to`: it digs with the right tool, attacks who is there or
    /// pushes it aside, breaks a boulder, or goes there. `None` when it went.
    // C: monmove.c m_move
    fn steps_to(
        &mut self,
        step: Step,
        to: MonSquare,
        events: &mut Vec<GameEvent>,
    ) -> Option<MMove> {
        let (mon, u) = (step.mon, self.hero_coord());
        if to.at != u && self.itsstuck(mon, events) {
            return Some(MMove::Done);
        }
        if self.m_digweapon_check(mon, to.at, events) {
            return Some(MMove::Done);
        }
        // it attacks the hero, or where it takes her to be, before all others
        let ni = if to.info & ALLOW_U != 0 {
            self.mux(mon)
        } else {
            to.at
        };
        if ni == u {
            let m = &mut self.arena.actors[mon].mon;
            (m.mux, m.muy) = (u.x as i16, u.y as i16);
            return Some(MMove::Nothing);
        }
        // it is confused, or takes the other for the hero's image
        if to.info & ALLOW_M != 0 || ni == self.mux(mon) {
            return Some(self.m_move_aggress(mon, ni, events));
        }
        if to.info & ALLOW_MDISP != 0 {
            return Some(self.pushes_aside(mon, ni, events));
        }
        if !self.m_in_out_region(mon, ni, events) {
            return Some(MMove::Done);
        }
        if to.info & ALLOW_ROCK != 0 && self.m_can_break_boulder(mon) {
            self.m_break_boulder(mon, ni, events);
            return Some(MMove::Done);
        }
        self.m_postmove_effect(mon, events);
        self.arena.actors[mon].coord = ni;
        self.msg_mon_movement(mon, step.from, events);
        // a long worm's new segment joins the head to the tail
        if self.arena.actors[mon].mon.wormno != 0 {
            self.worm_move(mon); // C: monmove.c m_move
        }
        self.maybe_unhide_at(ni, events);
        self.mon_track_add(mon, step.from);
        None
    }

    /// The step onto the square of a monster that gives way (`ALLOW_MDISP`).
    // C: monmove.c m_move
    fn pushes_aside(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) -> MMove {
        let Some(mtmp2) = self.m_at(at) else {
            return MMove::Done;
        };
        let mstatus = self.mdisplacem(mon, mtmp2, false, events);
        // if either dies, C says that mon has died
        if mstatus.contains(MAttk::AGR_DIED) || mstatus.contains(MAttk::DEF_DIED) {
            MMove::Died
        } else if mstatus.contains(MAttk::HIT) {
            MMove::Moved
        } else {
            MMove::Done
        }
    }

    /// C `m_move_aggress(mon, x, y)`: `mon` attacks the monster at `c`, if
    /// there is one, which may hit back. `MMOVE_DIED`, or `MMOVE_DONE`: it
    /// made its move.
    // C: monmove.c m_move_aggress
    pub fn m_move_aggress(&mut self, mon: ActorId, c: Coord, events: &mut Vec<GameEvent>) -> MMove {
        let Some(mtmp2) = self.m_at(c) else {
            return MMove::Done;
        };
        self.attack.bhitpos = Some(c);
        self.attack.notonhead = self.arena.actors[mtmp2].coord != c;
        let mstatus = self.mattackm(mon, mtmp2, events);
        let dead = self.arena.actors.get(mon).is_none_or(|m| m.is_dead);
        if mstatus.contains(MAttk::AGR_DIED) || dead {
            return MMove::Died;
        }
        let hit = mstatus.contains(MAttk::HIT) && !mstatus.contains(MAttk::DEF_DIED);
        // none is left to one knocked back, on this level or off it
        let movement = self.arena.actors.get(mtmp2).map_or(0, |m| m.movement);
        if hit && self.rn2(4) != 0 && movement > self.rn2(NORMAL_SPEED) as i32 {
            self.arena.actors[mtmp2].movement -= NORMAL_SPEED as i32;
            // the return attack: here mon is the defender
            self.attack.bhitpos = Some(self.arena.actors[mon].coord);
            self.attack.notonhead = false;
            let mstatus = self.mattackm(mtmp2, mon, events);
            if mstatus.contains(MAttk::DEF_DIED) {
                return MMove::Died;
            }
        }
        MMove::Done
    }
}
