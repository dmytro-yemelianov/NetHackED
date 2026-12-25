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

    /// C macro `ignitable(obj)`: it can burn; a magic lamp without its
    /// djinni cannot.
    // C: obj.h ignitable
    pub(crate) fn ignitable(&self, obj: ItemId) -> bool {
        match self.otyp(obj) {
            Some(K::BRASS_LANTERN | K::OIL_LAMP | K::POT_OIL) => true,
            Some(K::CANDELABRUM_OF_INVOCATION) => true,
            Some(K::MAGIC_LAMP) => self.spe(obj) > 0,
            _ => self.is_candle(obj),
        }
    }

    /// C `obj_is_burning(obj)`: it sheds light and `end_burn` darkens it.
    // C: light.c obj_is_burning
    pub(crate) fn obj_is_burning(&self, obj: ItemId) -> bool {
        self.arena.items[obj].obj.lamplit && (self.ignitable(obj) || self.artifact_light(obj))
    }

    /// C `obj_sheds_light(obj)`: so far, only burning objects shed light.
    // C: light.c obj_sheds_light
    pub(crate) fn obj_sheds_light(&self, obj: ItemId) -> bool {
        self.obj_is_burning(obj)
    }

    /// C `obj_split_light_source(src, dest)`: the part `dest` of a lit stack
    /// is lit too. The view is stale: fewer candles may shine less far.
    // C: light.c obj_split_light_source
    pub(crate) fn obj_split_light_source(&mut self, _src: ItemId, dest: ItemId) {
        self.arena.items[dest].obj.lamplit = true;
        self.vision.full_recalc = true;
    }

    /// C `obj_merge_light_sources(src, dest)`: the lit `src` goes into the lit
    /// `dest`; the same object twice is a candelabrum that got candles.
    // C: light.c obj_merge_light_sources
    pub(crate) fn obj_merge_light_sources(&mut self, src: ItemId, dest: ItemId) {
        if src != dest {
            self.end_burn(src, true); // extinguish candles
        }
        self.vision.full_recalc = true;
    }

    /// `Armor_off` and `Armor_gone`: gold dragon scales that shone until they
    /// were worn no longer go dark.
    // C: part of `Armor_off` and `Armor_gone` (do_wear.c)
    pub(crate) fn shines_no_more(&mut self, was: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let Some(otmp) = was.filter(|&o| !self.artifact_light(o)) else {
            return;
        };
        self.end_burn(otmp, false);
        if !self.blind() {
            let tobj = self.tobjnam_observe(otmp, Some("stop"));
            say(events, &Messages::stops_shining(&tobj, self.locale));
        }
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

    /// `doname`'s word for an artifact light, which a blind hero is not told.
    // C: part of `doname_base` (objnam.c)
    pub(crate) fn sees_arti_light(&self, obj: ItemId) -> Option<ArtiLight> {
        let shines = self.arena.items[obj].obj.lamplit && self.artifact_light(obj);
        (shines && !self.blind()).then(|| self.arti_light_description(obj))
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
