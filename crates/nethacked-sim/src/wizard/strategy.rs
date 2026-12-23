//! What a covetous monster goes for (C wizard.c `target_on`, `strategy`,
//! `choose_stairs`).

use nethacked_arena::{ActorId, MCoord};
use nethacked_core::RitualProgress;
use nethacked_data::mflags::{
    M3_WANTSAMUL, M3_WANTSARTI, M3_WANTSBELL, M3_WANTSBOOK, M3_WANTSCAND,
};
use nethacked_data::{mondata, MonsterSpeciesId as M};
use nethacked_types::Coord;

use super::which_arti;
use crate::makemon::{STRAT_GROUND, STRAT_HEAL, STRAT_MONSTR, STRAT_NONE, STRAT_PLAYER};
use crate::mklev::coord_of;
use crate::world::SimulationWorld;
use nethacked_dungeon::Stairway;

impl SimulationWorld {
    /// `mon`'s `mgoal`, C's `mtmp->mgoal.x`, `.y`.
    fn set_mgoal(&mut self, mon: ActorId, c: Option<Coord>) {
        let (x, y) = c.map_or((0, 0), |c| (c.x as i16, c.y as i16));
        self.arena.actors[mon].mon.mgoal = MCoord { x, y };
    }

    /// C `target_on(mask, mtmp)`: where what `mon` wants for `mask` is, the
    /// hero, the floor or another monster, its square in `mgoal`.
    // C: wizard.c target_on
    fn target_on(&mut self, mask: u32, mon: ActorId) -> u32 {
        let wants = self.mdat(mon).is_some_and(|d| d.flags3 & mask != 0);
        if !wants {
            return STRAT_NONE;
        }
        let otyp = which_arti(mask);
        if !self.mon_has_arti(mon, otyp) {
            if self.you_have(mask) {
                self.set_mgoal(mon, Some(self.hero_coord()));
                return STRAT_PLAYER | mask;
            } else if let Some((_, at)) = self.on_ground(otyp) {
                self.set_mgoal(mon, Some(at));
                return STRAT_GROUND | mask;
            } else if let Some(mtmp2) = self.other_mon_has_arti(mon, otyp) {
                // when seeking the Amulet, avoid targeting the Wizard
                // or temple priests (to protect Moloch's high priest)
                let other = &self.arena.actors[mtmp2];
                let (at, iswiz) = (other.coord, other.mon.iswiz);
                if otyp != which_arti(M3_WANTSAMUL) || (!iswiz && !self.inhistemple(Some(mtmp2))) {
                    self.set_mgoal(mon, Some(at));
                    return STRAT_MONSTR | mask;
                }
            }
        }
        self.set_mgoal(mon, None);
        STRAT_NONE
    }

    /// C `strategy(mtmp)`: what a covetous `mon` does now; to heal by its
    /// hit points, else the first thing it wants that it can find.
    // C: wizard.c strategy
    pub fn strategy(&mut self, mon: ActorId) -> u32 {
        let Some(d) = self.mdat(mon) else {
            return STRAT_NONE;
        };
        if !mondata::is_covetous(d) {
            return STRAT_NONE;
        }
        let wiz = d.id == Some(M::WIZARD_OF_YENDOR);
        let m = &self.arena.actors[mon];
        // a shopkeeper polymorphed into a master lich does not leave his shop
        // untended, nor a priest his temple
        if (m.mon.isshk && self.inhishop(mon)) || (m.mon.ispriest && self.inhistemple(Some(mon))) {
            return STRAT_NONE;
        }
        let dstrat = match (m.hp * 3) / m.max_hp.max(1) {
            // the wiz is less cautious
            1 if wiz => STRAT_HEAL,
            2 => STRAT_HEAL,
            3 => STRAT_NONE,
            // panic time - mtmp is almost snuffed (or not the Wizard at 1)
            _ => return STRAT_HEAL,
        };
        if self.attack.made_amulet {
            let strat = self.target_on(M3_WANTSAMUL, mon);
            if strat != STRAT_NONE {
                return strat;
            }
        }
        let order = if self.ritual_progress == RitualProgress::SanctumOpened {
            // priorities change once gate opened
            [M3_WANTSARTI, M3_WANTSBOOK, M3_WANTSBELL, M3_WANTSCAND]
        } else {
            [M3_WANTSBOOK, M3_WANTSBELL, M3_WANTSCAND, M3_WANTSARTI]
        };
        for mask in order {
            let strat = self.target_on(mask, mon);
            if strat != STRAT_NONE {
                return strat;
            }
        }
        dstrat
    }

    /// C `choose_stairs(sx, sy, dir)`: the stairs a monster that heals goes
    /// to, those in the direction `dir` (up for true) that the dungeon
    /// builds, else a branch's, else those the other way.
    // C: wizard.c choose_stairs
    pub(crate) fn choose_stairs(&self, dir: bool) -> Option<Coord> {
        let uz = self.u_uz();
        let stdir = if self.builds_up(uz) { dir } else { !dir };
        // look for stairs in direction 'stdir' (True: up, False: down), then for a ladder
        let that_way = |up| {
            let stairs = self.stairway_find_type_dir(false, up);
            stairs.or_else(|| self.stairway_find_type_dir(true, up))
        };
        let branch = |s: &&Stairway| s.tolev.0 != uz.dnum;
        that_way(stdir)
            // no stairs; look for branch stairs or a ladder in any direction
            .or_else(|| self.level.stairs.iter().find(branch).copied())
            // if no branch stairs, check for regular stairs in opposite
            // direction, then for a ladder
            .or_else(|| that_way(!stdir))
            .map(|s| coord_of(&s))
    }
}
