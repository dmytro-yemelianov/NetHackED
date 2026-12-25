//! Corpses and globs, and rotten food (C eat.c `eatcorpse`, `rottenfood`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::{
    acidic, carnivorous, flesh_petrifies, herbivorous, poisonous, type_is_pname, vegan, vegetarian,
};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{MealLine, Messages, Taste};
use nethacked_types::Buc;

use crate::afflict::SICK_VOMITABLE;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::{AfterNmv, MultiReason, NoMoveMsg};
use crate::mkobj::species::Mndx;
use crate::objnam::the_unique_pm;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

use super::Begun;

impl SimulationWorld {
    /// C `rottenfood(obj)`, on the first bite of rotten food; true: she
    /// passed out.
    // C: eat.c rottenfood
    pub(super) fn rottenfood(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let rotten = self.is_rottable(obj);
        let word = self.foodword(obj);
        say(events, &Messages::blecch(rotten, word, self.locale));
        if self.rn2(4) == 0 {
            if self.hallucination() {
                say(events, MealLine::Trippy.text(self.locale));
            } else {
                let head = self.body_part(self.player_id, Part::LightHeaded);
                say(events, &Messages::rather_light_headed(head, self.locale));
            }
            let more = self.d(2, 4);
            let confused = self.hero.afflictions.transient.confused;
            self.make_confused(confused + more, false, events);
        } else if self.rn2(4) == 0 && !self.blind() {
            say(events, MealLine::GoesDark.text(self.locale));
            // hero is not Blind, but Blinded timer might be nonzero if
            // blindness is being overridden by the Eyes of the Overworld
            let more = self.d(2, 10);
            let blinded = self.hero.afflictions.transient.blinded;
            self.make_blinded(blinded + more, false, events);
            if !self.blind() {
                say(events, Messages::vision_quickly_clears(self.locale));
            }
        } else if self.rn2(3) == 0 {
            self.pass_out(events);
            return true;
        }
        false
    }

    // C: part of eat.c rottenfood
    fn pass_out(&mut self, events: &mut Vec<GameEvent>) {
        let duration = self.rnd(10);
        let blind = self.blind();
        let here = if self.usteed().is_some() {
            "saddle"
        } else {
            self.surface(self.hero_coord())
        };
        let adrift = self.levitation() || self.is_airlevel() || self.is_waterlevel();
        let at = (!adrift).then_some(here);
        say(events, &Messages::world_spins(blind, at, self.locale));
        self.incr_itimeout(Prop::Deaf, duration as i32);
        let why = MultiReason::RottenFood;
        self.nomul_helpless(duration, NoMoveMsg::ConsciousAgain, why);
        self.moveloop.afternmv = Some(AfterNmv::HearAgain);
    }

    /// `(svm.moves - age) / (10L + 20-sided luck)` with its curse: how rotten
    /// a corpse is; `luck` is 0 for the worst case.
    // C: part of eat.c eatcorpse
    pub(super) fn corpse_rot(&self, otmp: ItemId, luck: u32) -> i64 {
        let rotted = i64::from(self.iced_corpse_turns(otmp)) / i64::from(10 + luck);
        match self.arena.items[otmp].buc {
            Buc::Cursed => rotted + 2,
            Buc::Blessed => rotted - 2,
            _ => rotted,
        }
    }

    /// C `carried(otmp) ? useup(otmp) : useupf(otmp, 1L)`.
    pub(crate) fn use_up_one(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        match self.is_carried(otmp) {
            true => self.useup(otmp),
            false => self.useupf(otmp, 1, events),
        }
    }

