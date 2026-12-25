//! Light that is no fire: Sunsword, and gold dragon scales worn as a suit (C
//! artifact.c, light.c, and the artifact's part of timeout.c).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::{ArtiLight, Messages};
use nethacked_types::Buc;

use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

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
            || self
                .get_artifact(obj)
                .is_some_and(|a| self.ruleset.artifacts[a].id == "ART_SUNSWORD")
    }

    /// The branch of `begin_burn(obj, FALSE)` of C for an artifact light: no
    /// timer, it only shines.
    // C: part of `begin_burn` (timeout.c)
    pub(crate) fn begin_artifact_light(&mut self, obj: ItemId) {
        self.arena.items[obj].obj.lamplit = true;
        // not modelled: new_light_source, the monsters' lights (vision, M7)
    }

    /// The branch of C `end_burn(obj, FALSE)`: no timer runs.
    // C: part of end_burn (timeout.c)
    pub(crate) fn end_artifact_light(&mut self, obj: ItemId) {
        // not modelled: del_light_source, the monsters' lights (vision, M7)
        self.arena.items[obj].obj.lamplit = false;
    }

    /// C `arti_light_radius(obj)`: 0 for what does not shine.
    // C: light.c arti_light_radius
    pub(crate) fn arti_light_radius(&self, obj: ItemId) -> i32 {
        if !self.arena.items[obj].obj.lamplit || !self.artifact_light(obj) {
            return 0;
        }
        if self.worn.uskin == Some(obj) {
            return 1; // embedded scales have minimum radiance
        }
        let mail = self.otyp(obj) == Some(K::GOLD_DRAGON_SCALE_MAIL);
        let res = match self.arena.items[obj].buc {
            Buc::Blessed => 3,
            Buc::Uncursed => 2,
            Buc::Cursed => 1,
        };
        res + i32::from(mail)
    }

    /// C `obj_adjust_light_radius(obj, new_radius)`: the lights are read off
    /// the objects, so only the view goes stale.
    // C: light.c obj_adjust_light_radius
    fn obj_adjust_light_radius(&mut self) {
        self.vision.full_recalc = true;
    }

    /// C `maybe_adjust_light(obj, old_range)`: an artifact's light that a
    /// blessing or a curse made stronger or weaker than `old_range`.
    // C: mkobj.c maybe_adjust_light
    pub(crate) fn maybe_adjust_light(
        &mut self,
        obj: ItemId,
        old_range: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let delta = self.arti_light_radius(obj) - old_range;
        if delta == 0 {
            return;
        }
        self.obj_adjust_light_radius();
        let Some(at) = self.get_obj_location(obj).filter(|_| !self.blind()) else {
            return;
        };
        let plural = self.is_plural(obj);
        let what = if self.last_msg(events) == PlnMsg::ObjGlows {
            let one = self.arena.items[obj].quantity == 1;
            Messages::it_or_they(one, self.locale).to_string()
        } else if self.is_carried(obj) || self.cansee(at) {
            self.yname2_observe(obj)
        } else {
            return;
        };
        let line = Messages::shines_differently(&what, plural, delta, self.locale);
        say(events, &line);
    }

    /// C `arti_light_description(obj)`: how strongly it shines.
    // C: light.c arti_light_description
    pub(crate) fn arti_light_description(&self, obj: ItemId) -> ArtiLight {
        match self.arti_light_radius(obj) {
            4 => ArtiLight::Radiantly,
            3 => ArtiLight::Brilliantly,
            2 => ArtiLight::Brightly,
            1 => ArtiLight::Dimly,
            _ => ArtiLight::Strangely,
        }
    }
}
