//! The legacy zap's level: the tiles it crosses and what it changes there.

use super::{Disclosure, Geography, GeographyFacts};
use nethacked_core::engraving::Engraving;
use nethacked_dungeon::DungeonLevel;
use nethacked_types::{Coord, Direction, Tile};

pub(super) struct LegacyGeography<'a> {
    pub(super) level: &'a mut DungeonLevel,
    pub(super) shown: &'a mut Vec<Disclosure>,
    /// C `u.uswallow` as the zap starts.
    pub(super) engulfed: bool,
}
impl<'a> LegacyGeography<'a> {
    pub(super) fn new(
        level: &'a mut DungeonLevel,
        shown: &'a mut Vec<Disclosure>,
        engulfed: bool,
    ) -> Self {
        Self {
            level,
            shown,
            engulfed,
        }
    }
}
impl GeographyFacts for LegacyGeography<'_> {
    fn engulfed(&self) -> bool {
        self.engulfed
    }
    fn tile(&self, coord: Coord) -> Tile {
        self.level.get_tile(coord).clone()
    }
    fn trajectory(&self, origin: Coord, dir: Direction, energy: u32) -> Vec<Coord> {
        nethacked_dungeon::trace_beam_path(self.level, origin, dir, energy)
    }
    fn engraving(&self, coord: Coord) -> Option<Engraving> {
        self.level.get_engraving(coord).cloned()
    }
}
impl Geography for LegacyGeography<'_> {
    fn disclose(&mut self, shown: Disclosure) {
        self.shown.push(shown);
    }
    fn reveal_secret_door(&mut self, coord: Coord) -> bool {
        let tile = self.level.get_tile_mut(coord);
        if matches!(tile, Tile::SecretDoor { .. }) {
            tile.reveal_secret_door();
            true
        } else {
            false
        }
    }
    fn collapse_drawbridge(&mut self, coord: Coord) {
        self.level.set_tile(coord, Tile::Moat);
    }
    fn break_door(&mut self, coord: Coord) {
        self.level.get_tile_mut(coord).break_door();
    }
    fn freeze_pool(&mut self, coord: Coord) {
        self.level.set_tile(coord, Tile::Ice { was_moat: false });
    }
    fn erase_engraving(&mut self, coord: Coord) {
        self.level.remove_engraving(coord);
    }
}
