//! The life of the regions of a level (region.c): they come, age and go, and
//! the hero and the monsters step into and out of them.

use nethacked_arena::ActorId;
use nethacked_dungeon::region::NhRegion;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use super::clouds::Dissipated;
use super::shape::*;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Puts the region on the level, with whom it finds inside; its index.
    // C: region.c add_region
    pub(super) fn add_region(&mut self, mut reg: NhRegion) -> usize {
        let covered: Vec<Coord> = squares(&reg).collect();
        for &c in &covered {
            if let Some(m) = self.m_at(c) {
                // assume that worms breathe through their skin: tails count
                add_mon_to_reg(&mut reg, self.arena.actors[m].mon.m_id);
            }
        }
        let inside = inside_region(&reg, self.hero_coord());
        set_hero_inside(&mut reg, inside);
        let visible = reg.visible;
        self.level.regions.push(reg);
        if visible {
            // the frontends draw the squares in sight (C newsym)
            covered.into_iter().for_each(|c| self.block_point(c));
        }
        self.level.regions.len() - 1
    }

    /// Takes the region off the level; the last one gets its place.
    // C: region.c remove_region, free_region
    pub(super) fn remove_region(&mut self, region: usize) {
        if region >= self.level.regions.len() {
            return;
        }
        let reg = self.level.regions.swap_remove(region);
        if !reg.visible {
            return;
        }
        // water that she is in does not count while the squares are unblocked;
        // C's second pass only draws them
        let uinwater = std::mem::replace(&mut self.plight.uinwater, false);
        for c in squares(&reg) {
            if !self.does_block(c) {
                self.unblock_point(c);
            }
        }
        self.plight.uinwater = uinwater;
    }

    /// C `clear_regions()`: all go without a trace, with their level.
    // C: region.c clear_regions
    pub(crate) fn clear_regions(&mut self) {
        self.level.regions.clear();
    }

    /// C's `rest_regions` for a level the hero comes back to after `elapsed`
    /// turns: those with a time to live have aged, and those at their end are
    /// gone without the last deed of `expire_f`.
    // not modelled: the regions of a bones level (M8)
    // C: region.c rest_regions
    pub(crate) fn rest_regions(&mut self, elapsed: i64) {
        for reg in self.level.regions.iter_mut().filter(|r| r.ttl >= 0) {
            reg.ttl = (reg.ttl - elapsed).max(0);
        }
        for i in (0..self.level.regions.len()).rev() {
            if self.level.regions[i].ttl == 0 {
                self.remove_region(i);
            }
        }
    }

    /// C `run_regions()`: once a turn the regions at their end go, the others
    /// age and do to those inside what they do.
    // C: region.c run_regions
    pub(crate) fn run_regions(&mut self, events: &mut Vec<GameEvent>) {
        let mut diss = Dissipated::default();
        // backwards, as the last one takes the place of one that goes
        for i in (0..self.level.regions.len()).rev() {
            let reg = &self.level.regions[i];
            let f = reg.expire_f;
            if reg.ttl == 0 && (f == NO_CALLBACK || self.callback(f, i, None, &mut diss, events)) {
                self.remove_region(i);
            }
        }
        // one that dies inside may leave a cloud of its own
        let mut i = 0;
        while i < self.level.regions.len() {
            let reg = &mut self.level.regions[i];
            if reg.ttl > 0 {
                reg.ttl -= 1;
            }
            let f = reg.inside_f;
            if f != NO_CALLBACK {
                if hero_inside(reg) {
                    self.callback(f, i, None, &mut diss, events);
                    if self.ending.game.is_some() {
                        return;
                    }
                }
                self.run_monsters_inside(f, i, &mut diss, events);
            }
            i += 1;
        }
        self.tell_dissipated(diss, events);
    }

    /// The monsters of a region's list; the dead leave it.
    // C: part of `run_regions` (region.c)
    fn run_monsters_inside(
        &mut self,
        f: i16,
        i: usize,
        diss: &mut Dissipated,
        events: &mut Vec<GameEvent>,
    ) {
        let mut j = 0;
        while let Some(&m_id) = self.level.regions[i].monsters.get(j) {
            // find_mid(.., FM_FMON)
            let mtmp = (self.fmon().into_iter()).find(|m| {
                let m = &self.arena.actors[*m];
                m.mon.m_id == m_id && m.hp > 0
            });
            if mtmp.is_none_or(|m| self.callback(f, i, Some(m), diss, events)) {
                self.level.regions[i].monsters.swap_remove(j);
            } else {
                j += 1;
            }
            if self.ending.game.is_some() {
                return;
            }
        }
    }

    /// C `in_out_region(x, y)`: the hero goes to `at`; false when a region
    /// keeps her where she is.
    // C: region.c in_out_region
    pub(crate) fn in_out_region(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        self.crosses(None, at, events)
    }

    /// C `m_in_out_region(mon, x, y)`: the same for a monster.
    // C: region.c m_in_out_region
    pub(crate) fn m_in_out_region(
        &mut self,
        mon: ActorId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.crosses(Some(mon), at, events)
    }

    /// `who` (`None` is the hero) goes to `at`. First every region is asked,
    /// then come those left and then those entered; the lines are for her.
    // C: region.c in_out_region, m_in_out_region
    fn crosses(&mut self, who: Option<ActorId>, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let m_id = who.map(|m| self.arena.actors[m].mon.m_id);
        let attached = |r: &NhRegion| m_id.map_or(r.attach_2_u, |id| r.attach_2_m == id);
        let within = |r: &NhRegion| m_id.map_or(hero_inside(r), |id| mon_in_region(r, id));
        let mut diss = Dissipated::default();
        for i in 0..self.level.regions.len() {
            let reg = &self.level.regions[i];
            let f = match (attached(reg), within(reg), inside_region(reg, at)) {
                (false, false, true) => reg.can_enter_f,
                (false, true, false) => reg.can_leave_f,
                _ => NO_CALLBACK,
            };
            if f != NO_CALLBACK && !self.callback(f, i, who, &mut diss, events) {
                return false;
            }
        }
        for entering in [false, true] {
            for i in 0..self.level.regions.len() {
                let reg = &mut self.level.regions[i];
                let crossed = within(reg) != entering && inside_region(reg, at) == entering;
                if attached(reg) || !crossed {
                    continue;
                }
                match (m_id, entering) {
                    (None, _) => set_hero_inside(reg, entering),
                    (Some(id), true) => add_mon_to_reg(reg, id),
                    (Some(id), false) => remove_mon_from_reg(reg, id),
                }
                let (msg, f) = match entering {
                    true => (&reg.enter_msg, reg.enter_f),
                    false => (&reg.leave_msg, reg.leave_f),
                };
                if let (Some(msg), None) = (msg, who) {
                    say(events, msg);
                }
                if f != NO_CALLBACK {
                    self.callback(f, i, who, &mut diss, events);
                }
            }
        }
        true
    }

    /// C `update_player_regions()`: after a teleport, which regions she is in.
    // C: region.c update_player_regions
    pub(crate) fn update_player_regions(&mut self) {
        let here = self.hero_coord();
        for reg in &mut self.level.regions {
            let inside = !reg.attach_2_u && inside_region(reg, here);
            set_hero_inside(reg, inside);
        }
    }

    /// C `update_monster_region(mon)`: the same for a monster.
    // C: region.c update_monster_region
    pub(crate) fn update_monster_region(&mut self, mon: ActorId) {
        let m = &self.arena.actors[mon];
        let (at, m_id) = (m.coord, m.mon.m_id);
        for reg in &mut self.level.regions {
            match inside_region(reg, at) {
                true => add_mon_to_reg(reg, m_id),
                false => remove_mon_from_reg(reg, m_id),
            }
        }
    }

    /// The lines of the clouds that went this turn.
    // C: part of `run_regions` (region.c)
    fn tell_dissipated(&self, mut diss: Dissipated, events: &mut Vec<GameEvent>) {
        if diss.within {
            say(events, Messages::cloud_around_you_dissipates(self.locale));
            // normally won't see additional dissipation when within
            if self.plight.xray_range <= 1 {
                diss.seen = 0;
            }
        }
        if diss.seen != 0 {
            let line = Messages::clouds_dissipate(self.you_see(), diss.seen, self.locale);
            say(events, &line);
        }
    }
}
