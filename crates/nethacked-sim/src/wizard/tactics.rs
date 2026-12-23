//! How a covetous monster goes for what it wants (C wizard.c `tactics`).

use nethacked_arena::ActorId;
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{Coord, BOLT_LIM};

use super::which_arti;
use crate::events::GameEvent;
use crate::makemon::{
    STRAT_APPEARMSG, STRAT_GOAL, STRAT_GROUND, STRAT_HEAL, STRAT_NONE, STRAT_PLAYER,
    STRAT_STRATMASK, STRAT_WAITMASK,
};
use crate::monmove::isok;
use crate::mtravel::RLOC_MSG;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `tactics(mtmp)`: a covetous `mon` heals by the stairs, harasses the
    /// hero, or goes to what it wants. 1 when it spent its move.
    // C: wizard.c tactics
    pub fn tactics(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let strat = self.strategy(mon);
        let m = &mut self.arena.actors[mon].mon;
        m.mstrategy = (m.mstrategy & (STRAT_WAITMASK | STRAT_APPEARMSG)) | strat;
        match strat {
            STRAT_HEAL => match self.hide_and_recover(mon, events) {
                Some(ret) => ret,
                None => self.harass(mon, events),
            },
            STRAT_NONE => self.harass(mon, events),
            _ => self.pillage(mon, strat, events),
        }
    }

    /// C `tactics`, `case STRAT_HEAL`: hole up on or near the stairs, heal
    /// when the hero is far; `None` falls through to harass.
    // C: wizard.c tactics
    fn hide_and_recover(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Option<i32> {
        let mut at = self.arena.actors[mon].coord;
        if self.plight.uswallow && self.plight.ustuck == Some(mon) {
            let mdat = self.monsndx(mon);
            self.expels(mon, mdat, true, events);
            if self.ending.game.is_some() {
                return Some(0); // C is not back from her death
            }
        }
        // if wounded, hole up on or near the stairs (to block them)
        let stairs = self.choose_stairs(self.arena.actors[mon].mon.m_id % 2 == 1);
        self.arena.actors[mon].mon.mavenge = true; // covetous monsters attack while fleeing
        let in_w_tower = self.In_W_tower(at.x as i32, at.y as i32, self.u_uz());
        let m = &self.arena.actors[mon];
        if in_w_tower || (m.mon.iswiz && stairs.is_none() && !self.mon_has_amulet(mon)) {
            let bound = 3 + m.hp / 10;
            if !self.noteleport_level(mon) && self.rn2(bound) == 0 {
                self.rloc(mon, RLOC_MSG, events);
            }
        } else if let Some(s) = stairs.filter(|&s| s != at) {
            if !self.noteleport_level(mon) && self.mnearto(mon, s, true, RLOC_MSG, events) == 0 {
                // couldn't move to the target spot for some reason,
                // so stay where we are
                self.rloc_to(mon, at, events);
                return Some(0);
            }
            at = self.arena.actors[mon].coord; // update cached location
        }
        // if you're not around, cast healing spells
        let m = &self.arena.actors[mon];
        let far = dist2(at, self.hero_coord()) > i64::from(BOLT_LIM * BOLT_LIM);
        if far && i64::from(m.hp) <= i64::from(m.max_hp) - 8 {
            let amt = self.rnd(8) as i32;
            self.healmon(mon, amt, 0);
            return Some(1);
        }
        None
    }

    /// C `tactics`, `case STRAT_NONE`: harass.
    // C: wizard.c tactics
    fn harass(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let bound = if !self.arena.actors[mon].is_fleeing {
            5
        } else {
            33
        };
        if !self.noteleport_level(mon) && self.rn2(bound) == 0 {
            self.mnexto(mon, RLOC_MSG, events);
        }
        0
    }

    /// C `tactics`, `default`: kill, maim, pillage! To the hero or the
    /// monster that has it, or onto the floor where it lies.
    // C: wizard.c tactics
    fn pillage(&mut self, mon: ActorId, strat: u32, events: &mut Vec<GameEvent>) -> i32 {
        let where_ = strat & STRAT_STRATMASK;
        let g = self.arena.actors[mon].mon.mgoal;
        let targ = strat & STRAT_GOAL;
        let Some(t) = isok(i32::from(g.x), i32::from(g.y)).filter(|_| targ != 0) else {
            return 0; // simply wants you to close
        };
        if self.noteleport_level(mon) && !self.monnear(mon, t) {
            return 0;
        }
        if t == self.hero_coord() || where_ == STRAT_PLAYER || where_ != STRAT_GROUND {
            // player is standing on it (or has it), or a monster has it -
            // 'port beside it
            let at = self.arena.actors[mon].coord;
            if self.noteleport_level(mon) || self.mnearto(mon, t, false, RLOC_MSG, events) == 0 {
                self.rloc_to(mon, at, events); // no room? stay put
            }
            return 0;
        }
        if self.mon_at(t).is_none() || self.arena.actors[mon].coord == t {
            self.pick_up_goal(mon, t, targ, events)
        } else {
            // a monster is standing on it - cause some trouble
            if self.rn2(5) == 0 && !self.noteleport_level(mon) {
                self.mnexto(mon, RLOC_MSG, events);
            }
            0
        }
    }

    /// C `tactics`, `STRAT_GROUND`: teleport to it and pick it up.
    // C: wizard.c tactics
    fn pick_up_goal(
        &mut self,
        mon: ActorId,
        t: Coord,
        targ: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.rloc_to(mon, t, events); // clean old pos
        let Some((otmp, _)) = self.on_ground(which_arti(targ)) else {
            return 0;
        };
        if self.cansee(self.arena.actors[mon].coord) {
            let name = self.distant_name(otmp, objnam::doname);
            let view = self.monster_view(mon);
            say(events, &Messages::mon_picks_up(&view, &name, self.locale));
        }
        self.obj_extract_self(otmp);
        self.mpickobj(mon, otmp, events);
        1
    }
}
