//! C `detect.c` `premap_detect`: the hero knows a level of Sokoban before she sees it.

use nethacked_data::ItemKindId as K;
use nethacked_dungeon::{W_NONDIGGABLE, W_NONPASSWALL};
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// C `SVALL` (rm.h): seen from every angle.
pub(super) const SVALL: u8 = 0xFF;

impl SimulationWorld {
    /// The rock outside the map of a level of Sokoban.
    // C: detect.c skip_premap_detect
    fn skip_premap_detect(&self, c: Coord) -> bool {
        *self.level.get_tile(c) == Tile::Stone
            && self.level.wall_info(c) & (W_NONDIGGABLE | W_NONPASSWALL) != 0
    }

    /// The hero knows the ground, the boulders and the traps of the level.
    // C: detect.c premap_detect
    pub fn premap_detect(&mut self, _events: &mut Vec<GameEvent>) {
        let remembers = self.level.flags.hero_memory;
        for x in 1..COLNO {
            for y in 0..ROWNO {
                let c = Coord::new_unchecked(x, y);
                if self.skip_premap_detect(c) {
                    continue;
                }
                self.level.set_seenv(c, SVALL);
                if matches!(self.level.get_tile(c), Tile::SecretDoor { .. }) {
                    // the door's mask is C's `wall_info`
                    self.level.set_wall_info(c, 0);
                    let (locked, trapped) = (false, false);
                    self.level.set_tile(c, Tile::SecretDoor { locked, trapped });
                }
                if remembers {
                    // C's `waslit`
                    let mut ground = self.ground_at(c);
                    ground.lit = true;
                    self.remember_ground(c, self.terrain_glyph(c), ground);
                    if let Some(obj) = self.sobj_here(K::BOULDER, c) {
                        self.map_object(c, obj);
                    }
                }
            }
        }
        let traps: Vec<Coord> = self.level.traps.keys().copied().collect();
        for c in traps {
            if let Some(ttmp) = self.level.traps.get_mut(&c) {
                ttmp.tseen = true;
            }
            if remembers {
                self.map_trap(c);
            }
        }
    }

    /// The hero remembers the seen trap at the square, and nothing on top of it.
    // C: display.c map_trap
    fn map_trap(&mut self, c: Coord) {
        let Some(glyph) = self.trap_glyph(c) else {
            return;
        };
        self.level.remembered_unseen.remove(&c);
        self.level.remember(c, glyph, None);
        let trap = self.known_trap(c);
        let saw = self.level.last_seen.entry(c).or_default();
        (saw.trap, saw.object) = (trap, None);
    }
}
