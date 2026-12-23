//! Whom a pet shoots at (P3; C dogmove.c `find_targ`, `find_friends`,
//! `score_targ`, `best_target`, `pet_ranged_attk`).
//!
//! `mattackm` aims by C's `gb.bhitpos` and `gn.notonhead`. Not modelled: a
//! quest leader's anger (M7); the Astral Plane's priests (M8).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{haseyes, is_vampire, perceives};
use nethacked_data::MonsterSound as Ms;
use nethacked_types::{AttackType, BranchId};

use crate::events::GameEvent;
use crate::mon_types::{MAttk, MMove};
use crate::monmove::isok;
use crate::world::SimulationWorld;

/// C `DOG_HUNGRY` (dogmove.c:10): turns past `hungrytime` until a pet is
/// hungry.
const DOG_HUNGRY: i64 = 300;

/// C `best_target`'s first `bestscore`, below every score.
const NO_SCORE: i64 = -40_000;

/// How far a pet looks for a target (C's 7 of `best_target`), and how far
/// beyond the target it looks for a friend (C's 15 of `score_targ`).
const TARGET_RANGE: i32 = 7;
const FRIEND_RANGE: i32 = 15;

/// C `sgn(b - a)`: the step from `a` towards `b` on one axis.
fn sgn(a: usize, b: usize) -> i32 {
    (b as i32 - a as i32).signum()
}

impl SimulationWorld {
    /// C `find_targ(mon, dx, dy, maxdist)`: the first monster that `mon`
    /// sees on its line in the direction (`dx`, `dy`), at most `maxdist`
    /// squares away. The walk stops off the map, where it cannot see, and at
    /// the square where it takes the hero to be (the hero is the target). One
    /// that is invisible to it or hidden is taken not to be there.
    // C: dogmove.c find_targ
    pub fn find_targ(&self, mon: ActorId, dx: i32, dy: i32, maxdist: i32) -> Option<ActorId> {
        let m = &self.arena.actors[mon];
        let (mut curx, mut cury) = (m.coord.x as i32, m.coord.y as i32);
        let thinks = (i32::from(m.mon.mux), i32::from(m.mon.muy));
        let sees_invisible = self.mdat(mon).is_some_and(perceives);
        for _ in 0..maxdist {
            curx += dx;
            cury += dy;
            let c = isok(curx, cury)?;
            // C's FIXME: a wall, door or boulder does not end the walk here
            if !self.m_cansee(mon, c) {
                return None; // it cannot see this far
            }
            if (curx, cury) == thinks {
                return Some(self.player_id);
            }
            if let Some(targ) = self.m_at(c) {
                let t = &self.arena.actors[targ];
                // if a long worm, only accept the head as a target
                if (!t.mon.minvis || sees_invisible) && !t.mon.mundetected && t.coord == c {
                    return Some(targ);
                }
            }
        }
        None
    }

    /// C `find_friends(mon, mtarg, maxdist)`: on the line from `mon` through
    /// `mtarg`, beyond it, while `mon` sees and at most `maxdist` squares
    /// away: the square where it takes the hero to be, a pet it sees, or a
    /// quest leader or guardian (always seen).
    // C: dogmove.c find_friends
    pub fn find_friends(&self, mon: ActorId, mtarg: ActorId, maxdist: i32) -> bool {
        let (m, t) = (&self.arena.actors[mon], &self.arena.actors[mtarg]);
        let (dx, dy) = (sgn(m.coord.x, t.coord.x), sgn(m.coord.y, t.coord.y));
        let (mut curx, mut cury) = (t.coord.x as i32, t.coord.y as i32);
        let thinks = (i32::from(m.mon.mux), i32::from(m.mon.muy));
        let sees_invisible = self.mdat(mon).is_some_and(perceives);
        let mut dist = t.coord.chebyshev_distance(m.coord) as i32;
        while dist <= maxdist {
            curx += dx;
            cury += dy;
            let Some(c) = isok(curx, cury) else {
                return false;
            };
            if !self.m_cansee(mon, c) {
                return false; // it cannot see beyond this point
            }
            if (curx, cury) == thinks {
                return true; // it thinks the hero is here
            }
            if let Some(pal) = self.m_at(c) {
                let p = &self.arena.actors[pal];
                if p.tameness > 0 {
                    if !p.mon.minvis || sees_invisible {
                        return true; // it won't notice invisible pets
                    }
                } else if self.quest_friend(pal) {
                    return true;
                }
            }
            dist += 1;
        }
        false
    }

    /// A quest leader or guardian: C's `msound` `MS_LEADER`, `MS_GUARDIAN`.
    fn quest_friend(&self, mon: ActorId) -> bool {
        matches!(
            self.mdat(mon).map(|d| d.msound),
            Some(Ms::Leader | Ms::Guardian)
        )
    }

    /// C `Is_qstart(&u.uz)`: the hero is on the quest's home level.
    fn is_qstart(&self) -> bool {
        self.current_branch == BranchId::Quest && self.depth == 1
    }

