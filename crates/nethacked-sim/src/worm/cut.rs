//! A long worm cut in two (C worm.c `cutworm`).

use nethacked_arena::ActorId;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use super::segs::toss_wsegs;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `cutworm(worm, x, y, cuttier)`: `worm` was hit at `at`, by a blade
    /// or an axe if `cuttier`. A hit on the tail may cut it: the end only
    /// shrinks; elsewhere a worm of level 3 or more may split in two, and the
    /// part behind the cut otherwise dies.
    // C: worm.c cutworm
    pub fn cutworm(
        &mut self,
        worm: ActorId,
        at: Coord,
        cuttier: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let wnum = usize::from(self.arena.actors[worm].mon.wormno);
        if wnum == 0 || at == self.arena.actors[worm].coord {
            return; // bullet-proofing; hit on head
        }
        // normally 1-16 does not cut, 17-20 does; with a blade 1-6 and 7-20
        let cut_chance = self.rnd(20) + if cuttier { 10 } else { 0 };
        if cut_chance < 17 {
            return; // not good enough
        }
        // find the segment that was attacked, from the end of the tail
        let segs = &self.worms.segments[wnum];
        let Some(k) = segs.iter().rposition(|&c| c == at).filter(|&k| k > 0) else {
            return; // C impossible(): no segment there
        };
        if k + 1 == segs.len() {
            self.shrink_worm(wnum); // the tail segment: the worm just loses it
            return;
        }
        // the new worm's tail is the old one's, and the cut segment is under
        // its head; the old worm keeps the part from its head to the cut
        let new_tail = self.worms.segments[wnum].split_off(k);
        let level = self.arena.actors[worm].level;
        let new_wnum = if level >= 3 && self.rn2(3) == 0 {
            self.get_wormno()
        } else {
            0
        };
        let mut new_worm = None;
        if new_wnum != 0 {
            // remove_monster(x, y): the square is in no chain now. clone_mon
            // fails for an extinct species or a worm left at 1 hit point
            let mon_moving = self.attack.mon_moving;
            new_worm = self.clone_mon(worm, Some(at), mon_moving, events);
        }
        let Some(new_worm) = new_worm else {
            self.worm_tail_dies(worm, new_tail, events); // sometimes the tail end dies
            return;
        };
        self.worm_halves(worm, new_worm, usize::from(new_wnum), new_tail);
        let view = self.monster_view(worm);
        let line = if self.attack.mon_moving {
            Messages::worm_cut_in_half(&view, self.locale)
        } else {
            Messages::you_cut_worm_in_half(&view, self.locale)
        };
        say(events, &line);
    }

    /// `cutworm` with no new worm: the head's segment is put back, the
    /// part behind the cut goes, and the worm loses half its hit points.
    // C: worm.c cutworm
    fn worm_tail_dies(&mut self, worm: ActorId, new_tail: Vec<Coord>, events: &mut Vec<GameEvent>) {
        // place_worm_seg(worm, x, y): the square goes with the rest just below
        let view = self.monster_view(worm);
        if self.attack.mon_moving {
            if self.canspotmon(&self.arena.actors[worm]) {
                say(events, &Messages::worm_tail_cut_off(&view, self.locale));
            }
        } else {
            say(events, &Messages::you_cut_worm_tail_off(&view, self.locale));
        }
        toss_wsegs(new_tail, true);
        let m = &mut self.arena.actors[worm];
        if m.hp > 1 {
            m.hp /= 2;
        }
    }

    /// `cutworm`'s split: the clone takes slot `new_wnum` and the cut-off
    /// tail; both halves drop two levels (to 3 at least) and draw new hit
    /// points, `d(m_lev, 8)` each (`newmonhp` would reset the level).
    // C: worm.c cutworm
    fn worm_halves(&mut self, worm: ActorId, new_worm: ActorId, new_wnum: usize, tail: Vec<Coord>) {
        let nw = &mut self.arena.actors[new_worm].mon;
        nw.wormno = new_wnum as u8; // affix new worm number
        nw.mcloned = false; // treat second worm as a normal monster
        let level = self.arena.actors[worm].level.saturating_sub(2).max(3);
        self.arena.actors[worm].level = level;
        self.arena.actors[new_worm].level = level;
        let hp = self.d(level, 8);
        let nw = &mut self.arena.actors[new_worm];
        (nw.max_hp, nw.hp) = (hp, hp);
        let max_hp = self.d(level, 8); // new maxHP for old worm
        let m = &mut self.arena.actors[worm];
        m.max_hp = max_hp;
        m.hp = m.hp.min(max_hp);
        self.worms.segments[new_wnum] = tail;
        self.worms.growtime[new_wnum] = 0; // faster than initworm()
        self.place_wsegs(new_worm, Some(worm));
    }
}
