//! How a monster moves (W1; C mondata.c `locomotion`, `stagger`, `can_track`).

use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSize;
use nethacked_i18n::Gait;

use crate::world::SimulationWorld;

/// The test of C `locomotion` and `stagger`: which row of verbs `ptr` has.
/// The verb itself is `Messages::locomotion` or `Messages::stagger`.
// C: mondata.c locomotion, stagger
pub fn gait(ptr: &MonsterDef) -> Gait {
    if is_floater(ptr) {
        Gait::Floats
    } else if is_flyer(ptr) && ptr.size <= MonsterSize::Small {
        Gait::Flutters
    } else if is_flyer(ptr) {
        Gait::Flies
    } else if slithy(ptr) {
        Gait::Slithers
    } else if amorphous(ptr) {
        Gait::Oozes
    } else if ptr.speed == 0 {
        Gait::Immobile
    } else if nolimbs(ptr) {
        Gait::Crawls
    } else {
        Gait::Walks
    }
}

impl SimulationWorld {
    /// C `can_track(ptr)`: the type follows the hero's track; every type does
    /// while she wields Excalibur.
    // C: mondata.c can_track
    pub fn can_track(&self, ptr: &MonsterDef) -> bool {
        let uwep = self.worn.uwep.and_then(|id| self.arena.items.get(id));
        uwep.is_some_and(|w| w.artifact_id.as_deref() == Some("ART_EXCALIBUR")) || haseyes(ptr)
    }
}
