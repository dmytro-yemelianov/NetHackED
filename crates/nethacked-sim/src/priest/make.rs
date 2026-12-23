//! A temple's priest (priest.c `priestini`), and the engine's own of Moloch's Sanctum.

use nethacked_arena::{ActorId, DLevel, Epri, MCoord};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_types::{Coord, Tile};

use super::query::amask2align;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::traps::ALL_TRAPS;
use crate::mtravel::RLOC_NOMSG;
use crate::pets::is_room;
use crate::world::SimulationWorld;
use crate::worm::segs::C_DIRS;
use crate::WornMask;

#[cfg(all(test, feature = "oracle"))]
mod tests;

impl SimulationWorld {
    /// C `priestini(lvl, sroom, sx, sy, sanctum)`: the priest of the temple in room `sroom`,
    /// next to its altar at `shrine`, with his spellbooks. With `sanctum`, the high priest.
    // not modelled: the high priest's Amulet (on_level of the sanctum_level): the engine's Sanctum has its
    // own maker (M6c)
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
        let near = (0..8).filter_map(|i| shrine.step(C_DIRS[(i + si) % 8]));
        let at = near.into_iter().find(|&c| self.cleric_location(c));
        let at = at.unwrap_or(shrine);
        if let Some(other) = self.m_at(at) {
            self.rloc(other, RLOC_NOMSG, events); // insurance
        }
        let prim = self.species_index(pm)?;
        let priest = self.makemon(Some(prim), Some(at), MmFlags::EPRI, events)?;
        let mut epri = Epri::newepri(self.arena.actors[priest].mon.m_id); // C: MM_EPRI
        epri.shroom = (sroom as u8 + ROOMOFFSET) as i8;
        if let Tile::Altar { align } | Tile::HighAltar { align } = self.level.get_tile(shrine) {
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

    /// C `pm_good_location(x, y, pm)` of a cleric, who needs a dry square (`pm_to_humidity`):
    /// a floor or a corridor (C `SPACE_POS`) without a boulder.
    // not modelled: is_ok_location of other species and of the water level (M6c)
    // C: sp_lev.c pm_good_location
    fn cleric_location(&self, c: Coord) -> bool {
        let tile = self.level.get_tile(c);
        (is_room(tile) || matches!(tile, Tile::Corr)) && !self.sobj_at(K::BOULDER, c)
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
