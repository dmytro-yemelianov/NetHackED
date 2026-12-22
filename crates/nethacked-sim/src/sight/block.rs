//! What blocks the hero's view (vision.c): the terrain, boulders, and mimics
//! that look like a wall, a door, a tree or a boulder.

use nethacked_arena::{ActorRecord, ItemLocation, ItemRecord, MApType};
use nethacked_data::symbols::cmap::{S_hcdoor, S_ndoor, S_tree, S_vcdoor};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::{ClearGrid, Squares};
use nethacked_types::{Coord, DoorState, ItemClass, Tile, COLNO, ROWNO};

use crate::actions::equipment::resolve_item_def;
use crate::region::squares;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `does_block(x, y, lev)` (vision.c): something at `c` blocks the view.
    // C: vision.c does_block
    pub fn does_block(&self, c: Coord) -> bool {
        self.terrain_blocks(c) || self.thing_blocks(c)
    }

    /// The tile at `c`. The map of a broken save is viewed before the load
    /// refuses it: what it lacks is stone.
    pub(super) fn viewed_tile(&self, c: Coord) -> &Tile {
        let column = self.level.tiles.get(c.x);
        column.and_then(|col| col.get(c.y)).unwrap_or(&Tile::Stone)
    }

    /// The terrain part of `does_block`.
    // C: part of `does_block` (vision.c)
    pub(super) fn terrain_blocks(&self, c: Coord) -> bool {
        match self.viewed_tile(c) {
            Tile::Door { state, trapped } => {
                *trapped || matches!(state, DoorState::Closed | DoorState::Locked)
            }
            // a raised bridge leaves the moat open to view (DRAWBRIDGE_UP is
            // not obstructed); its portcullis is a square of its own
            tile => {
                tile.is_obstructed()
                    || matches!(tile, Tile::Cloud | Tile::LavaWall)
                    || tile.is_waterwall()
                    || (self.plight.uinwater && tile.is_moat())
            }
        }
    }

    /// A boulder, a mimic or a cloud of gas at `c` blocks the view.
    // C: part of `does_block` (vision.c)
    fn thing_blocks(&self, c: Coord) -> bool {
        let mut items = self.arena.items.values();
        let mut monsters = self.arena.actors.values();
        items.any(|item| self.boulder_at(item) == Some(c))
            || monsters.any(|mon| mon.coord == c && self.is_blocking_mimic(mon))
            || self.visible_region_at(c).is_some()
    }

    /// The squares with a boulder, a mimic or a cloud that blocks the view.
    pub(super) fn blocking_things(&self) -> Squares {
        let items = self.arena.items.values();
        let monsters = self.arena.actors.values();
        let mimics = monsters.filter(|mon| self.is_blocking_mimic(mon));
        let clouds = self.level.regions.iter().filter(|r| r.visible);
        items
            .filter_map(|item| self.boulder_at(item))
            .chain(mimics.map(|mon| mon.coord))
            .chain(clouds.flat_map(squares))
            .collect()
    }

    /// Where `item` lies, if it is a boulder on the floor.
    fn boulder_at(&self, item: &ItemRecord) -> Option<Coord> {
        match item.location {
            ItemLocation::Floor(at) if item.class == ItemClass::Rock => {
                let def = resolve_item_def(item, &self.ruleset)?;
                (def.id == Some(K::BOULDER)).then_some(at)
            }
            _ => None,
        }
    }

    /// A monster whose disguise blocks the view, unless it is invisible and
    /// the hero cannot see that.
    // C: part of `does_block` (vision.c)
    fn is_blocking_mimic(&self, mon: &ActorRecord) -> bool {
        is_lightblocker_mappear(mon) && !mon.is_dead && (!mon.mon.minvis || self.see_invisible())
    }

    /// The squares whose terrain blocks the view: the terrain part of C's
    /// `viz_clear`.
    pub(super) fn opaque_terrain(&self) -> Squares {
        let mut opaque = Squares::default();
        for y in 0..ROWNO {
            for x in 1..COLNO {
                let c = Coord::new_unchecked(x, y);
                if self.terrain_blocks(c) {
                    opaque.insert(c);
                }
            }
        }
        opaque
    }

    /// C `viz_clear` and its pointers for the level as it is.
    // C: part of `vision_reset` (vision.c)
    pub(super) fn clear_grid(&self, things: &Squares) -> ClearGrid {
        clear_grid_of(&self.opaque_terrain(), things)
    }

    /// C `block_point(x, y)` (vision.c): a door, a boulder or a mimic now
    /// blocks the view at `c`. What the hero sees changes with the next
    /// recalculation, which is due if she could see the square.
    // C: vision.c block_point
    pub fn block_point(&mut self, c: Coord) {
        self.note_point(c);
    }

    /// C `unblock_point(x, y)` (vision.c): `c` no longer blocks the view.
    // C: vision.c unblock_point
    pub fn unblock_point(&mut self, c: Coord) {
        self.note_point(c);
    }

    /// C `recalc_block_point(x, y)` (vision.c): `c` blocks the view or not,
    /// whichever it does now.
    // C: vision.c recalc_block_point
    pub fn recalc_block_point(&mut self, c: Coord) {
        if self.does_block(c) {
            self.block_point(c);
        } else {
            self.unblock_point(c);
        }
    }

    /// What C's two functions share. The grid of clear squares is made anew by
    /// each recalculation, so nothing is kept here; but the caller announces
    /// the change of the square, so that the view it was seen with stays good
    /// until C recalculates (a door a monster opens shows what is behind it
    /// after its move, not during it). The one change of the terrain since
    /// the view is the caller's only if it is at `c`: C never brings an older
    /// view back (vision.c:865-907), so another one keeps the view stale.
    fn note_point(&mut self, c: Coord) {
        let (blocks, opaque) = (self.thing_blocks(c), self.terrain_blocks(c));
        let vision = &mut self.vision;
        if let Some(key) = &mut vision.computed_for {
            let own = vision.opaque.contains(c) != opaque;
            if key.revision + 1 == self.level.revision && own {
                key.revision = self.level.revision;
                match opaque {
                    true => vision.opaque.insert(c),
                    false => vision.opaque.remove(c),
                }
            }
            match blocks {
                true => key.things.insert(c),
                false => key.things.remove(c),
            }
        }
        if [&vision.couldsee, &vision.cansee, &vision.templit]
            .iter()
            .any(|seen| seen.contains(c))
        {
            vision.full_recalc = true;
        }
    }
}

/// The grid of the squares that neither the terrain nor a thing blocks.
// C: part of `vision_reset` (vision.c)
pub(super) fn clear_grid_of(opaque: &Squares, things: &Squares) -> ClearGrid {
    let mut clear = Squares::default();
    for y in 0..ROWNO {
        for x in 1..COLNO {
            let c = Coord::new_unchecked(x, y);
            if !opaque.contains(c) && !things.contains(c) {
                clear.insert(c);
            }
        }
    }
    ClearGrid::new(clear)
}

/// C `is_lightblocker_mappear(mon)` (monst.h).
// C: monst.h is_lightblocker_mappear
pub(crate) fn is_lightblocker_mappear(mon: &ActorRecord) -> bool {
    let look = mon.mon.mappearance as usize;
    match mon.mon.m_ap_type {
        MApType::Object => look == usize::from(K::BOULDER.obj_index().c_otyp()),
        MApType::Furniture => look < S_ndoor || [S_hcdoor, S_vcdoor, S_tree].contains(&look),
        MApType::Nothing | MApType::Monster => false,
    }
}
