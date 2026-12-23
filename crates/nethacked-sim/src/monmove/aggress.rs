//! Which monster attacks another, or shoves it aside (W1; C mon.c
//! `mm_aggression`, `mm_displacement`, `zombie_maker`, `zombie_form`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_types::Coord;

use super::flags::{nodiag, ALLOW_M, ALLOW_MDISP, ALLOW_TM};
use crate::world::SimulationWorld;

/// C `zombie_form(pm)`: the zombie this type turns into; `None` is C's
/// `NON_PM`.
// C: mon.c zombie_form
pub fn zombie_form(pm: &MonsterDef) -> Option<M> {
    Some(match pm.glyph {
        'k' => M::KOBOLD_ZOMBIE,
        'o' => M::ORC_ZOMBIE,
        'H' if pm.id == Some(M::ETTIN) => M::ETTIN_ZOMBIE,
        'H' => M::GIANT_ZOMBIE,
        '@' | 'K' if is_elf(pm) => M::ELF_ZOMBIE,
        '@' | 'K' => M::HUMAN_ZOMBIE,
        'h' if is_dwarf(pm) => M::DWARF_ZOMBIE,
        'G' => M::GNOME_ZOMBIE,
        // a zombie, a ghoul or a skeleton stays as it is
        _ => return None,
    })
}

impl SimulationWorld {
    /// C `zombie_maker(mon)`: it makes zombies of what it kills.
    // C: mon.c zombie_maker
    pub fn zombie_maker(&self, mon: ActorId) -> bool {
        if self.arena.actors[mon].is_cancelled {
            return false;
        }
        self.mdat(mon).is_some_and(|pm| match pm.glyph {
            'Z' => !matches!(pm.id, Some(M::GHOUL | M::SKELETON)),
            'L' => true,
            _ => false,
        })
    }

    /// C `mm_2way_aggression(magr, mdef)`: one that makes zombies attacks one
    /// that can become a zombie, unless both came with the level.
    // C: mon.c mm_2way_aggression
    fn mm_2way_aggression(&self, magr: ActorId, mdef: ActorId) -> u32 {
        let uz = self.u_uz();
        if self.On_W_tower_level(uz) {
            // inside the Wizard's tower is as if it were a separate level from outside
            let inside = |c: Coord| self.In_W_tower(c.x as i32, c.y as i32, uz);
            let hers = inside(self.hero_coord());
            let apart = |m: ActorId| inside(self.arena.actors[m].coord) != hers;
            if apart(magr) || apart(mdef) {
                return 0;
            }
        }
        let (Some(pa), Some(pd)) = (self.mdat(magr), self.mdat(mdef)) else {
            return 0;
        };
        if !self.zombie_maker(magr) || zombie_form(pd).is_none() {
            return 0;
        }
        let both_old =
            self.arena.actors[magr].mon.mgenmklev && self.arena.actors[mdef].mon.mgenmklev;
        if both_old || self.Is_stronghold() || unique_corpstat(pa) || unique_corpstat(pd) {
            return 0;
        }
        ALLOW_M | ALLOW_TM
    }

    /// C `mm_aggression(magr, mdef)`: the `ALLOW_M` bits of a fight between
    /// two monsters next to each other, without Conflict.
    // C: mon.c mm_aggression
    pub fn mm_aggression(&self, magr: ActorId, mdef: ActorId) -> u32 {
        let tame = |m: ActorId| self.arena.actors[m].tameness > 0;
        // pets do not fight each other
        if tame(magr) && tame(mdef) {
            return 0;
        }
        // purple worms are attracted to shrieking
        let is = |m: ActorId, pm: M| self.mdat(m).is_some_and(|d| d.id == Some(pm));
        if (is(magr, M::PURPLE_WORM) || is(magr, M::BABY_PURPLE_WORM)) && is(mdef, M::SHRIEKER) {
            return ALLOW_M | ALLOW_TM;
        }
        self.mm_2way_aggression(magr, mdef) | self.mm_2way_aggression(mdef, magr)
    }

    /// C `mm_displacement(magr, mdef)`: `ALLOW_MDISP` when `magr` may push
    /// `mdef` out of its way.
    // C: mon.c mm_displacement
    pub fn mm_displacement(&self, magr: ActorId, mdef: ActorId) -> u32 {
        let (Some(pa), Some(pd)) = (self.mdat(magr), self.mdat(mdef)) else {
            return 0;
        };
        let (a, d) = (&self.arena.actors[magr], &self.arena.actors[mdef]);
        let diagonal = a.coord.x != d.coord.x && a.coord.y != d.coord.y;
        let worm = d.mon.wormno != 0;
        let may = is_displacer(pa)
            && (!is_displacer(pd) || a.level > d.level)
            // no displacing grid bugs diagonally, nor trapped ones
            && !(diagonal && nodiag(pd))
            && !d.mon.mtrapped
            // nor a long worm with segments
            && (!worm || self.count_wsegs(mdef) == 0)
            // a Rider moves anything; others the same size or smaller
            && (is_rider(pa) || pa.size >= pd.size);
        if may {
            ALLOW_MDISP
        } else {
            0
        }
    }
}
