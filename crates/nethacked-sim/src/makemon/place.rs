//! Where a new monster stands, and which species can stand there (C
//! makemon.c: the head of `makemon`, `makemon_rnd_goodpos`).

use std::sync::Arc;

use nethacked_data::mondata;
use nethacked_data::ruleset::MonsterDef;
use nethacked_types::{BranchId, Coord, Tile, COLNO, ROWNO};

use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// C `gpflags` of `makemon`: no square that scares it, none with a monster.
fn gpflags(mmflags: MmFlags) -> MmFlags {
    let flags = MmFlags::GP_CHECKSCARY | MmFlags::GP_AVOID_MONPOS;
    if mmflags.contains(MmFlags::IGNOREWATER) {
        flags | MmFlags::IGNOREWATER
    } else {
        flags
    }
}

impl SimulationWorld {
    /// The square for a new monster of `species` asked for at `at`
    /// (makemon.c:1172-1211).
    // C: makemon.c makemon
    pub(super) fn place_for(
        &mut self,
        species: Option<&MonsterDef>,
        at: Option<Coord>,
        mmflags: MmFlags,
    ) -> Option<Coord> {
        let gpflags = gpflags(mmflags);
        let scary_too = MmFlags(gpflags.0 & !MmFlags::GP_CHECKSCARY.0);
        let here = self.hero_coord();
        let at = match at {
            None => self.makemon_rnd_goodpos(species, gpflags)?,
            Some(at) if at == here && !self.in_mklev => self
                .enexto_core(at, species, gpflags)
                .or_else(|| self.enexto_core(at, species, scary_too))?,
            Some(at) => at,
        };
        if !(1..COLNO).contains(&at.x) || at.y >= ROWNO {
            return None; // C: impossible()
        }
        if self.mon_at(at).is_none() {
            return Some(at);
        }
        if !mmflags.contains(MmFlags::ADJACENTOK) {
            return None;
        }
        self.enexto_core(at, species, gpflags)
    }

    /// A random species that can live at `at`; after 50 refusals the next one
    /// is taken as it is (makemon.c:1218-1245).
    // C: makemon.c makemon
    pub(super) fn species_for(&mut self, at: Coord, mmflags: MmFlags) -> Option<Mndx> {
        let rules = Arc::clone(&self.ruleset);
        let gpflags = gpflags(mmflags);
        let mut tryct = 0;
        loop {
            let m = self.rndmonst()?;
            let def = &rules.monsters[m];
            tryct += 1;
            // in Sokoban no giant on the first try
            let giant = tryct == 1
                && mondata::throws_rocks(def)
                && self.current_branch == BranchId::Sokoban;
            if tryct > 50 || !(giant || !self.goodpos(at, Some(def), gpflags)) {
                return Some(m);
            }
        }
    }

    /// C `makemon_rnd_goodpos(mon, gpflags, cc)`: up to 50 random places out
    /// of the hero's sight; then every place from the last one on, first out
    /// of sight, then anywhere, and between the two, for one that moves, the
    /// stairs.
    // C: makemon.c makemon_rnd_goodpos
    fn makemon_rnd_goodpos(
        &mut self,
        mon: Option<&MonsterDef>,
        mut gpflags: MmFlags,
    ) -> Option<Coord> {
        let mut c = Coord::new_unchecked(0, 0);
        for _ in 0..50 {
            let x = self.rn1(COLNO as u32 - 3, 2) as usize;
            let y = self.rn2(ROWNO as u32) as usize;
            c = Coord::new_unchecked(x, y);
            if (self.in_mklev || !self.cansee(c)) && self.goodpos(c, mon, gpflags) {
                return Some(c);
            }
        }
        let (xofs, yofs) = (c.x, c.y);
        let sightless = self.in_mklev || self.blind();
        for pass in usize::from(sightless)..2 {
            if pass == 0 {
                gpflags = MmFlags(gpflags.0 & !MmFlags::GP_CHECKSCARY.0);
            }
            for (dx, dy) in (0..COLNO).flat_map(|dx| (0..ROWNO).map(move |dy| (dx, dy))) {
                let (x, y) = ((dx + xofs) % (COLNO - 1) + 1, (dy + yofs) % (ROWNO - 1) + 1);
                c = Coord::new_unchecked(x, y);
                if pass == 0 && self.cansee(c) {
                    continue;
                }
                if self.goodpos(c, mon, gpflags) {
                    return Some(c);
                }
            }
            if pass == 0 && mon.is_none_or(|d| d.speed > 0) {
                // all places are in sight or not good: something logical
                c = self.stairs_at_random().unwrap_or(c);
                if self.goodpos(c, mon, gpflags) {
                    return Some(c);
                }
            }
        }
        None
    }

    /// The stairs of the level to another one of its dungeon, the newest
    /// first (C `gs.stairs`: up, then down), each taken one time in two.
    // C: makemon.c makemon_rnd_goodpos
    fn stairs_at_random(&mut self) -> Option<Coord> {
        for (at, up) in [
            (self.level.stairs_up, true),
            (self.level.stairs_down, false),
        ] {
            let is_stairs = *self.level.get_tile(at) == Tile::Stairs { up };
            // the way up from the first level of a dungeon leaves it
            let same_dungeon = !up || self.depth > 1;
            if is_stairs && same_dungeon && self.rn2(2) == 0 {
                return Some(at);
            }
        }
        None
    }
}
