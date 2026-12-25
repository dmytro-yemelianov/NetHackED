//! A drink of water, holy or not, and the sprig that cures a lycanthrope.

use nethacked_arena::ItemRecord;
use nethacked_data::{pmname, MonGender};
use nethacked_i18n::{HolyDrink, Messages};
use nethacked_types::{Alignment, Buc};

use super::by_quaff::Quaffed;
use crate::afflict::SICK_ALL;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::question::{MagicAsk, PendingQuestion};
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `peffect_water(otmp)`: what holy water does turns on whom the hero
    /// prays to and what she is.
    // not modelled: hliquid's other liquids for a hallucinating hero (M8)
    // C: potion.c peffect_water
    pub(crate) fn peffect_water(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        if otmp.buc == Buc::Uncursed {
            say(events, Messages::tastes_like_water(self.locale));
            self.player_nutrition += self.rnd(10) as i32;
            self.newuhs(false, events);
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
                self.exercise_after_were(Attr::Con, true, events);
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
                self.exercise_after_were(Attr::Con, false, events);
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

    /// The exercise after `you_were`, which C does once she has answered.
    fn exercise_after_were(&mut self, attr: Attr, up: bool, events: &mut Vec<GameEvent>) {
        if let Some(PendingQuestion::Magic(q)) = &mut self.pending {
            if let MagicAsk::WereChange { exercise, .. } = &mut q.ask {
                *exercise = Some((attr, up));
                return;
            }
        }
        self.exercise(attr, up, events);
    }

    fn say_drink(&self, line: HolyDrink, events: &mut Vec<GameEvent>) {
        say(events, Messages::holy_drink(line, self.locale));
    }
}