    /// C `score_targ(mon, mtarg)`: how much the pet `mon` wants to shoot at
    /// `mtarg`. A confused pet draws `rn2(3)` first and weighs nothing two
    /// times in three (but on the quest's home level); then `rnd(5)` of
    /// fuzz; a confused pet may decide not to shoot (`rn2(3)`). A target it
    /// never shoots at ends the weighing with no more draws.
    // C: dogmove.c score_targ
    pub fn score_targ(&mut self, mon: ActorId, mtarg: ActorId) -> i64 {
        let mconf = self.arena.actors[mon].mon.mconf;
        let mut score = 0;
        // a 1 in 3 chance of safe breathing even if the pet is confused, or
        // if the hero is on the quest's home level
        if !mconf || self.rn2(3) == 0 || self.is_qstart() {
            match self.weigh_target(mon, mtarg) {
                Ok(worth) => score = worth,
                Err(never) => return never,
            }
        }
        // a fuzz factor to make things less predictable when very similar
        // targets are abundant
        score += i64::from(self.rnd(5));
        // the pet may decide not to use a ranged attack when confused
        if mconf && self.rn2(3) == 0 {
            score -= 1000;
        }
        score
    }

    /// `score_targ`'s weighing: `Err` with the score of a target never shot
    /// at (a quest friend, a peaceful one of the pet's own faith, a
    /// neighbour, the hero or a pet, one with a friend behind it); else
    /// `Ok` with what it is worth.
    // not modelled: the Astral Plane's priests (M8)
    // C: dogmove.c score_targ
    fn weigh_target(&mut self, mon: ActorId, mtarg: ActorId) -> Result<i64, i64> {
        let (m, t) = (&self.arena.actors[mon], &self.arena.actors[mtarg]);
        let (faith1, faith2) = (faith(m), faith(t));
        // never target quest friendlies
        if self.quest_friend(mtarg) {
            return Err(-5000);
        }
        // angelic beings do not gaze at coaligned priests
        if faith1.is_some() && faith1 == faith2 && t.is_peaceful {
            return Err(-5000);
        }
        // is it adjacent? (C's hero stands at <0,0> here, `gy.youmonst.mx`:
        // she gets her -3000 just below)
        if mtarg != self.player_id && m.coord.chebyshev_distance(t.coord) <= 1 {
            return Err(-3000);
        }
        // pets and the hero are never targeted
        if t.tameness > 0 || mtarg == self.player_id {
            return Err(-3000);
        }
        // the master or a pet behind it, up to 15 squares beyond the pet
        if self.find_friends(mon, mtarg, FRIEND_RANGE) {
            return Err(-3000);
        }
        Ok(self.target_worth(mon, mtarg))
    }

    /// What a target is worth: a hostile one before a peaceful one, not a
    /// passive one, not a weakling for a strong pet, not one much stronger
    /// than the pet; then the beefiest.
    // C: dogmove.c score_targ
    fn target_worth(&mut self, mon: ActorId, mtarg: ActorId) -> i64 {
        let (m, t) = (&self.arena.actors[mon], &self.arena.actors[mtarg]);
        let (lev, tlev, thp) = (i64::from(m.level), i64::from(t.level), i64::from(t.hp));
        let ulevel = i64::from(self.hero_level());
        let mut score = 0;
        // hostile monsters in preference to peaceful ones
        if !t.is_peaceful {
            score += 10;
        }
        // a passive monster: no energy wasted on it (C's mattk[0] is AT_NONE)
        let first = self.mdat(mtarg).and_then(|d| d.attacks.first());
        if first.is_none_or(|a| a.at == AttackType::Passive) {
            score -= 1000;
        }
        // even weak pets with breath attacks shouldn't take on very low-level
        // monsters: wasting breath on lichens is ridiculous
        if (tlev < 2 && lev > 5) || (lev > 12 && tlev < lev - 9 && ulevel > 8 && tlev < ulevel - 7)
        {
            score -= 25;
        }
        let mtmp_lev = self.vampshifter_level(mon);
        // pets hesitate to attack vastly stronger foes
        if tlev > mtmp_lev + 4 {
            score -= (tlev - mtmp_lev) * 20;
        }
        // all things being the same, go for the beefiest monster
        score + tlev * 2 + thp / 3
    }

    /// The level the pet weighs itself at: a vampire in a weak shape (a bat,
    /// a fog cloud, maybe a wolf) attacks as a vampire would, `rn2(level / 2
    /// + 1)` above the level of its own kind, and never below its own.
    // C: dogmove.c score_targ
    fn vampshifter_level(&mut self, mon: ActorId) -> i64 {
        let m_lev = i64::from(self.arena.actors[mon].level);
        if !self.is_vampshifter(mon) || self.mdat(mon).is_some_and(is_vampire) {
            return m_lev;
        }
        let cham = self.arena.actors[mon].mon.cham.as_ref();
        let own = cham.and_then(|c| self.ruleset.monster_for_species(c));
        let Some(base) = own.map(|d| i64::from(d.level)) else {
            return m_lev;
        };
        // an actual vampire is 1.0 to 1.5 times the level of its kind
        let lev = base + i64::from(self.rn2((base / 2 + 1) as u32));
        lev.max(m_lev)
    }

