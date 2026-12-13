//! What the hero sees and senses (C display.h `canseemon`, `canspotmon`,
//! `sensemon`, `tp_sensemon`) and the perception the engine computes for
//! the map. Moved out of `world.rs` and `props/effects.rs` by X1 so that lane
//! `sight` owns it; behaviour unchanged.

use std::collections::BTreeSet;

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::Prop;
use nethacked_types::Coord;

use crate::props::effects::dist2;
use crate::world::SimulationWorld;

mod plight;

pub use plight::{HeroPlight, UTrapType};

/// What the hero can see for the moment (C `viz_array`, `gv.vision_full_recalc`):
/// the squares that could be seen, those in sight, and those that are lit. Not
/// saved. It remembers the hero's square and the level's change counter it was
/// computed for; a view whose square or counter differs is stale, and every
/// reader then computes afresh. Stale by default. S1 fills it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vision {
    /// C `couldsee`: squares with a clear path from the hero.
    pub couldsee: BTreeSet<Coord>,
    /// C `cansee`: squares in sight.
    pub cansee: BTreeSet<Coord>,
    /// C `levl[x][y].lit` as the hero's view uses it, for the moment.
    pub lit: BTreeSet<Coord>,
    /// C `gv.vision_full_recalc`: a full recalculation is due.
    pub full_recalc: bool,
    /// The hero's square and the level's `revision` this view was computed for.
    pub computed_for: Option<(Coord, u64)>,
}

impl Vision {
    /// Whether the view must be computed again for the hero at `hero` on a
    /// level at `revision`.
    pub fn is_stale(&self, hero: Coord, revision: u64) -> bool {
        self.computed_for != Some((hero, revision))
    }
}

impl SimulationWorld {
    /// Compute tile visibility and monster perception for the hero, taking into account:
    /// - Field of View (FOV)
    /// - Light sources (carried lit oil lamps / magic lamps / candles)
    /// - Room darkness
    /// - Blindness intrinsic
    /// - Telepathy (C `tp_sensemon`: blind, or in range of a worn item)
    pub fn compute_perception(
        &self,
    ) -> (
        std::collections::HashSet<Coord>,
        std::collections::HashSet<ActorId>,
    ) {
        use std::collections::HashSet;

        let Some(player) = self.arena.actors.get(self.player_id) else {
            return (HashSet::new(), HashSet::new());
        };
        let p_coord = player.coord;
        let is_blind = self.blind();

        // 1. Gather all active light sources in the level
        let mut light_sources: Vec<(Coord, u32)> = Vec::new();

        // Check player carried items for lit lamp
        let carried = self.invent();
        for iid in carried {
            if let Some(it) = self.arena.items.get(iid) {
                if let Some(arch) = self.ruleset.item(&it.name) {
                    if arch.is_light_source() && it.obj.lamplit {
                        let radius = arch.light_radius(it.quantity, it.enchantment);
                        if radius > 0 {
                            light_sources.push((p_coord, radius));
                        }
                    }
                }
            }
        }

        // Compute standard FOV (radius 8)
        let fov = nethacked_dungeon::compute_fov(&self.level, p_coord, 8);
        // Compute illumination from light sources
        let illuminated = nethacked_dungeon::compute_illumination(&self.level, &light_sources);

        // Determine visible tiles
        let mut visible_tiles = HashSet::new();
        for &c in &fov {
            let dist = p_coord.chebyshev_distance(c) as u32;
            let is_dark = self.level.is_dark_at(c);
            let is_lit = illuminated.contains(&c);
            if nethacked_core::lighting::can_see_tile(is_blind, dist, is_dark, is_lit) {
                visible_tiles.insert(c);
            }
        }

        // C canspotmon: in sight (no monster is invisible yet), or sensed.
        let spotted =
            |m: &nethacked_arena::ActorRecord| visible_tiles.contains(&m.coord) || self.sensemon(m);
        let monsters = self.arena.actors.iter();
        let detected_monsters = monsters
            .filter(|(_, m)| !m.is_dead && spotted(m))
            .map(|(id, _)| id)
            .collect();

        (visible_tiles, detected_monsters)
    }

    /// C `canseemon(mon)`: the hero sees the monster with her eyes; what she
    /// senses does not count. Not modelled: infravision (M6); a long worm's
    /// tail, an invisible or a hidden monster (M5).
    // C: display.h _canseemon
    pub(crate) fn canseemon(&self, mon: &ActorRecord) -> bool {
        self.compute_perception().0.contains(&mon.coord)
    }