    /// C `eatcorpse(otmp)`: a corpse or a glob is selected as food.
    // C: eat.c eatcorpse
    pub(super) fn eatcorpse(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> Begun {
        let Some(mnum) = self.corpsenm(otmp) else {
            return Begun::Start; // C asserts a species
        };
        let glob = self.otyp(otmp) != Some(K::CORPSE);
        let slime = self.ruleset.monsters[mnum].id == Some(M::GREEN_SLIME) && self.meal_slimes();
        let stones = self.meal_petrifies(mnum);
        // not modelled: livelog_printf of the first of each (M8)
        self.flesh_conducts(mnum, events);
        let mut rotted = 0;
        if !self.nonrotting_corpse(mnum) {
            let luck = self.rn2(20);
            rotted = self.corpse_rot(otmp, luck);
        }
        // 5.0: globs don't become tainted, they shrink away
        if !glob && !stones && !slime && rotted > 5 {
            self.tainted_meat(otmp, mnum, events);
            return Begun::Gone;
        }
        let ill = self.bad_flesh(mnum, glob, rotted, events);
        if self.ending.game.is_some() {
            return Begun::Gone;
        }
        // delay is weight dependent
        let weight = match glob {
            true => self.arena.items[otmp].weight,
            false => self.ruleset.monsters[mnum].body_weight,
        };
        self.moveloop.victual.reqtime = 3 + (weight >> 6);
        let rots = !ill && !self.nonrotting_corpse(mnum);
        // C orotten, the other name of oeroded
        if rots && (self.arena.items[otmp].erosion != 0 || self.rn2(7) == 0) {
            return self.rotten_corpse(otmp, mnum, events);
        }
        self.taste_of_corpse(otmp, mnum, rotted, ill, events);
        Begun::Start
    }

    /// Whether the flesh of `mnum` turns her to stone.
    // C: part of eat.c eatcorpse
    pub(super) fn meal_petrifies(&self, mnum: Mndx) -> bool {
        flesh_petrifies(&self.ruleset.monsters[mnum])
            && !self.stone_resistance()
            && !self.poly_when_stoned_ptr(self.youmonst_data())
    }

    // C: part of eat.c eatcorpse
    fn tainted_meat(&mut self, otmp: ItemId, mnum: Mndx, events: &mut Vec<GameEvent>) {
        let cannibal = self.maybe_cannibal(mnum, false, events);
        let def = &self.ruleset.monsters[mnum];
        let what = match (def.glyph, vegetarian(def)) {
            ('F', _) => "fungoid vegetation",
            (_, true) => "protoplasm",
            _ => "meat",
        };
        say(events, &Messages::was_tainted(what, cannibal, self.locale));
        if self.sick_resistance() {
            say(events, MealLine::NotSickening.text(self.locale));
        } else {
            let mut sick_time = i64::from(self.rn1(10, 10));
            // make sure new ill doesn't result in improvement
            let sick = self.sick_left();
            if sick != 0 && sick_time > sick {
                sick_time = if sick > 1 { sick - 1 } else { 1 };
            }
            let cause = self.corpse_xname(otmp, "rotted", Cxn::default());
            self.make_sick(sick_time, Some(&cause), true, SICK_VOMITABLE, events);
            say(events, MealLine::DiedTooLongAgo.text(self.locale));
        }
        self.use_up_one(otmp, events);
    }

    /// Acid, poison and old meat hurt; true: she was told so.
    // C: part of eat.c eatcorpse
    fn bad_flesh(
        &mut self,
        mnum: Mndx,
        glob: bool,
        rotted: i64,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let def = &self.ruleset.monsters[mnum];
        let (acid, poison) = (acidic(def), poisonous(def));
        let pick = |corpse, globby| Killer::an(if glob { globby } else { corpse });
        if acid && !self.acid_resistance() {
            say(events, MealLine::StomachAcid.text(self.locale));
            let dmg = self.rnd(15) as i32;
            self.losehp(dmg, pick("acidic corpse", "acidic glob"), events);
        } else if poison && self.rn2(5) != 0 {
            self.poisonous_meal(pick("poisonous corpse", "poisonous glob"), events);
        } else if (rotted > 5 || (rotted > 3 && self.rn2(5) != 0)) && !self.sick_resistance() {
            // now any corpse left too long will make you mildly ill
            let very = self.sick_left() != 0;
            say(events, MealLine::Sick(very).text(self.locale));
            let dmg = self.rnd(8) as i32;
            self.losehp(dmg, pick("cadaver", "rotted glob"), events);
        } else {
            return false;
        }
        true
    }

    /// "Ecch - that must have been poisonous!" and what the poison does.
    // C: part of eat.c eatcorpse, doeat_nonfood
    pub(super) fn poisonous_meal(&mut self, killer: Killer, events: &mut Vec<GameEvent>) {
        say(events, MealLine::PoisonousMeal.text(self.locale));
        if self.poison_resistance() {
            say(events, MealLine::UnaffectedByPoison.text(self.locale));
        } else {
            let strloss = self.rnd(4) as i32;
            let dmg = self.rnd(15) as i32;
            self.poison_strdmg(strloss, dmg, killer, events);
        }
    }

    // C: part of eat.c eatcorpse
    fn rotten_corpse(&mut self, otmp: ItemId, mnum: Mndx, events: &mut Vec<GameEvent>) -> Begun {
        let mut begun = Begun::Start;
        let mut otmp = otmp;
        if self.rottenfood(otmp, events) {
            begun = Begun::PassedOut;
            self.arena.items[otmp].erosion = 1; // C orotten
            match self.touchfood(otmp, events) {
                Some(piece) => otmp = piece,
                None => return begun,
            }
        }
        if self.ruleset.monsters[mnum].corpse_nutrition == 0 {
            // no nutrition: rots away, no message if you passed out
            if begun == Begun::Start {
                say(events, MealLine::RotsAway.text(self.locale));
            }
            self.use_up_one(otmp, events);
            return Begun::Gone;
        }
        if begun == Begun::Start {
            self.consume_oeaten(otmp, 2); // oeaten >>= 2
        }
        begun
    }

    /// How good flesh tastes to what she is; `ill` of it (C `tp`), she is
    /// told only of the two that taste of something of their own.
    // C: part of eat.c eatcorpse
    fn taste_of_corpse(
        &mut self,
        otmp: ItemId,
        mnum: Mndx,
        rotted: i64,
        ill: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let hallu = self.hallucination();
        let id = self.ruleset.monsters[mnum].id;
        let form = self.ruleset.monsters[self.hero.umonnum].id;
        if matches!(id, Some(M::COCKATRICE | M::CHICKATRICE)) && (self.stone_resistance() || hallu)
        {
            return say(events, MealLine::LikeChicken.text(self.locale));
        }
        if id == Some(M::FLOATING_EYE) && form == Some(M::RAVEN) {
            return say(events, MealLine::PeckEyeball.text(self.locale));
        }
        if ill {
            return; // she was told so; don't add "it tastes okay"
        }
        let def = &self.ruleset.monsters[mnum];
        let (veggy, vegan) = (vegetarian(def), vegan(def));
        let (meat_eater, plant_eater) = self
            .youmonst_data()
            .map_or((true, true), |d| (carnivorous(d), herbivorous(d)));
        // yummy is always false for omnivores, palatable always true
        let yummy = match vegan {
            true => !meat_eater && plant_eater,
            false => meat_eater && !plant_eater,
        };
        let palatable = (if veggy { plant_eater } else { meat_eater })
            && self.rn2(10) != 0
            && (rotted < 1 || self.rn2(rotted as u32 + 1) == 0);
        let corpse = self.food_xname(otmp, false);
        // veggies are always just "okay"
        let idx = if veggy { 0 } else { self.rn2(5) as usize };
        let taste = match (yummy, palatable) {
            (true, _) => Taste::Yummy(form == Some(M::TIGER)),
            (_, true) => Taste::Palatable(idx),
            _ => Taste::Terrible,
        };
        let def = &self.ruleset.monsters[mnum];
        let article = match (type_is_pname(def), the_unique_pm(def)) {
            (true, _) => "",
            (_, true) => "The ",
            _ => "This ",
        };
        let line = Messages::corpse_taste(article, &corpse, taste, hallu, self.locale);
        say(events, &line);
    }
}
