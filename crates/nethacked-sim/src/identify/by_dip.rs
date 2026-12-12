//! Dipping (C `potion.c` `H2Opotion_dip` and `potion_dip`, `trap.c`
//! `water_damage`) and rubbing (`apply.c` `dorub`): what the hero is told of
//! the object, which is named by its look.

use nethacked_arena::ItemId;
use nethacked_core::buc::dip_water;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{ItemClass, WaterType};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `potion_dip` of `obj` into `water`: it dilutes, glows, or nothing
    /// comes of it. The glow tells its blessing or curse.
    // C: part of `H2Opotion_dip` and `potion_dip` (potion.c)
    pub(crate) fn dip_into_water(
        &mut self,
        obj: ItemId,
        water: WaterType,
        events: &mut Vec<GameEvent>,
    ) {
        let mut res = water == WaterType::Plain && self.water_dilutes(obj, events);
        // the engine's water blesses or curses in one step, where C lifts a
        // curse or a blessing first, and its plain water lifts both
        let old = self.arena.items[obj].buc;
        let new = dip_water(water, old);
        let who = self.yobjnam2_observe(obj, None);
        let plural = self.is_plural(obj);
        if let Some(line) = Messages::dipped_glows(&who, plural, old, new, self.locale) {
            // not modelled: Blindfolded_only, a hero who dips the blindfold
            // itself; the name the hero knows of the water (M7)
            let useeit = !self.blind();
            if useeit {
                say(events, &line);
            }
            self.set_bknown(obj, useeit && !self.hallucination());
            res = true;
        }
        let item = &mut self.arena.items[obj];
        item.buc = new;
        if item.class == ItemClass::Potion && item.name.contains("water") {
            match water {
                WaterType::Holy => item.name = "potion of holy water".into(),
                WaterType::Unholy => item.name = "potion of unholy water".into(),
                WaterType::Plain => {}
            }
        }
        if !res {
            say(events, Messages::interesting(self.locale));
        }
    }

    /// `water_damage` of a potion: false for water and for any other object.
    // C: part of `water_damage` (trap.c)
    fn water_dilutes(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        // not modelled: odiluted, acid that explodes, and what water does to
        // a scroll, a spellbook, a container, a towel or iron (M7)
        let item = &self.arena.items[obj];
        let into = if item.class != ItemClass::Potion {
            return false;
        } else if item.name.contains("extra healing") {
            "potion of healing"
        } else if !item.name.contains("water") {
            "potion of water"
        } else {
            return false;
        };
        let ostr = self.cxname_observe(obj);
        say(events, &Messages::your_potion_dilutes(&ostr, self.locale));
        self.arena.items[obj].name = into.into();
        true
    }

    /// `potion_dip` of the potion `obj` into `potion`, which is used up, when
    /// they make `mixture`: an engine name of the new type.
    // C: part of `potion_dip` (potion.c)
    pub(crate) fn potions_mix(
        &mut self,
        obj: ItemId,
        potion: ItemId,
        mixture: &str,
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: a part of a stack, the explosion, the random result,
        // and the dilution (M7)
        let loc = self.locale;
        let (names, the_other) = (self.simpleonames(obj), self.thesimpleoname(potion));
        let one_of = self.arena.items[potion].quantity > 1;
        let plural = self.is_plural(obj);
        let line = Messages::potions_mix(&names, plural, one_of, &the_other, loc);
        say(events, &line);
        self.arena.destroy_item(potion);
        self.arena.items[obj].name = mixture.into();
        let otyp = self.ruleset.item(mixture).and_then(|def| def.id);
        if otyp == Some(K::POT_WATER) && !self.hallucination() {
            say(events, Messages::mixture_bubbles(self.blind(), loc));
        } else if let Some(descr) = otyp.and_then(|otyp| self.oc_descr(otyp)) {
            if !self.blind() {
                // not modelled: hcolor of a hallucinating hero (M7)
                say(events, &Messages::mixture_looks(descr, loc));
            }
        }
    }

    /// `dorub` of anything but a magic or an oil lamp.
    // C: part of `dorub` (apply.c)
    pub(crate) fn rub_in_vain(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        // not modelled: rubbing on a gray stone, royal jelly, and wielding
        // the object first (M7)
        let loc = self.locale;
        match (self.oclass(obj), self.otyp(obj)) {
            (Some(ItemClass::Gem | ItemClass::Food), _) => {
                say(events, Messages::dont_know_how_to_use_that(loc));
            }
            (_, Some(K::BRASS_LANTERN)) => {
                for line in Messages::rubbing_the_electric_lamp(loc) {
                    say(events, line);
                }
            }
            _ => say(events, Messages::nothing_happens(loc)),
        }
    }
}
