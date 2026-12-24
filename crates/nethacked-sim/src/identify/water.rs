//! A drink of water, holy or not, and the sprig that cures a lycanthrope.

use nethacked_arena::ItemRecord;
use nethacked_data::{mondata::is_were, pmname, ItemKindId as K, MonGender};
use nethacked_i18n::{HolyDrink, Messages};
use nethacked_types::{Alignment, Buc};

use super::by_quaff::Quaffed;
use crate::afflict::SICK_ALL;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `peffect_water(otmp)`: what holy water does turns on whom the hero
    /// prays to and what she is.
    // not modelled: hliquid's other liquids for a hallucinating hero (M7b);
    // the exercise after `you_were` does not wait for its answer (M7b)
    // C: potion.c peffect_water
    pub(super) fn peffect_water(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        if otmp.buc == Buc::Uncursed {
            say(events, Messages::tastes_like_water(self.locale));
            let old = self.player_nutrition;
            self.player_nutrition += self.rnd(10) as i32;
            self.newuhs(old, false, events);
            return Quaffed::Shown;
        }
        let blessed = otmp.buc == Buc::Blessed;
        let undead = self.mon_hates_blessings(self.player_id); // undead or demon
        match (
            undead || self.hero_alignment() == Alignment::Chaotic,
            blessed,
        ) {
            (true, true) => self.holy_water_burns(events),
            (true, false) => {
                self.say_drink(HolyDrink::Proud, events);
                let hp = self.d(2, 6) as i32;
                self.healup(hp, 0, false, false, events);
                self.were_by_water(events);
                self.exercise(Attr::Con, true, events);
            }
            (false, true) => {
                self.say_drink(HolyDrink::Awe, events);
                self.make_sick(0, None, true, SICK_ALL, events);
                self.exercise(Attr::Wis, true, events);
                self.exercise(Attr::Con, true, events);
                if self.plight.ulycn.is_some() {
                    self.you_unwere(true, events); // "Purified"
                }
            }
            (false, false) => {
                if self.hero_alignment() == Alignment::Lawful {
                    self.say_drink(HolyDrink::Burns, events);
                    self.water_hurts("potion of unholy water", events);
                } else {
                    self.say_drink(HolyDrink::Dread, events);
                }
                self.were_by_water(events);
                self.exercise(Attr::Con, false, events);
            }
        }
        Quaffed::Unknown
    }

    /// Holy water drunk by one it burns.
    // C: part of potion.c peffect_water
    fn holy_water_burns(&mut self, events: &mut Vec<GameEvent>) {
        self.say_drink(HolyDrink::Burns, events);
        self.exercise(Attr::Con, false, events);
        if let Some(ulycn) = self.plight.ulycn {
            let id = self.ruleset.monsters[ulycn].id;
            let beast = id.map_or("", |id| pmname(id, MonGender::Neutral));
            say(events, &Messages::affinity_disappears(beast, self.locale));
            if self.hero.umonnum == ulycn {
                self.you_unwere(false, events);
            }
            self.set_ulycn(None); // cure lycanthropy
        }
        self.water_hurts("potion of holy water", events);
    }

    // C: part of potion.c peffect_water
    fn water_hurts(&mut self, killer: &str, events: &mut Vec<GameEvent>) {
        let dmg = self.d(2, 6) as i32;
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        self.losehp(dmg, Killer::an(killer), events);
    }

    // C: part of potion.c peffect_water
    fn were_by_water(&mut self, events: &mut Vec<GameEvent>) {
        if self.plight.ulycn.is_some() && !self.hero.upolyd() {
            self.you_were(events);
        }
    }

    fn say_drink(&self, line: HolyDrink, events: &mut Vec<GameEvent>) {
        say(events, Messages::holy_drink(line, self.locale));
    }

    /// C `fpostfx(otmp)`: what a food that is no corpse does once eaten.
    // not modelled: the carrot, the cookie, the jelly, the egg, eucalyptus
    // and the apple (eat.c, M7b)
    // C: eat.c fpostfx
    pub(crate) fn fpostfx(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        let were = self.plight.ulycn.is_some() || self.youmonst_data().is_some_and(is_were);
        if self.otyp_of(otmp) == Some(K::SPRIG_OF_WOLFSBANE) && were {
            self.you_unwere(true, events);
        }
    }
}
