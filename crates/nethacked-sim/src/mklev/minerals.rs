//! What is in the rock of a new level: kelp, gold and gems, and the walls
//! nobody digs (C mklev.c, mkmaze.c).

use nethacked_data::ItemKindId as K;
use nethacked_types::{BranchId, Coord, ItemClass, Tile, COLNO, ROWNO};

use super::corridor::at;
use crate::dungeon::SLevel;
use crate::world::SimulationWorld;

/// C's `x1, y1, x2, y2` of the part of the map a level takes up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extends {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SimulationWorld {
    /// C `water_has_kelp(x, y, kelp_pool, kelp_moat)`: one time in `kelp_pool`
    /// a pool has, in `kelp_moat` a moat; none for 0.
    // C: mklev.c water_has_kelp
    pub(crate) fn water_has_kelp(&mut self, c: Coord, kelp_pool: u32, kelp_moat: u32) -> bool {
        // not modelled: Is_waterlevel, whose water has none (M6c)
        let tile = self.level.get_tile(c);
        let (pool, moat) = (
            matches!(tile, Tile::Pool | Tile::Water),
            *tile == Tile::Moat,
        );
        (kelp_pool != 0 && pool && self.rn2(kelp_pool) == 0)
            || (kelp_moat != 0 && moat && self.rn2(kelp_moat) == 0)
    }

    /// C `mineralize(kelp_pool, kelp_moat, goldprob, gemprob, skip_lvl_checks)`:
    /// kelp in the water, then gold and gems in the solid rock, some of it
    /// buried; -1 for the usual chances.
    // C: mklev.c mineralize
    pub fn mineralize(
        &mut self,
        kelp_pool: i32,
        kelp_moat: i32,
        goldprob: i32,
        gemprob: i32,
        skip_lvl_checks: bool,
    ) {
        let kelp_pool = u32::try_from(kelp_pool).unwrap_or(10);
        let kelp_moat = u32::try_from(kelp_moat).unwrap_or(30);
        // place kelp, except on the plane of water
        if !skip_lvl_checks && self.in_endgame() {
            return;
        }
        for x in 2..COLNO - 2 {
            for y in 1..ROWNO - 1 {
                let c = Coord::new_unchecked(x, y);
                if self.water_has_kelp(c, kelp_pool, kelp_moat) {
                    self.mksobj_at(K::KELP_FROND, c, true, false);
                }
            }
        }
        if !skip_lvl_checks && self.no_minerals_here() {
            return;
        }
        let mut goldprob = match goldprob {
            p if p < 0 => 20 + self.cur_depth() / 3,
            p => p,
        };
        let mut gemprob = if gemprob < 0 { goldprob / 4 } else { gemprob };
        // mines have ***MORE*** goodies - otherwise why mine?
        if !skip_lvl_checks {
            let uz = self.u_uz();
            if self.In_mines(uz) {
                (goldprob, gemprob) = (goldprob * 2, gemprob * 3);
            } else if self.In_quest(uz) {
                (goldprob, gemprob) = (goldprob / 4, gemprob / 6);
            }
        }
        self.seed_rock(goldprob, gemprob);
    }

    /// Whether the level gets no minerals: almost all special levels are excluded, but the
    /// Oracle's and those of the Mines without a town.
    // C: mklev.c mineralize
    fn no_minerals_here(&self) -> bool {
        let uz = self.u_uz();
        let (mut rogue, mut oracle) = (self.current_branch == BranchId::RogueLevel, false);
        if let Some(d) = self.made_dungeon() {
            rogue = d.is_level(uz, d.topology.rogue_level);
            oracle = d.is_level(uz, d.topology.oracle_level);
        }
        let special = |sp: &SLevel| !oracle && (!self.In_mines(uz) || sp.flags.town);
        self.inhell()
            || self.In_V_tower(uz)
            || rogue
            || self.level.flags.arboreal
            || self.Is_special(uz).is_some_and(special)
    }

    /// `mineralize`'s walk over the rock: a square with rock all round it.
    // C: mklev.c mineralize
    fn seed_rock(&mut self, goldprob: i32, gemprob: i32) {
        for x in 2..COLNO as i32 - 2 {
            let mut y = 1;
            while y < ROWNO as i32 - 1 {
                if !self.is_stone(x, y + 1) {
                    y += 2; // next two spots aren't eligible either
                } else if !self.is_stone(x, y) {
                    y += 1; // next spot isn't eligible either
                } else if !self.level.sq(at(x, y)).nondiggable
                    && self.is_stone(x, y - 1)
                    && [-1, 1]
                        .iter()
                        .all(|dx| [-1, 0, 1].iter().all(|dy| self.is_stone(x + dx, y + dy)))
                {
                    self.seed_square(at(x, y), goldprob, gemprob);
                }
                y += 1;
            }
        }
    }

    // C: mklev.c mineralize
    fn seed_square(&mut self, c: Coord, goldprob: i32, gemprob: i32) {
        if (self.rn2(1000) as i32) < goldprob {
            let otmp = self.mksobj(K::GOLD_PIECE, false, false);
            self.arena.items[otmp].quantity = 1 + self.rnd(goldprob as u32 * 3);
            self.set_own_weight(otmp);
            self.bury_or_place(otmp, c);
        }
        if (self.rn2(1000) as i32) < gemprob {
            for _ in 0..self.rnd(2 + self.dunlev() as u32 / 3) {
                let otmp = self.mkobj(Some(ItemClass::Gem), false);
                if self.otyp(otmp) == Some(K::ROCK) {
                    self.dealloc_obj(otmp); // discard it
                } else {
                    self.bury_or_place(otmp, c);
                }
            }
        }
    }

    /// One time in three the object is buried, else it lies in the rock.
    // C: mklev.c mineralize
    fn bury_or_place(&mut self, otmp: nethacked_arena::ItemId, c: Coord) {
        if self.rn2(3) == 0 {
            self.bury_at(otmp, c);
        } else {
            self.place_object(otmp, c);
        }
    }

    /// C's `otmp->ox = x, otmp->oy = y; add_to_buried(otmp)`.
    pub(super) fn bury_at(&mut self, otmp: nethacked_arena::ItemId, c: Coord) {
        let place = nethacked_arena::ItemLocation::Buried(c);
        self.arena.set_location(otmp, place);
        self.add_to_buried(otmp);
    }

    /// C `get_level_extends(&left, &top, &right, &bottom)`: the outermost
    /// walls of a maze, else one square beyond the outermost terrain.
    // C: mkmaze.c get_level_extends
    pub fn get_level_extends(&self) -> Extends {
        let (cols, rows) = (COLNO as i32, ROWNO as i32);
        let maze = self.is_maze_lev();
        // what a line of squares holds besides stone, and whether all is wall
        let line = |squares: &mut dyn Iterator<Item = (i32, i32)>| {
            let mut kinds = squares
                .map(|(x, y)| self.level.get_tile(at(x, y)))
                .filter(|t| **t != Tile::Stone)
                .peekable();
            let found = kinds.peek().is_some();
            found.then(|| {
                if maze && kinds.all(Tile::is_wall) {
                    1
                } else {
                    2
                }
            })
        };
        let column = |x: i32| line(&mut (0..rows).map(|y| (x, y))).map(|by| (x, by));
        // C's loops step once more after the line they find, or run out
        let (first, by) = (0..cols).find_map(column).unwrap_or((cols, 2));
        let left = (first + 1 - by).max(0);
        let (last, by) = (0..cols).rev().find_map(column).unwrap_or((0, 2));
        let right = (last - 1 + by).min(cols - 1);
        let row = |y: i32| line(&mut (left..=right).map(|x| (x, y))).map(|by| (y, by));
        let (first, by) = (0..rows).find_map(row).unwrap_or((rows, 2));
        let top = first + 1 - by;
        let (last, by) = (0..rows).rev().find_map(row).unwrap_or((0, 2));
        let bottom = last - 1 + by;
        Extends {
            left,
            top,
            right,
            bottom,
        }
    }

    /// C `bound_digging()`: the rock and walls at the edges of the level
    /// cannot be dug, and those beyond not be passed either.
    // C: mkmaze.c bound_digging
    pub fn bound_digging(&mut self) {
        // not modelled: Is_earthlevel, where everything can be dug (M6c)
        let e = self.get_level_extends();
        for x in 0..COLNO as i32 {
            for y in 0..ROWNO as i32 {
                let c = at(x, y);
                let tile = self.level.get_tile(c);
                if !tile.is_stwall() {
                    continue; // C IS_STWALL
                }
                if y <= e.top || y >= e.bottom || x <= e.left || x >= e.right {
                    let sq = self.level.sq.entry(c).or_default();
                    sq.nondiggable = true;
                    sq.nonpasswall |= y < e.top || y > e.bottom || x < e.left || x > e.right;
                }
            }
        }
    }
}