    /// C `canspotmon(mon)`: the hero sees the monster or senses it.
    // C: display.h canspotmon
    pub(crate) fn canspotmon(&self, mon: &ActorRecord) -> bool {
        self.canseemon(mon) || self.sensemon(mon)
    }

    /// C `sensemon(mon)`: monster detection, or telepathy. Not modelled:
    /// being engulfed or underwater (M5, M6) and Warn_of_mon (M7).
    // C: display.h _sensemon
    pub(crate) fn sensemon(&self, mon: &ActorRecord) -> bool {
        self.h_or_e(Prop::DetectMonsters) || self.tp_sensemon(mon)
    }

    /// C `tp_sensemon(mon)`: a monster with a mind, sensed while blind
    /// with telepathy, or within `u.unblind_telepat_range` of a worn
    /// telepathy item.
    // C: display.h _tp_sensemon
    pub(crate) fn tp_sensemon(&self, mon: &ActorRecord) -> bool {
        let mindless = self
            .ruleset
            .monster_for_actor(mon)
            .is_some_and(|d| d.mindless);
        if mindless {
            return false;
        }
        let range = self.unblind_telepat_range();
        (self.blind() && self.blind_telepat())
            || (self.unblind_telepat() && dist2(mon.coord, self.hero_coord()) <= range)
    }
}

// The stubs of S1 (X1): each keeps today's answer until the card replaces its body.
impl SimulationWorld {
    /// C `couldsee(x, y)` (vision.h): a clear path from the hero to `c`,
    /// whether or not it is lit. Stub (S1): today's field of view.
    // C: vision.h couldsee
    pub fn couldsee(&self, c: Coord) -> bool {
        self.entered_stub("couldsee");
        let radius = nethacked_types::BOLT_LIM as usize;
        nethacked_dungeon::compute_fov(&self.level, self.hero_coord(), radius).contains(&c)
    }

    /// C `cansee(x, y)` (vision.h): `c` is in the hero's sight. Stub (S1):
    /// today's perception.
    // C: vision.h cansee
    pub fn cansee(&self, c: Coord) -> bool {
        self.entered_stub("cansee");
        self.compute_perception().0.contains(&c)
    }

    /// C `m_cansee(mon, x, y)` (vision.h): a clear path from the monster to
    /// `c`. Stub (S1): today's field of view from the monster's square.
    // C: vision.h m_cansee
    pub fn m_cansee(&self, mon: ActorId, c: Coord) -> bool {
        self.entered_stub("m_cansee");
        let Some(from) = self.arena.actors.get(mon).map(|m| m.coord) else {
            return false;
        };
        let radius = nethacked_types::BOLT_LIM as usize;
        nethacked_dungeon::compute_fov(&self.level, from, radius).contains(&c)
    }

    /// C `m_canseeu(mon)` (vision.h): the monster may see the hero. Stub
    /// (S1): the monster's square is one the hero could see.
    // C: vision.h m_canseeu
    pub fn m_canseeu(&self, mon: ActorId) -> bool {
        self.entered_stub("m_canseeu");
        let Some(at) = self.arena.actors.get(mon).map(|m| m.coord) else {
            return false;
        };
        self.couldsee(at)
    }

    /// C `does_block(x, y)` (vision.c): the square blocks the view. Stub
    /// (S1): today's test of the tile.
    // C: vision.c does_block
    pub fn does_block(&self, c: Coord) -> bool {
        self.entered_stub("does_block");
        !self.level.is_transparent(c)
    }

    /// C `block_point(x, y)` (vision.c): a door, a boulder or digging made `c`
    /// block the view. Stub (S1): nothing.
    // C: vision.c block_point
    pub fn block_point(&mut self, _c: Coord) {
        self.entered_stub("block_point");
    }

    /// C `unblock_point(x, y)` (vision.c): `c` no longer blocks the view. Stub
    /// (S1): nothing.
    // C: vision.c unblock_point
    pub fn unblock_point(&mut self, _c: Coord) {
        self.entered_stub("unblock_point");
    }

    /// C `vision_recalc(control)` (vision.c): compute what the hero sees into
    /// [`SimulationWorld::vision`]. Called where C calls it. Stub (S1): nothing.
    // C: vision.c vision_recalc
    pub fn vision_recalc(&mut self) {
        self.entered_stub("vision_recalc");
    }
}
