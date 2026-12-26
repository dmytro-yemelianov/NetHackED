//! What the hero sees and senses: the squares in view (C `viz_array`), the
//! monsters she sees, spots and senses (display.h), and the perception the
//! map is drawn from. How the view is computed is in `recalc`, what blocks
//! it in `block`, which monsters she makes out in `spot`, and `fresh` keeps
//! the view computed while the stored one is stale.

use std::collections::HashSet;
use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_dungeon::Squares;
use nethacked_types::{BranchId, Coord};

use crate::world::SimulationWorld;

mod block;
mod fresh;
mod plight;
mod recalc;
mod spot;

pub(crate) use block::is_lightblocker_mappear;
pub(crate) use fresh::Fresh;
pub(crate) use plight::way_of;
pub use plight::{HeroPlight, UEvent, UTrapType};
pub use spot::{
    MONSEEN_DETECT, MONSEEN_INFRAVIS, MONSEEN_NORMAL, MONSEEN_SEEINVIS, MONSEEN_TELEPAT,
    MONSEEN_WARNMON, MONSEEN_XRAYVIS,
};

/// What the hero can see for the moment (C `viz_array`, `gv.vision_full_recalc`).
/// Not saved. Stale by default, and whenever what it was computed for has
/// changed ([`ViewKey`]): every reader then computes afresh.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vision {
    /// C `couldsee` (`COULD_SEE`): squares with a clear path from the hero,
    /// also while she is blind.
    pub couldsee: Squares,
    /// C `cansee` (`IN_SIGHT`): squares in sight.
    pub cansee: Squares,
    /// C `templit` (`TEMP_LIT`): squares a lamp or a glowing monster lights.
    pub templit: Squares,
    /// C `gv.vision_full_recalc`: a full recalculation is due.
    pub full_recalc: bool,
    /// What this view was computed for.
    pub computed_for: Option<ViewKey>,
    /// The squares whose terrain blocked the view when it was computed, as
    /// `block_point` and `unblock_point` have announced their changes since.
    pub opaque: Squares,
    /// The light of monsters (C `LS_MONSTER` sources) and of the lit objects
    /// they carry, that the view was computed with: they move without making
    /// it stale, as in C, where `movemon` asks for a recalculation after the
    /// monsters' turn.
    pub glowing: Vec<(Coord, usize)>,
}

/// What a view depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewKey {
    /// The level.
    pub level: (BranchId, usize),
    /// The hero's square.
    pub hero: Coord,
    /// `DungeonLevel::revision`: the changes of the terrain.
    pub revision: u64,
    pub blind: bool,
    /// The squares with a boulder or a mimic that blocks the view.
    pub things: Squares,
    /// The lit objects on the floor or the hero's: where, and how far they
    /// shine; 0 for the square a camera's flash lights.
    pub lamps: Vec<(Coord, usize)>,
    pub plight: HeroPlight,
}

/// A view as a reader gets it: the world's own, or the fresh one kept.
enum Seen<'a> {
    Own(&'a Vision),
    Fresh(Arc<Vision>),
}

impl std::ops::Deref for Seen<'_> {
    type Target = Vision;

    fn deref(&self) -> &Vision {
        match self {
            Seen::Own(view) => view,
            Seen::Fresh(view) => view,
        }
    }
}

impl SimulationWorld {
    /// The view as C's readers have it: the stored one, or a fresh one when it
    /// is stale.
    fn view(&self) -> Seen<'_> {
        let key = self.view_key();
        if self.vision.computed_for.as_ref() == Some(&key) {
            Seen::Own(&self.vision)
        } else {
            Seen::Fresh(self.fresh_view(key))
        }
    }

    /// The squares in sight and the monsters the hero spots (C `cansee`,
    /// `canspotmon`), as the map shows them: C has done a recalculation that
    /// is due before it waits for a command.
    pub fn compute_perception(&self) -> (HashSet<Coord>, HashSet<ActorId>) {
        if !self.arena.actors.contains_key(self.player_id) {
            return (HashSet::new(), HashSet::new());
        }
        let due = self.vision.full_recalc || self.vision.glowing != self.moving_lights();
        let view = match due {
            true => Seen::Fresh(self.fresh_view(self.view_key())),
            false => self.view(),
        };
        let monsters = self.arena.actors.iter();
        let spotted = monsters
            // column 0: a parked guard, or a companion between two levels
            .filter(|(_, m)| {
                !m.is_dead && m.coord.x != 0 && (self.seen_in(&view, m) || self.sensemon(m))
            })
            .filter(|(id, m)| {
                // a cloud hides who is in it (C newsym)
                let hidden = view.cansee.contains(m.coord) && self.shown_region(m.coord).is_some();
                *id == self.player_id || !hidden
            })
            .map(|(id, _)| id)
            .collect();
        let mut squares = HashSet::with_capacity(view.cansee.len());
        squares.extend(view.cansee.iter());
        (squares, spotted)
    }

    /// C `couldsee(x, y)` (vision.h): a clear path from the hero to `c`,
    /// whether or not it is lit.
    // C: vision.h couldsee
    pub fn couldsee(&self, c: Coord) -> bool {
        self.view().couldsee.contains(c)
    }

    /// C `cansee(x, y)` (vision.h): `c` is in the hero's sight.
    // C: vision.h cansee
    pub fn cansee(&self, c: Coord) -> bool {
        self.view().cansee.contains(c)
    }

    /// C `m_cansee(mon, x, y)` (vision.h): a clear path from the monster to
    /// `c`. As in C it does not ask whether the monster is blind.
    // C: vision.h m_cansee
    pub fn m_cansee(&self, mon: ActorId, c: Coord) -> bool {
        let Some(from) = self.arena.actors.get(mon).map(|m| m.coord) else {
            return false;
        };
        self.clear_between(from, c)
    }

    /// C `clear_path(ax, ay, bx, by)`: nothing between two squares blocks
    /// the sight, whoever stands on them (a steed is off C's map).
    pub(crate) fn clear_between(&self, a: Coord, b: Coord) -> bool {
        let things = self.blocking_things();
        let is_clear = |c: Coord| !self.terrain_blocks(c) && !things.contains(c);
        nethacked_dungeon::clear_path(is_clear, a, b)
    }

    /// C `m_canseeu(mon)` (vision.h): the monster, if it is not blind, sees
    /// the hero: she is not invisible to it and has a clear path to it.
    // C: vision.h m_canseeu
    pub fn m_canseeu(&self, mon: ActorId) -> bool {
        let Some(m) = self.arena.actors.get(mon) else {
            return false;
        };
        let perceives = || {
            let def = self.ruleset.monster_for_actor(m);
            def.is_some_and(nethacked_data::mondata::perceives)
        };
        (!self.invis() || perceives()) && !self.plight.uinwater && self.couldsee(m.coord)
    }
}
