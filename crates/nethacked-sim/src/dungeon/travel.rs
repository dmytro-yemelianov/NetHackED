//! C `dungeon.c`: the moves between the levels of the dungeon. D1's.

use nethacked_arena::DLevel;
use nethacked_i18n::{makeplural, Messages};
use nethacked_types::{BranchId, Tile};

use crate::actions::stairs::goto::Arrival;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};
use crate::RaceId;

impl SimulationWorld {
    /// C `goto_level(&newlevel, at_stairs, falling, FALSE)`.
    fn goto_newlevel(
        &mut self,
        newlevel: DLevel,
        at_stairs: bool,
        falling: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let how = Arrival {
            at_stairs,
            falling,
            portal: false,
        };
        let branch = BranchId::ALL[newlevel.dnum as usize];
        self.goto_level_by(branch, newlevel.dlevel.max(0) as usize, how, events);
    }

    /// Where the stairway under the hero leads, which she has now taken.
    // C: part of `next_level` and `prev_level` (dungeon.c)
    fn take_stairway(&mut self) -> Option<DLevel> {
        let at = self.hero_coord();
        if self.made_dungeon().is_none() {
            // the engine's own levels have stairs without a list of them
            let to = self.stairway_at(at)?.to?;
            return Some(DLevel {
                dnum: to.0 as i16,
                dlevel: to.1 as i16,
            });
        }
        // C stairs.c stairway_at
        let here = (at.x as i16, at.y as i16);
        let mut stairs = self.level.stairs.iter_mut();
        let stway = stairs.find(|s| (s.sx, s.sy) == here)?;
        stway.u_traversed = true;
        Some(DLevel {
            dnum: stway.tolev.0,
            dlevel: stway.tolev.1,
        })
    }

    /// C `next_level(at_stairs)`: down the stairway under the hero, or through the floor.
    // C: dungeon.c next_level
    pub fn next_level(&mut self, at_stairs: bool, events: &mut Vec<GameEvent>) {
        let stway = if at_stairs {
            self.take_stairway()
        } else {
            None
        };
        if let Some(newlevel) = stway {
            return self.goto_newlevel(newlevel, at_stairs, false, events);
        }
        let mut newlevel = self.u_uz();
        newlevel.dlevel = match self.made_dungeon() {
            Some(_) => newlevel.dlevel + 1,
            None => self.level_below() as i16,
        };
        self.goto_newlevel(newlevel, at_stairs, !at_stairs, events);
    }

    /// C `prev_level(at_stairs)`: up the stairway under the hero, or through the ceiling. The
    /// stairway up from level 1 is the end of the game without the Amulet.
    // C: dungeon.c prev_level
    pub fn prev_level(&mut self, at_stairs: bool, events: &mut Vec<GameEvent>) {
        let uz = self.u_uz();
        let stway = if at_stairs {
            self.take_stairway()
        } else {
            None
        };
        // Taking an up dungeon branch.
        if let Some(newlevel) = stway.filter(|to| to.dnum != uz.dnum) {
            if uz.dnum == 0 && uz.dlevel == 1 && !self.hero_has_amulet() {
                events.extend(self.end_game(EndHow::Escaped, Killer::default()));
            } else {
                self.goto_newlevel(newlevel, at_stairs, false, events);
            }
            return;
        }
        // Going up a stairs or rising through the ceiling.
        let up = match self.made_dungeon() {
            None if self.builds_up(uz) => uz.dlevel + 1,
            _ => uz.dlevel - 1,
        };
        self.goto_newlevel(DLevel { dlevel: up, ..uz }, at_stairs, false, events);
    }

    /// C `assign_level(dest, src)`.
    // C: dungeon.c assign_level
    pub fn assign_level(&self, dest: &mut DLevel, src: DLevel) {
        *dest = src;
    }

    /// C `assign_rnd_level(dest, src, range)`: up to `range` levels below `src`, or above it when
    /// `range` is negative, in the same dungeon.
    // C: dungeon.c assign_rnd_level
    pub fn assign_rnd_level(&mut self, dest: &mut DLevel, src: DLevel, range: i32) {
        let by = self.rnd(range.unsigned_abs()) as i32;
        let dlevel = i32::from(src.dlevel) + if range > 0 { by } else { -by };
        let bottom = self.dunlevs_in_dungeon(BranchId::ALL[src.dnum as usize]) as i32;
        *dest = DLevel {
            dnum: src.dnum,
            dlevel: dlevel.min(bottom).max(1) as i16,
        };
    }

    /// C `earth_sense()`: a dwarf on her own feet senses what is buried under them. C calls it
    /// at the end of `u_on_newpos`, which tells no lines here, so its callers do.
    // C: dungeon.c earth_sense
    pub(crate) fn earth_sense(&self, events: &mut Vec<GameEvent>) {
        let own_feet = self.hero_race == RaceId::Dwarf
            && self.usteed().is_none()
            && !self.flying()
            && !self.levitation()
            && self.hero.polymorph.is_none();
        let at = self.hero_coord();
        if !own_feet || !matches!(self.level.get_tile(at), Tile::Corr | Tile::Room) {
            return;
        }
        if self.buriedobjlist().iter().any(|&(_, c)| c == at) {
            let feet = makeplural(self.body_part(self.player_id, Part::Foot));
            say(events, &Messages::sense_something_below(&feet, self.locale));
        }
    }

    /// C `find_hell(lev)`: the gateway to Gehennom.
    // C: dungeon.c find_hell
    pub fn find_hell(&self, lev: &mut DLevel) {
        let made = self.made_dungeon();
        *lev = DLevel {
            dnum: made.map_or(BranchId::Gehennom as i16, |d| d.topology.valley_level.dnum),
            dlevel: 1,
        };
    }

    /// C `goto_hell(at_stairs, falling)`.
    // C: dungeon.c goto_hell
    pub fn goto_hell(&mut self, at_stairs: bool, falling: bool, events: &mut Vec<GameEvent>) {
        let mut lev = DLevel::default();
        self.find_hell(&mut lev);
        self.goto_newlevel(lev, at_stairs, falling, events);
    }

    /// C `induced_align(pct)`: an `AM_*` mask, that of the special level or of the dungeon she is
    /// in, each `pct` times in a hundred, else one by chance.
    // C: dungeon.c induced_align
    pub fn induced_align(&mut self, pct: i32) -> u32 {
        let uz = self.u_uz();
        let of_level = self.Is_special(uz).map_or(0, |lev| lev.flags.align);
        let of_dungeon = self.made_dungeon().map_or(0, |d| d.def(uz).flags.align);
        for align in [of_level, of_dungeon] {
            if align != 0 && (self.rn2(100) as i32) < pct {
                return align.into();
            }
        }
        // C align.h Align2amask of rn2(3) - 1: chaotic, neutral, lawful
        1 << self.rn2(3)
    }
}
