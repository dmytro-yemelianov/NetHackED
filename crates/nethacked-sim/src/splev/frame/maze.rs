//! C `sp_lev.c`: what is put in the part of a maze that a level file's map leaves empty.

use nethacked_data::ItemKindId as K;
use nethacked_data::MonsterSpeciesId;
use nethacked_types::{Coord, ItemClass};

use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::mtravel::is_pit;
use crate::splev::lua::location::{DRY, X_MAZE_MAX, Y_MAZE_MAX};
use crate::trap::pits::is_hole;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// A square of the maze by chance that the file's map did not set.
    // C: sp_lev.c maze1xy
    fn maze1xy(&mut self, humidity: u32) -> Coord {
        // normally it takes no more than ten tries; `humidity` may change that
        let mut tryct = 2000;
        loop {
            let x = self.rn1(X_MAZE_MAX as u32 - 3, 3);
            let y = self.rn1(Y_MAZE_MAX as u32 - 3, 3);
            let at = Coord::new_unchecked(x as usize, y as usize);
            tryct -= 1;
            if tryct < 0 {
                return at; // give up
            }
            if x % 2 != 0
                && y % 2 != 0
                && !self.splev_map_at(at)
                && self.is_ok_location(x, y, humidity, None)
            {
                return at;
            }
        }
    }

    /// Things, boulders, monsters, gold and traps, as many as the empty part is large.
    // C: sp_lev.c fill_empty_maze
    pub fn fill_empty_maze(&mut self) {
        let mut mapcount = (X_MAZE_MAX - 2) * (Y_MAZE_MAX - 2);
        let mapcountmax = mapcount / 2;
        for x in 2..X_MAZE_MAX as usize {
            for y in 0..Y_MAZE_MAX as usize {
                mapcount -= i32::from(self.splev_map_at(Coord::new_unchecked(x, y)));
            }
        }
        if mapcount <= mapcountmax / 10 {
            return;
        }
        let mapfact = mapcount * 100 / mapcountmax;
        let part = |of: i32| (of * mapfact / 100) as u32;
        for _ in 0..self.rnd(part(20)) {
            let mm = self.maze1xy(DRY);
            let class = (self.rn2(2) != 0).then_some(ItemClass::Gem);
            self.mkobj_at(class, mm, true);
        }
        for _ in 0..self.rnd(part(12)) {
            let mm = self.maze1xy(DRY);
            if (self.trap_at(mm)).is_some_and(|ttyp| is_pit(ttyp) || is_hole(ttyp)) {
                continue;
            }
            self.mksobj_at(K::BOULDER, mm, true, false);
        }
        let minotaur = self.species_index(MonsterSpeciesId::MINOTAUR);
        for _ in 0..self.rn2(2) {
            self.makemon_in_maze(minotaur);
        }
        for _ in 0..self.rnd(part(12)) {
            self.makemon_in_maze(None);
        }
        for _ in 0..self.rn2(part(15)) {
            let mm = self.maze1xy(DRY);
            self.mkgold(0, mm);
        }
        for _ in 0..self.rn2(part(15)) {
            self.trap_in_maze();
        }
    }

    // C: sp_lev.c fill_empty_maze
    fn makemon_in_maze(&mut self, species: Option<Mndx>) {
        let mm = self.maze1xy(DRY);
        self.with_events(|world, events| {
            world.makemon(species, Some(mm), MmFlags::NONE, events);
        });
    }

    // C: sp_lev.c fill_empty_maze
    fn trap_in_maze(&mut self) {
        let mm = self.maze1xy(DRY);
        let mut trytrap = self.rndtrap();
        if self.sobj_at(K::BOULDER, mm) {
            while trytrap.is_some_and(|ttyp| is_pit(ttyp) || is_hole(ttyp)) {
                trytrap = self.rndtrap();
            }
        }
        if let Some(ttyp) = trytrap {
            self.with_events(|world, events| world.maketrap(mm, ttyp, events));
        }
    }
}
