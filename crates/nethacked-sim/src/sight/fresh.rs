//! The last view computed for a reader while the stored one is stale. A
//! reader asks many times between two recalculations, so it is kept with all
//! it was computed from, and computed again only when one of those changed.
//! What blocks the view changes less often still, and is kept the same way.

use std::sync::{Arc, Mutex, PoisonError};

use nethacked_dungeon::{ClearGrid, DungeonLevel, Squares};

use super::block::clear_grid_of;
use super::{ViewKey, Vision};
use crate::world::SimulationWorld;

/// Not part of the game: not saved, and empty in a clone.
#[derive(Debug, Default)]
pub(crate) struct Fresh(Mutex<Option<Kept>>, Mutex<Option<Arc<Blocked>>>);

impl Clone for Fresh {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// A view and what it read that its [`ViewKey`] and `glowing` do not hold.
#[derive(Debug)]
struct Kept {
    view: Arc<Vision>,
    light: LightRead,
}

/// The light of the level (`DungeonLevel::lit_at`), which `revision` does not
/// count. It is compared by value: the fields are public.
#[derive(Debug)]
struct LightRead {
    lit: Option<Vec<Vec<bool>>>,
    is_dark: bool,
    /// The bounds of each room and whether it is dark.
    rooms: Vec<RoomLight>,
}

/// What blocks the view: `opaque_terrain` of a `revision`, under water or
/// not, and the grid it makes with the things that block.
#[derive(Debug)]
pub(super) struct Blocked {
    of: (u64, bool),
    things: Squares,
    pub(super) opaque: Squares,
    pub(super) grid: ClearGrid,
}

type RoomLight = (usize, usize, usize, usize, bool);

fn room_lights(level: &DungeonLevel) -> impl Iterator<Item = RoomLight> + '_ {
    let rooms = level.rooms.iter();
    rooms.map(|r| (r.x1, r.x2, r.y1, r.y2, r.is_dark))
}

impl LightRead {
    fn of(level: &DungeonLevel) -> Self {
        Self {
            lit: level.lit.clone(),
            is_dark: level.is_dark,
            rooms: room_lights(level).collect(),
        }
    }

    fn is_of(&self, level: &DungeonLevel) -> bool {
        self.is_dark == level.is_dark
            && self.rooms.iter().copied().eq(room_lights(level))
            && self.lit == level.lit
    }
}

impl SimulationWorld {
    /// What blocks the view with `things` in it, from what is kept while the
    /// terrain and the things are the same.
    pub(super) fn blocked(&self, things: &Squares) -> Arc<Blocked> {
        let of = (self.level.revision, self.plight.uinwater);
        let mut kept = self.fresh.1.lock().unwrap_or_else(PoisonError::into_inner);
        let terrain = kept.as_ref().filter(|blocked| blocked.of == of);
        if let Some(blocked) = terrain.filter(|blocked| blocked.things == *things) {
            return blocked.clone();
        }
        let opaque = terrain.map_or_else(|| self.opaque_terrain(), |blocked| blocked.opaque);
        let blocked = Arc::new(Blocked {
            of,
            things: *things,
            opaque,
            grid: clear_grid_of(&opaque, things),
        });
        *kept = Some(blocked.clone());
        blocked
    }

    /// [`Self::view_from_here`], of which `key` is the key, from the one kept
    /// when nothing it was computed from has changed.
    pub(super) fn fresh_view(&self, key: ViewKey) -> Arc<Vision> {
        let mut kept = self.fresh.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(Kept { view, light }) = &*kept {
            let same = view.computed_for.as_ref() == Some(&key)
                && view.glowing == self.moving_lights()
                && light.is_of(&self.level);
            if same {
                return view.clone();
            }
        }
        let view = Arc::new(self.view_for(key));
        let light = LightRead::of(&self.level);
        *kept = Some(Kept {
            view: view.clone(),
            light,
        });
        view
    }
}