    /// C `best_target(mon, forced)`: the monster a pet would shoot at: of
    /// the first one it sees in each of the eight directions, within 7
    /// squares, the best score. None for a blind pet, and none whose score
    /// is below 0 unless `forced`.
    // C: dogmove.c best_target
    pub fn best_target(&mut self, mon: ActorId, forced: bool) -> Option<ActorId> {
        if !self.arena.actors[mon].mon.mcansee {
            return None; // a blind pet is not going to see any target
        }
        let (mut bestscore, mut best_targ) = (NO_SCORE, None);
        for dy in -1..2 {
            for dx in -1..2 {
                if (dx, dy) == (0, 0) {
                    continue;
                }
                let Some(targ) = self.find_targ(mon, dx, dy, TARGET_RANGE) else {
                    continue; // nothing in this line
                };
                let currscore = self.score_targ(mon, targ);
                if currscore > bestscore {
                    (bestscore, best_targ) = (currscore, Some(targ));
                }
            }
        }
        // filter out targets the pet doesn't like
        if !forced && bestscore < 0 {
            return None;
        }
        best_targ
    }

    /// C `pet_ranged_attk(mon, forced)`: a pet considers a ranged attack at
    /// its best target and makes it; a hungry one (a minion never is) only
    /// one time in five (`rn2(5)`). `MMOVE_DIED` when the pet died,
    /// `MMOVE_DONE` when it attacked, else `MMOVE_NOTHING`; a `forced` pet
    /// with nothing to shoot at makes its noise.
    // C: dogmove.c pet_ranged_attk
    pub fn pet_ranged_attk(
        &mut self,
        mon: ActorId,
        forced: bool,
        events: &mut Vec<GameEvent>,
    ) -> MMove {
        let m = &self.arena.actors[mon];
        let moves = self.scheduler.turn as i64;
        let edog = m.mon.edog.as_ref().filter(|_| !m.mon.isminion);
        let hungry = edog.is_some_and(|e| moves > e.hungrytime + DOG_HUNGRY);
        // the best target in a straight line from the pet
        let mtarg = self.best_target(mon, forced);
        // hungry pets are unlikely to use breath or spit attacks
        let Some(mtarg) = mtarg.filter(|_| !hungry || self.rn2(5) == 0) else {
            if forced {
                self.domonnoise(mon, events);
            }
            return MMove::Nothing;
        };
        let mstatus = if mtarg == self.player_id {
            if self.mattacku(mon, events) {
                return MMove::Died;
            }
            // the pet loses its move even if it did not attack: mattacku does
            // not tell "did not attack" from "attacked and lived"
            MAttk::HIT
        } else {
            // C aims it at the pet's own square: a slot after the first
            // finds no target there (dogmove.c:921)
            self.attack.bhitpos = Some(self.arena.actors[mon].coord);
            self.attack.notonhead = false;
            let mstatus = self.mattackm(mon, mtarg, events);
            if mstatus.contains(MAttk::AGR_DIED) {
                return MMove::Died; // shouldn't happen, really
            }
            if self.strikes_back(mon, mtarg, mstatus, events) {
                return MMove::Died;
            }
            mstatus
        };
        // only a pet that made a ranged attack loses the rest of its move:
        // at range mattackm has only ranged attacks to try
        match mstatus == MAttk::MISS {
            true => MMove::Nothing,
            false => MMove::Done,
        }
    }

    /// The target of a pet's ranged attack strikes back, if hit and alive,
    /// three times in four (`rn2(4)`), if it sees: the direction of the
    /// attack tells it where even an invisible pet is. True when the pet
    /// died of it.
    // C: dogmove.c pet_ranged_attk
    fn strikes_back(
        &mut self,
        mon: ActorId,
        mtarg: ActorId,
        mstatus: MAttk,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !mstatus.contains(MAttk::HIT) || mstatus.contains(MAttk::DEF_DIED) || self.rn2(4) == 0 {
            return false;
        }
        let target = self.arena.actors.get(mtarg);
        let sees = target.is_some_and(|m| m.mon.mcansee) && self.mdat(mtarg).is_some_and(haseyes);
        if !sees {
            return false;
        }
        self.attack.bhitpos = Some(self.arena.actors[mon].coord);
        self.attack.notonhead = false;
        self.mattackm(mtarg, mon, events).contains(MAttk::DEF_DIED)
    }
}

/// dogmove.c:754-765: the alignment of a minion (`EMIN(mon)->min_align`) or
/// a priest (`EPRI(mon)->shralign`); `None` for any other monster. One with
/// no record of it is of C's `A_NONE`.
// C: part of `score_targ` (dogmove.c)
fn faith(a: &nethacked_arena::ActorRecord) -> Option<i8> {
    let none = nethacked_core::peace::A_NONE;
    if a.mon.isminion {
        Some(a.mon.emin.as_ref().map_or(none, |e| e.min_align))
    } else if a.mon.ispriest {
        Some(a.mon.epri.as_ref().map_or(none, |e| e.shralign))
    } else {
        None
    }
}
