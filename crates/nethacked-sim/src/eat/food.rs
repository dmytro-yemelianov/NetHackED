//! Food that is no corpse: its first line (C eat.c `fprefx`) and what it does
//! once eaten (`fpostfx`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::attack_tables::EXPL_FIERY;
use nethacked_data::mondata::{
    carnivorous, flesh_petrifies, humanoid, is_elf, is_orc, is_undead, is_were,
};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RaceId};
use nethacked_i18n::{MealLine, Messages};
use nethacked_types::{AttackType, Buc, DamageType};

use crate::afflict::{KILLED_BY_AN, SICK_ALL};
use crate::end::{more_experienced, EndHow, Killer};
use crate::engulf::attacktype_fordmg;
use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::trap::parts::Part;
use crate::were::olfaction;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `fprefx(otmp)`: the first bite of fresh food; false: it is not
    /// eaten.
    // C: eat.c fprefx
    pub(super) fn fprefx(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        match self.otyp(otmp) {
            Some(K::EGG) => return self.first_bite_of_egg(otmp, events),
            Some(K::FOOD_RATION) => {
                let stomach = self.body_part(self.player_id, Part::Stomach);
                let (nutrition, hallu) = (self.player_nutrition, self.hallucination());
                if let Some(line) = Messages::food_ration_line(nutrition, hallu, stomach, loc) {
                    say(events, &line);
                }
            }
            Some(K::TRIPE_RATION) => self.first_bite_of_tripe(events),
            Some(K::LEMBAS_WAFER) if self.eats_as(RaceId::Orc, is_orc) => {
                say(events, MealLine::ElfKibble.text(loc));
            }
            Some(K::LEMBAS_WAFER) if self.eats_as(RaceId::Elf, is_elf) => {
                say(events, MealLine::LittleGoesLongWay.text(loc));
            }
            Some(K::CLOVE_OF_GARLIC) => {
                if self.youmonst_data().is_some_and(is_undead) {
                    let turns = self.rn1(self.moveloop.victual.reqtime, 5);
                    self.make_vomiting(i64::from(turns), false, events);
                } else {
                    for mon in self.fmon() {
                        self.garlic_breath(mon, events);
                    }
                    self.food_feedback(otmp, events);
                }
            }
            Some(K::SLIME_MOLD) if self.is_own_fruit(otmp) => {
                let fruit = self.food_xname(otmp, false);
                let hallu = self.hallucination();
                say(events, &Messages::yummy_fruit(&fruit, hallu, loc));
            }
            // skip core joke; feedback deferred til fpostfx()
            Some(K::APPLE) if self.is_poisoned_apple(otmp) => {}
            Some(K::APPLE | K::PEAR) => {
                // based on an old Usenet joke, a fake a.out manual page
                let roll = self.hallucination().then(|| self.rnd(100));
                say(events, &Messages::core_dumped(roll, loc));
            }
            _ => self.food_feedback(otmp, events),
        }
        true
    }

    /// C `current_fruit`: her own, the only one (named fruits are M8's).
    fn is_own_fruit(&self, otmp: ItemId) -> bool {
        let item = &self.arena.items[otmp];
        item.buc != Buc::Cursed && item.enchantment == 1
    }

    fn is_poisoned_apple(&self, otmp: ItemId) -> bool {
        self.arena.items[otmp].buc == Buc::Cursed && !self.sleep_resistance()
    }

    /// `fprefx`'s `give_feedback`.
    // C: part of eat.c fprefx
    fn food_feedback(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let food = self.food_xname(otmp, false);
        let cursed = self.arena.items[otmp].buc == Buc::Cursed;
        let rations = [K::CRAM_RATION, K::K_RATION, K::C_RATION];
        let bland = self.otyp(otmp).is_some_and(|k| rations.contains(&k));
        let hallu = self.hallucination();
        let line = Messages::food_is(&food, cursed, bland, hallu, self.locale);
        say(events, &line);
    }

    // C: part of eat.c fprefx
    fn first_bite_of_egg(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.is_pyrolisk_egg(otmp) {
            self.use_up_one(otmp, events);
            let dam = self.d(3, 6) as i32;
            self.explode(self.hero_coord(), -11, dam, 0, EXPL_FIERY, events);
            return false;
        }
        if self.stale_egg(otmp) {
            say(events, MealLine::RottenEgg.text(self.locale)); // perhaps others like it
                                                                // increasing existing nausea means that it will take longer
                                                                // before eventual vomit, but also means that constitution will be
                                                                // abused more times before illness completes
            let more = self.d(10, 4);
            let turns = i64::from(self.vomiting_left()) + i64::from(more);
            self.make_vomiting(turns, true, events);
        } else {
            self.food_feedback(otmp, events);
        }
        true
    }

    /// C `Vomiting & TIMEOUT`.
    pub(crate) fn vomiting_left(&self) -> u32 {
        self.uprop(Prop::Vomiting).intrinsic & TIMEOUT
    }

    // C: part of eat.c fprefx
    fn first_bite_of_tripe(&mut self, events: &mut Vec<GameEvent>) {
        let beast = |d: &_| carnivorous(d) && !humanoid(d);
        if self.youmonst_data().is_some_and(beast) {
            return say(events, MealLine::TripeGood.text(self.locale));
        }
        if self.eats_as(RaceId::Orc, is_orc) {
            let line = MealLine::TripeNotBad(self.hallucination());
            return say(events, line.text(self.locale));
        }
        say(events, MealLine::DogFood.text(self.locale));
        more_experienced(&mut self.progress, 1, 0);
        self.newexplevel(events);
        // not cannibalism, but we use similar criteria for deciding whether
        // to be sickened by this meal
        if self.rn2(2) != 0 && !self.cannibal_allowed() {
            let turns = self.rn1(self.moveloop.victual.reqtime, 14);
            self.make_vomiting(i64::from(turns), false, events);
        }
    }

    /// C `garlic_breath(mtmp)`: garlic scares who smells it nearby.
    // C: eat.c garlic_breath
    fn garlic_breath(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let smells = self.mdat(mtmp).is_some_and(olfaction);
        let near = dist2(self.arena.actors[mtmp].coord, self.hero_coord()) < 7;
        if smells && near {
            self.monflee(mtmp, 0, false, false, events);
        }
    }

    /// C `fpostfx(otmp)`: what a food that is no corpse does once eaten.
    // C: eat.c fpostfx
    pub(super) fn fpostfx(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let cursed = self.arena.items[otmp].buc == Buc::Cursed;
        match self.otyp(otmp) {
            Some(K::SPRIG_OF_WOLFSBANE) => {
                if self.plight.ulycn.is_some() || self.youmonst_data().is_some_and(is_were) {
                    self.you_unwere(true, events);
                }
            }
            Some(K::CARROT) => {
                let engulfer = self.engulfer().and_then(|m| self.mdat(m));
                let blinds = |d: &_| {
                    attacktype_fordmg(d, AttackType::Engulf, Some(DamageType::Blind)).is_some()
                };
                if !engulfer.is_some_and(blinds) {
                    self.make_blinded(self.plight.ucreamed, true, events);
                }
            }
            Some(K::FORTUNE_COOKIE) => {
                let truth = self.bcsign(otmp);
                self.outrumor(truth, events);
                if !self.blind() {
                    // not modelled: livelog_printf of the first text read (M8)
                    self.conducts.literate += 1;
                }
            }
            Some(K::LUMP_OF_ROYAL_JELLY) => self.eaten_royal_jelly(cursed, events),
            Some(K::EGG) => self.eaten_egg(otmp, events),
            Some(K::EUCALYPTUS_LEAF) if !cursed => {
                if self.sick_left() != 0 {
                    self.make_sick(0, None, true, SICK_ALL, events);
                }
                if self.vomiting_left() != 0 {
                    self.make_vomiting(0, true, events);
                }
            }
            Some(K::APPLE) if self.is_poisoned_apple(otmp) => self.apple_sleep(events),
            _ => {}
        }
    }

    /// This stuff seems to be VERY healthy!
    // C: part of eat.c fpostfx
    fn eaten_royal_jelly(&mut self, cursed: bool, events: &mut Vec<GameEvent>) {
        let bee = self.youmonst_data().and_then(|d| d.id) == Some(M::KILLER_BEE);
        if bee && !self.unchanging() {
            let queen = self.species_index(M::QUEEN_BEE);
            if queen.is_some_and(|q| self.polymon(q as i32, events) != 0) {
                return;
            }
        }
        events.extend(self.gainstr(cursed, 1, true));
        let gain = self.rnd(20) as i32;
        let gain = if cursed { -gain } else { gain };
        if self.hero.upolyd() {
            let (mh, mut max) = self.form_hp();
            let mh = mh + gain;
            if mh > max && self.rn2(17) == 0 {
                max += 1;
            }
            self.set_form_hp(mh.min(max), max);
            if mh <= 0 {
                self.rehumanize(events);
            }
        } else {
            let (hp, max) = self.uhp();
            let hp = hp + gain;
            self.set_uhp(hp, max);
            if hp > max && self.rn2(17) == 0 {
                self.setuhpmax(max + 1, false);
                let max = self.uhp().1;
                self.set_uhp(max, max);
            } else if hp <= 0 {
                let killer = Killer::an("rotten lump of royal jelly");
                events.extend(self.end_game(EndHow::Poisoning, killer));
            }
        }
        if !cursed && self.ending.game.is_none() {
            self.heal_legs(0, events);
        }
    }

    // C: part of eat.c fpostfx
    fn eaten_egg(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let layer = self.corpsenm(otmp).map(|m| &self.ruleset.monsters[m]);
        let Some(name) = layer.filter(|d| flesh_petrifies(d)).map(|d| d.name.clone()) else {
            return;
        };
        if !self.stone_resistance() && !self.stone_golem_instead(events) && self.stoned_left() == 0
        {
            let killer = format!("{name} egg");
            self.make_stoned(5, None, KILLED_BY_AN, Some(&killer), events);
        }
        // note: no "tastes like chicken" message for eggs
    }

    /// Snow White's apple: 'poisoned' applies to [a subset of] weapons, not
    /// food, so a curse stands for it.
    // C: part of eat.c fpostfx
    fn apple_sleep(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if self.hero_race == RaceId::Dwarf && self.hallucination() {
            say(events, MealLine::SkipWork.text(loc));
        } else if self.deaf() {
            // not modelled: `flags.acoustics` off, which counts as deaf (M8)
            say(events, Messages::you_fall_asleep(loc));
        } else if let Some(hear) = self.you_hear() {
            let what = MealLine::SinisterLaughter.text(loc);
            say(events, &format!("{hear} {what}"));
        }
        let turns = self.rn1(11, 20) as u32;
        self.fall_asleep(turns, true, events);
    }
}
