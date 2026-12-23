//! A hole or a trap door, and the floor that opens under the hero (C trap.c),
//! card T2.

use nethacked_arena::ActorId;
use nethacked_data::mondata::ceiling_hider;
use nethacked_data::monsters::MonsterSize;
use nethacked_i18n::{DontFall, Messages};
use nethacked_types::{Coord, TrapType};

use super::effects::TRAP_EFFECT_FINISHED;
use crate::carry_over::utotype;
use crate::dungeon::d_level;
use crate::events::GameEvent;
use crate::mtrap::mintrapflags::{FORCETRAP, TOOKPLUNGE};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `trapeffect_hole`: a hole or a trap door. On a level that lets
    /// nobody fall through C only reports the bug, by its `trapname`.
    // C: trap.c trapeffect_hole
    // C: trap.c trapname
    pub(crate) fn trapeffect_hole(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if mon == self.player_id {
            if !self.can_fall_thru() {
                self.seetrap(trap); // normally done in fall_through
                return TRAP_EFFECT_FINISHED;
            }
            self.fall_through(true, trflags & TOOKPLUNGE, events);
            return TRAP_EFFECT_FINISHED;
        }
        if !self.can_fall_thru() || !self.mon_falls(mon, trap, trflags, events) {
            return TRAP_EFFECT_FINISHED;
        }
        self.trapeffect_level_telep(mon, trap, trflags, events)
    }

    /// `trapeffect_hole`'s monster that flies, is long or is huge: whether
    /// it goes down all the same.
    // C: trap.c trapeffect_hole
    fn mon_falls(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(mptr) = self.mdat(mon) else {
            return false;
        };
        let long = self.arena.actors[mon].mon.wormno != 0 && self.count_wsegs(mon) > 5;
        if self.grounded(mptr) && !long && mptr.size < MonsterSize::Huge {
            return true;
        }
        let (in_sight, sokoban) = (self.trap_in_sight(mon), self.sokoban_rules());
        let forcetrap = trflags & FORCETRAP != 0;
        let who = self.monster_view(mon);
        if forcetrap && !sokoban {
            // openfallingtrap; not inescapable here
            if in_sight {
                self.seetrap(trap);
                let trapdoor = self.trap_at(trap) == Some(TrapType::TrapDoor);
                let line = Messages::mon_doesnt_fall_through(&who, trapdoor, self.locale);
                say(events, &line);
            }
            return false;
        }
        let inescapable = forcetrap || (sokoban && !self.made_by_hero(trap));
        if inescapable && in_sight {
            // sokoban hole
            say(events, &Messages::mon_yanked_down(&who, self.locale));
            self.seetrap(trap);
        }
        inescapable
    }

    /// C `fall_through(td, ftflags)`: the hero falls through the trap door
    /// or hole on her square (`td`), or the floor opens under her.
    // C: trap.c fall_through
    pub(crate) fn fall_through(&mut self, td: bool, ftflags: u32, events: &mut Vec<GameEvent>) {
        let (sokoban, locale) = (self.sokoban_rules(), self.locale);
        // we'll fall even while levitating in Sokoban; otherwise, if we
        // won't fall and won't be told that we aren't falling, give up now
        if self.blind() && self.levitation() && !sokoban {
            return;
        }
        let here = self.hero_coord();
        let plunge = ftflags & TOOKPLUNGE != 0;
        let trap = self.trap_at(here).filter(|_| td);
        let trapdoor = trap == Some(TrapType::TrapDoor);
        if td {
            self.feeltrap(here);
            if !sokoban && !plunge {
                say(events, Messages::hole_under_you(trapdoor, locale));
            }
        } else {
            let surface = self.surface(here);
            say(events, &Messages::surface_opens_up(surface, locale));
        }
        if let Some(why) = self.why_not_fall(plunge) {
            say(events, Messages::dont_fall(why, locale));
            // hero didn't fall through, but any objects here might
            self.impact_drop(None, here, 0, events);
            if !td {
                say(events, Messages::opening_closes_up(locale));
            }
            return;
        }
        let mut controlled_flight = false;
        if self.flies_or_clings() && plunge && trap.is_some() {
            controlled_flight = self.flying();
            let line = Messages::goes_down_the_hole(controlled_flight, trapdoor, locale);
            say(events, &line);
        }
        if self.hero_rooms.ushops[0] != 0 {
            self.shopdig(true, events);
        }
        self.falls_to(td, controlled_flight, events);
    }

    /// `fall_through`'s `dont_fall`: what keeps the hero up.
    // not modelled: next_to_u, "You are jerked back by your pet!" (M7)
    // C: trap.c fall_through
    fn why_not_fall(&self, plunge: bool) -> Option<DontFall> {
        // KMH -- You can't escape the Sokoban level traps
        if self.sokoban_rules() && self.can_fall_thru() {
            return None;
        }
        let you = self.youmonst_data();
        let on_ceiling = you.is_some_and(ceiling_hider) && self.plight.uundetected;
        if self.levitation()
            || self.plight.ustuck.is_some()
            || (!self.can_fall_thru() && !self.level.sq(self.hero_coord()).candig)
            || ((self.flies_or_clings() || on_ceiling) && !plunge)
        {
            return Some(DontFall::FallIn);
        }
        you.is_some_and(|d| d.size >= MonsterSize::Huge)
            .then_some(DontFall::FitThrough)
    }

    /// `fall_through`'s destination: the trap's level, or the next one. The
    /// level numbers of a branch that builds up run the other way than C's.
    // C: trap.c fall_through
    fn falls_to(&mut self, td: bool, controlled_flight: bool, events: &mut Vec<GameEvent>) {
        let (branch, uz) = (self.current_branch, self.dunlev());
        let up = self.counts_up(branch);
        let here = self.hero_coord();
        let castle = self.Is_stronghold();
        let record = self.level.traps.get(&here).filter(|_| td);
        let dlevel = match record.and_then(|t| t.dst) {
            // don't fall beyond the bottom, in case this came from a bones
            // file with different dungeon size
            Some((_, dlevel)) => self.clamp_hole_destination((branch, dlevel.max(1) as usize)),
            None if up => uz - 1,
            None => uz + 1,
        };
        let dist = match up {
            true => uz as i32 - dlevel as i32,
            false => dlevel as i32 - uz as i32,
        };
        if dist > 1 && !castle {
            let line = Messages::down_a_shaft(controlled_flight, dist, self.locale);
            say(events, &line);
        }
        let above = (!td).then(|| Messages::hole_above_closes(self.ceiling(here), self.locale));
        let how = if self.flying() { 0 } else { utotype::FALLING };
        let mut dst = d_level((branch, dlevel));
        if castle {
            self.find_hell(&mut dst); // its trap doors lead to the Valley
        }
        self.schedule_goto((dst.dnum, dst.dlevel), how, None, above.as_deref());
    }
}
