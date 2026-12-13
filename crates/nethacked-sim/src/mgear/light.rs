//! Light that is no fire: Sunsword, and gold dragon scales worn as a suit (C
//! artifact.c, light.c, and the artifact's part of timeout.c).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::ArtiLight;
use nethacked_types::Buc;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `artifact_light(obj)`: it gives light without burning. Gold dragon
    /// scales do so only while `owornmask` has `W_ARM`.
    // C: artifact.c artifact_light
    pub fn artifact_light(&self, obj: ItemId) -> bool {
        let Some(item) = self.arena.items.get(obj) else {
            return false;
        };
        let scales = matches!(
            self.otyp(obj),
            Some(K::GOLD_DRAGON_SCALE_MAIL | K::GOLD_DRAGON_SCALES)
        );
        (scales && item.obj.owornmask & WornMask::W_ARM.bits() != 0)
            || item.artifact_id.as_deref() == Some("ART_SUNSWORD")
    }

    /// The branch of C `begin_burn(obj, FALSE)` for an artifact light: no
    /// timer, it only shines.
    // C: part of begin_burn (timeout.c)
    pub(crate) fn begin_artifact_light(&mut self, obj: ItemId) {
        self.arena.items[obj].obj.lamplit = true;
        // not modelled: new_light_source, the monsters' lights (vision, M6)
    }

    /// The branch of C `end_burn(obj, FALSE)`: no timer runs.
    // C: part of end_burn (timeout.c)
    pub(crate) fn end_artifact_light(&mut self, obj: ItemId) {
        // not modelled: del_light_source, the monsters' lights (vision, M6)
        self.arena.items[obj].obj.lamplit = false;
    }

    /// C `arti_light_description(obj)`: how strongly it shines, by C's
    /// `arti_light_radius`.
    // C: light.c arti_light_description, arti_light_radius
    pub(crate) fn arti_light_description(&self, obj: ItemId) -> ArtiLight {
        // not modelled: uskin, the scales of a polymorphed hero (M7)
        if !self.arena.items[obj].obj.lamplit || !self.artifact_light(obj) {
            return ArtiLight::Strangely;
        }
        let mail = self.otyp(obj) == Some(K::GOLD_DRAGON_SCALE_MAIL);
        match (self.arena.items[obj].buc, mail) {
            (Buc::Blessed, true) => ArtiLight::Radiantly, // 4
            (Buc::Blessed, false) | (Buc::Uncursed, true) => ArtiLight::Brilliantly, // 3
            (Buc::Uncursed, false) | (Buc::Cursed, true) => ArtiLight::Brightly, // 2
            (Buc::Cursed, false) => ArtiLight::Dimly,     // 1
        }
    }
}
