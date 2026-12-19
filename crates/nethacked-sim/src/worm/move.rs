//! A long worm moves, stays and bites with its tail (C worm.c `worm_move`,
//! `worm_nomove`, `wormhitu`).

use nethacked_arena::ActorId;
use nethacked_core::energy::NORMAL_SPEED;

use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

/// C `MHPMAX` (global.h:416): the most hit points of a monster.
const MHPMAX: i64 = 500;

impl SimulationWorld {
    /// C `worm_move(worm)`: the worm's head moved, and a new segment under
    /// it joins the tail. It grows, with more hit points, when its time
    /// comes; else the end of the tail goes.
    // C: worm.c worm_move
    pub fn worm_move(&mut self, worm: ActorId) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        // place_worm_seg at the old head square; newsym: the table is the grid
        let at = self.arena.actors[worm].coord;
        self.worms.segments[wnum].insert(0, at);
        let moves = self.scheduler.turn as i64;
        if self.worms.growtime[wnum] > moves {
            self.shrink_worm(wnum); // move without growing
            return;
        }
        let wsegs = i64::from(self.count_wsegs(worm));
        if self.worms.growtime[wnum] == 0 {
            // first time; start the counter
            self.worms.growtime[wnum] = moves + i64::from(self.rnd(5));
        } else {
            let mmove = i64::from(self.mcalcmove(worm, false));
            let incr = i64::from(self.rn1(10, 2));
            // slow worms grow as often in their moves as fast ones
            let incr = (incr * i64::from(NORMAL_SPEED)) / mmove.max(1);
            self.worms.growtime[wnum] = moves + incr;
        }
        let level = i64::from(self.arena.actors[worm].level);
        let whplimit = worm_hp_limit(level, wsegs);
        self.worm_grows_hp(worm, whplimit);
    }

    /// The hit points of `worm_move`'s growth: `d(2, 2)` more, within the
    /// limit of its length or its maximum.
    // C: worm.c worm_move
    fn worm_grows_hp(&mut self, worm: ActorId, whplimit: i64) {
        let prev_mhp = i64::from(self.arena.actors[worm].hp);
        let mhp = prev_mhp + i64::from(self.d(2, 2));
        let m = &mut self.arena.actors[worm];
        let mhpmax = i64::from(m.max_hp);
        let whpcap = whplimit.max(mhpmax);
        let mhp = if mhp < whpcap {
            // the limit was raised by growth, or the maximum was below it
            let mhp = if mhp > whplimit {
                prev_mhp.max(whplimit)
            } else {
                mhp
            };
            if mhp > mhpmax {
                m.max_hp = mhp as u32;
            }
            mhp
        } else {
            mhp.min(mhpmax)
        };
        m.hp = mhp as u32;
    }

    /// C `worm_nomove(worm)`: the worm stays, so its tail shrinks, and it
    /// loses `d(2, 2)` hit points (not its maximum) while it has more than
    /// segments, never below 1.
    // C: worm.c worm_nomove
    pub fn worm_nomove(&mut self, worm: ActorId) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        self.shrink_worm(wnum);
        let segs = self.count_wsegs(worm);
        if i64::from(self.arena.actors[worm].hp) > i64::from(segs) {
            let loss = self.d(2, 2);
            let m = &mut self.arena.actors[worm];
            m.hp = m.hp.saturating_sub(loss).max(1);
        }
    }

    /// C `wormhitu(worm)`: each segment of the tail next to the hero, from
    /// the end to the head (the head had its chance), attacks her. True if
    /// the worm died (her passive response).
    // C: worm.c wormhitu
    pub fn wormhitu(&mut self, worm: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        let tail: Vec<_> = self.worms.segments[wnum]
            .iter()
            .skip(1)
            .rev()
            .copied()
            .collect();
        for seg in tail {
            if dist2(seg, self.hero_coord()) < 3 && self.mattacku(worm, events) {
                return true; // your passive ability killed the worm
            }
        }
        false
    }
}

/// `worm_move`'s limit of hit points for a worm of `level` with `wsegs`
/// segments: 8 a segment, then 6, 4 and 2 past 11, 22 and 33, at most
/// `MHPMAX`.
// C: worm.c worm_move
fn worm_hp_limit(level: i64, wsegs: i64) -> i64 {
    let mut whplimit = if level == 0 { 4 } else { 8 * level };
    let mut wsegs = wsegs;
    for (over, per) in [(33, 2), (22, 4), (11, 6)] {
        if wsegs > over {
            whplimit += per * (wsegs - over);
            wsegs = over;
        }
    }
    whplimit += 8 * wsegs;
    whplimit.min(MHPMAX)
}
