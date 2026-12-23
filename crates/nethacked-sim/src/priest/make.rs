//! A temple's priest (priest.c `priestini`), and the engine's own of Moloch's Sanctum.

use nethacked_arena::{ActorId, DLevel, Epri, MCoord};
use nethacked_core::peace::A_NONE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_types::{Coord, Tile};

use super::query::amask2align;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::traps::ALL_TRAPS;
use crate::mtravel::RLOC_NOMSG;
use crate::world::SimulationWorld;
use crate::worm::segs::C_DIRS;
use crate::WornMask;

#[cfg(all(test, feature = "oracle"))]
mod tests;

impl SimulationWorld {
    /// C `priestini(lvl, sroom, sx, sy, sanctum)`: the priest of the temple in room `sroom`,
    /// next to its altar at `shrine`, with his spellbooks. With `sanctum`, the high priest.
    // C: priest.c priestini
    pub(crate) fn priestini(
        &mut self,
        lvl: DLevel,
        sroom: usize,
        shrine: Coord,
        sanctum: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let si = self.rn2(8) as usize;
        let pm = if sanctum {
            M::HIGH_CLERIC
        } else {
            M::ALIGNED_CLERIC
        };
        let prim = self.species_index(pm);
        let near = (0..8).filter_map(|i| shrine.step(C_DIRS[(i + si) % 8]));
        let at = near.into_iter().find(|&c| self.pm_good_location(c, prim));
        let at = at.unwrap_or(shrine);
        if let Some(other) = self.m_at(at) {
            self.rloc(other, RLOC_NOMSG, events); // insurance
        }
        let prim = prim?;
        let priest = self.makemon(Some(prim), Some(at), MmFlags::EPRI, events)?;
        let mut epri = Epri::newepri(self.arena.actors[priest].mon.m_id); // C: MM_EPRI
        epri.shroom = (sroom as u8 + ROOMOFFSET) as i8;
        if let Tile::Altar { align, .. } = self.level.get_tile(shrine) {
            epri.shralign = amask2align(*align) as i8;
        }
        epri.shrpos = MCoord {
            x: shrine.x as i16,
            y: shrine.y as i16,
        };
        epri.shrlevel = lvl;
        self.mon_learns_ttyp(priest, ALL_TRAPS); // traps are known
        let m = &mut self.arena.actors[priest];
        m.mon.epri = Some(epri);
        m.is_peaceful = true;
        (m.mon.ispriest, m.mon.isminion, m.mon.msleeping) = (true, false, false);
        self.set_malign(priest); // mpeaceful may have changed
        let here = self.u_uz();
        let at_sanctum = (self.made_dungeon()).is_some_and(|d| d.topology.sanctum_level == here);
        let none = matches!(&self.arena.actors[priest].mon.epri, Some(e) if e.shralign == A_NONE);
        if sanctum && none && at_sanctum {
            let _ = self.mongets(priest, K::AMULET_OF_YENDOR, events);
        }
        self.priest_goodies(priest, events);
        Some(priest)
    }

    /// `priestini`'s goodies: 2 to 4 spellbooks, and his robe blessed or not by his god.
    // C: priest.c priestini
    fn priest_goodies(&mut self, priest: ActorId, events: &mut Vec<GameEvent>) {
        let place = self.birthplace();
        for _ in 0..self.rn1(3, 2) {
            let book = self.mkobj_no_novel(false, place);
            self.mpickobj(priest, book, events);
        }
        // robe [via makemon()]
        if self.rn2(2) == 0 {
            return;
        }
        if let Some(otmp) = self.which_armor(priest, WornMask::W_ARMC) {
            if self.p_coaligned(&self.arena.actors[priest]) {
                self.uncurse(otmp);
            } else {
                self.curse(otmp);
            }
        }
    }

    /// C `pm_good_location(x, y, pm)`.
    // C: sp_lev.c pm_good_location
    fn pm_good_location(&self, c: Coord, pm: Option<usize>) -> bool {
        self.is_ok_location(c.x as i32, c.y as i32, self.pm_to_humidity(pm), None)
    }

    /// The engine's own priest of Moloch's Sanctum, at `at` or next to it.
    // not modelled: the Sanctum's temple, its high priest and his Amulet, `priestini` of the
    // level's script (M6c)
    pub(crate) fn create_sanctum_priest(
        &mut self,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let species = self.species_index(M::ALIGNED_CLERIC)?;
        let priest = self.place_maker_monster(species, at, MmFlags::EPRI, events)?;
        let m = &mut self.arena.actors[priest];
        (m.mon.ispriest, m.mon.msleeping) = (true, false);
        m.mon.epri = Some(Epri::newepri(m.mon.m_id)); // C: priest.c newepri
        Some(priest)
    }
}
