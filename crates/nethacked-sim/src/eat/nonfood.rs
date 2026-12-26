//! Metal, paper, gold and jewels as food, for the forms that eat them (C
//! eat.c `doeat_nonfood`, `eatspecial`, `eataccessory`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::HungerState;
use nethacked_data::items::Material;
use nethacked_data::mondata::perceives;
use nethacked_data::props::intrinsic::{FROMOUTSIDE, TIMEOUT};
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::objnam::{singular, xname};
use nethacked_i18n::{Conveyed, MealLine, Messages};
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::vault::query::GD_EATGOLD;
use crate::world::{say, SimulationWorld};

use super::Victual;

/// In the order of the materials.
// C: eat.c foodwords
const FOODWORDS: [&str; 22] = [
    "meal",
    "liquid",
    "wax",
    "food",
    "meat",
    "paper",
    "cloth",
    "leather",
    "wood",
    "bone",
    "scale",
    "metal",
    "metal",
    "metal",
    "silver",
    "gold",
    "platinum",
    "mithril",
    "plastic",
    "glass",
    "rich food",
    "stone",
];

impl SimulationWorld {
    /// C `foodword(otmp)`: what to call it as food.
    // C: eat.c foodword
    pub(super) fn foodword(&mut self, otmp: ItemId) -> &'static str {
        let item = &self.arena.items[otmp];
        if item.class == ItemClass::Food {
            return "food";
        }
        let material = self.material(otmp);
        if item.class == ItemClass::Gem && material == Material::Glass && item.obj.dknown {
            self.makeknown_obj(otmp);
        }
        FOODWORDS[material as usize]
    }

    /// C `doeat_nonfood(otmp)`: eaten in one move.
    // C: eat.c doeat_nonfood
    pub(super) fn doeat_nonfood(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let class = self.arena.items[otmp].class;
        let otyp = self.otyp(otmp);
        self.moveloop.victual = Victual {
            piece: Some(otmp),
            reqtime: 1,
            nmod: self.nonfood_nutrition(otmp),
            eating: true, // needed for lesshungry()
            canchoke: self.uhs == HungerState::Satiated,
            ..self.moveloop.victual
        };
        self.moveloop.victual.usedtime = 0;
        // not modelled: livelog_printf of the first of each (M8)
        self.conducts.food += 1;
        let material = self.material(otmp);
        let flesh = matches!(
            material,
            Material::Leather | Material::Bone | Material::DragonHide
        );
        if flesh || material == Material::Wax {
            self.conducts.unvegan += 1;
        }
        if flesh {
            self.violated_vegetarian(events);
        }
        let mut nodelicious = otyp == Some(K::SCR_MAIL) || material == Material::Paper;
        if self.arena.items[otmp].buc == Buc::Cursed {
            self.rottenfood(otmp, events);
            nodelicious = true;
        }
        if class == ItemClass::Weapon && self.arena.items[otmp].poisoned {
            let killer = Killer::an(self.xname_observe(otmp));
            self.poisonous_meal(killer, events);
        } else if !nodelicious {
            let food = match class {
                ItemClass::Coin => self.foodword(otmp).to_string(),
                _ => singular(&self.obj_view(otmp), &xname, self.locale),
            };
            let quest = (self.oartifact(otmp)).is_some_and(|a| a >= K::ART_ORB_OF_DETECTION);
            let this = !self.obj_is_pname(otmp) || quest;
            say(events, &Messages::is_delicious(this, &food, self.locale));
        }
        if self.ending.game.is_none() {
            self.eatspecial(otmp, events);
        }
    }

    /// `doeat_nonfood`'s `basenutrit`.
    // C: part of eat.c doeat_nonfood
    fn nonfood_nutrition(&self, otmp: ItemId) -> i32 {
        let item = &self.arena.items[otmp];
        match item.class {
            // gold weighs 1 pt. for each 100 pieces, so gold and non-gold is
            // consistent
            ItemClass::Coin if item.quantity > 200_000 => 2000,
            ItemClass::Coin => (item.quantity / 100) as i32,
            ItemClass::Ball | ItemClass::Chain => item.weight as i32,
            _ if self.otyp(otmp) == Some(K::SCR_MAIL) => 0,
            _ => crate::actions::equipment::resolve_item_def(item, &self.ruleset)
                .map_or(0, |d| d.nutrition as i32),
        }
    }

    /// C `eatspecial`, called after eating non-food.
    // C: eat.c eatspecial
    fn eatspecial(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        // lesshungry wants an occupation to handle choke messages correctly
        self.moveloop.force_save_hs = true;
        self.lesshungry(self.moveloop.victual.nmod, events);
        self.moveloop.force_save_hs = false;
        if self.ending.game.is_some() {
            return;
        }
        self.moveloop.victual = Victual::default();
        let class = self.arena.items[otmp].class;
        if class == ItemClass::Coin {
            let quan = self.arena.items[otmp].quantity;
            self.eaten_up(otmp, quan, events);
            self.vault_gd_watching(GD_EATGOLD);
            return;
        }
        if self.material(otmp) == Material::Paper {
            self.taste_of_paper(otmp, events);
        }
        if class == ItemClass::Potion {
            let potion = self.arena.items[otmp].clone();
            self.dopotion(&potion, false, events);
        } else if matches!(class, ItemClass::Ring | ItemClass::Amulet) {
            self.eataccessory(otmp, events);
        } else if self.leash_in_use(otmp) {
            self.o_unleash(otmp);
        }
        if self.ending.game.is_some() || !self.arena.items.contains_key(otmp) {
            return;
        }
        self.vitamins(otmp, events);
        self.eaten_out_of_hand(otmp, events);
        if self.worn.uball == Some(otmp) {
            self.unpunish(events);
        }
        if self.worn.uchain == Some(otmp) {
            self.unpunish(events); // but no useup()
        } else {
            self.eaten_up(otmp, 1, events);
        }
    }

    /// The last of a stack leaves her hands and her quiver.
    // C: part of eat.c eatspecial
    fn eaten_out_of_hand(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[otmp].quantity != 1 {
            return;
        }
        if self.worn.uwep == Some(otmp) {
            self.uwepgone(events);
        }
        if self.worn.uquiver == Some(otmp) {
            self.uqwepgone();
        }
        if self.worn.uswapwep == Some(otmp) {
            self.uswapwepgone();
        }
    }

    /// `quan` of `otmp` are used up, wherever it is; an object that no one
    /// holds (gold out of the purse, a bear trap) just goes.
    fn eaten_up(&mut self, otmp: ItemId, quan: u32, events: &mut Vec<GameEvent>) {
        match self.arena.items[otmp].location {
            ItemLocation::Limbo => {
                self.arena.destroy_item(otmp);
            }
            _ if self.is_carried(otmp) => self.useup(otmp),
            _ => self.useupf(otmp, quan, events),
        }
    }

    // C: part of eat.c eatspecial
    fn taste_of_paper(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let item = &self.arena.items[otmp];
        let blessed = item.buc == Buc::Blessed;
        let line = match self.otyp(otmp) {
            Some(K::SCR_MAIL) => MealLine::JunkMail, // no nutrition
            // to eat scroll, hero is currently polymorphed into a monster
            Some(K::SCR_SCARE_MONSTER) => MealLine::Yuck(blessed),
            // check description after checking for specific scrolls
            _ if item.class == ItemClass::Scroll && self.objdescr_is(otmp, "YUM YUM") => {
                MealLine::Yum(blessed)
            }
            _ => MealLine::NeedsSalt,
        };
        say(events, line.text(self.locale));
    }

    /// KMH -- idea by "Tommy the Terrorist": the trident's gum and the flint's
    /// tablets.
    // C: part of eat.c eatspecial
    fn vitamins(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[otmp].buc == Buc::Cursed {
            return;
        }
        let (line, attr) = match self.otyp(otmp) {
            Some(K::TRIDENT) => (MealLine::ChewingGum(self.hallucination()), Attr::Wis),
            Some(K::FLINT) => (MealLine::YabbaDabba, Attr::Con),
            _ => return,
        };
        say(events, line.text(self.locale));
        self.exercise(attr, true, events);
    }

    /// C `bounded_increase(old, inc, typ)`: a combat intrinsic grows, but not
    /// without limit; what worn rings give of it does not count (the caller
    /// handles 'protection' differently).
    // C: eat.c bounded_increase
    fn bounded_increase(&mut self, old: i32, inc: i32, typ: K) -> i32 {
        let worn = [self.worn.uright, self.worn.uleft].into_iter().flatten();
        let worn: i32 = worn
            .filter(|&r| typ != K::RIN_PROTECTION && self.otyp(r) == Some(typ))
            .map(|r| i32::from(self.arena.items[r].enchantment))
            .sum();
        let old = old - worn;
        let (absold, mut absinc, sgninc) = (old.abs(), inc.abs(), inc.signum());
        let inc = if absinc == 0 || old.signum() != sgninc || absold + absinc < 10 {
            inc // use inc as-is
        } else if absold + absinc < 20 {
            absinc = self.rnd(absinc as u32) as i32; // 1..n
            if absold + absinc < 10 {
                absinc = 10 - absold;
            }
            sgninc * absinc
        } else if absold + absinc < 40 {
            absinc = i32::from(self.rn2(absinc as u32) != 0);
            if absold + absinc < 20 {
                absinc = self.rnd((20 - absold) as u32) as i32;
            }
            sgninc * absinc
        } else {
            0 // no further increase allowed via this method
        };
        old + worn + inc
    }

    // C: eat.c accessory_has_effect
    fn accessory_has_effect(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let ring = self.arena.items[otmp].class == ItemClass::Ring;
        say(events, Messages::magic_spreads(ring, self.locale));
    }

    /// C `eataccessory(otmp)`: a ring or an amulet is eaten.
    // C: eat.c eataccessory
    fn eataccessory(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let prop = self.oc_oprop(otmp);
        let oldprop = prop.map_or(0, |p| self.uprop(p).intrinsic);
        if self.worn.uleft == Some(otmp) || self.worn.uright == Some(otmp) {
            self.ring_gone(otmp, events);
            if self.ending.game.is_some() {
                return; // died from sink fall
            }
        }
        self.observe_object(otmp);
        self.arena.items[otmp].obj.known = true; // by taste
        let ring = self.arena.items[otmp].class == ItemClass::Ring;
        if self.rn2(if ring { 3 } else { 5 }) != 0 {
            return;
        }
        let spe = i32::from(self.arena.items[otmp].enchantment);
        match self.otyp(otmp) {
            Some(K::RIN_ADORNMENT) => self.eaten_attribute(otmp, Attr::Cha, spe, events),
            Some(K::RIN_GAIN_STRENGTH) => self.eaten_attribute(otmp, Attr::Str, spe, events),
            Some(K::RIN_GAIN_CONSTITUTION) => self.eaten_attribute(otmp, Attr::Con, spe, events),
            Some(
                typ @ (K::RIN_INCREASE_ACCURACY
                | K::RIN_INCREASE_DAMAGE
                | K::RIN_PROTECTION
                | K::AMULET_OF_GUARDING),
            ) => self.eaten_combat_bonus(otmp, typ, spe, events),
            Some(K::RIN_FREE_ACTION) => {
                // give sleep resistance instead
                if self.uprop(Prop::SleepRes).intrinsic & FROMOUTSIDE == 0 {
                    self.accessory_has_effect(otmp, events);
                }
                if !self.sleep_resistance() {
                    let line = Messages::conveyed(Conveyed::Sleep, false, self.locale);
                    say(events, line);
                }
                self.set_intrinsic(Prop::SleepRes, FROMOUTSIDE);
            }
            // nice try; the Amulet of Yendor or fakes can't be eaten
            Some(
                K::RIN_SUSTAIN_ABILITY
                | K::AMULET_OF_LIFE_SAVING
                | K::AMULET_OF_FLYING
                | K::AMULET_OF_REFLECTION,
            ) => {}
            Some(
                typ @ (K::AMULET_OF_CHANGE
                | K::AMULET_OF_UNCHANGING
                | K::AMULET_OF_STRANGULATION
                | K::AMULET_OF_RESTFUL_SLEEP),
            ) => self.eaten_odd_amulet(otmp, typ, events),
            _ => {
                if let Some(prop) = prop {
                    self.eaten_property(otmp, prop, oldprop, events);
                }
            }
        }
    }

    // C: part of eat.c eataccessory
    fn eaten_attribute(&mut self, otmp: ItemId, attr: Attr, spe: i32, events: &mut Vec<GameEvent>) {
        self.accessory_has_effect(otmp, events);
        let (changed, said) = self.adjattrib(attr, spe, -1);
        events.extend(said);
        if changed {
            self.makeknown_obj(otmp);
        }
    }

    // C: part of eat.c eataccessory
    fn eaten_combat_bonus(&mut self, otmp: ItemId, typ: K, spe: i32, events: &mut Vec<GameEvent>) {
        self.accessory_has_effect(otmp, events);
        match typ {
            K::RIN_INCREASE_ACCURACY => {
                self.progress.uhitinc = self.bounded_increase(self.progress.uhitinc, spe, typ);
            }
            K::RIN_INCREASE_DAMAGE => {
                self.progress.udaminc = self.bounded_increase(self.progress.udaminc, spe, typ);
            }
            _ => {
                self.set_intrinsic(Prop::Protection, FROMOUTSIDE);
                // fixed amount for amulet
                let inc = if typ == K::RIN_PROTECTION { spe } else { 2 };
                self.divine_protection = self.bounded_increase(self.divine_protection, inc, typ);
            }
        }
    }

    // C: part of eat.c eataccessory
    fn eaten_odd_amulet(&mut self, otmp: ItemId, typ: K, events: &mut Vec<GameEvent>) {
        match typ {
            K::AMULET_OF_CHANGE => {
                self.accessory_has_effect(otmp, events);
                self.makeknown(typ);
                self.change_sex(events);
                say(
                    events,
                    Messages::suddenly_very(self.hero_female(), self.locale),
                );
            }
            // un-change: it's a pun
            K::AMULET_OF_UNCHANGING if !self.unchanging() && self.hero.upolyd() => {
                self.accessory_has_effect(otmp, events);
                self.makeknown(typ);
                self.rehumanize(events);
            }
            // no message--this gives no permanent effect
            K::AMULET_OF_STRANGULATION => self.choke(Some(otmp), events),
            K::AMULET_OF_RESTFUL_SLEEP => {
                let newnap = self.rnd(100);
                let sleepy = self.uprop(Prop::Sleepy).intrinsic;
                if sleepy & FROMOUTSIDE == 0 {
                    self.accessory_has_effect(otmp, events);
                }
                self.set_intrinsic(Prop::Sleepy, FROMOUTSIDE);
                // might also be wearing one; use shorter of two timeouts
                let oldnap = sleepy & TIMEOUT;
                if newnap < oldnap || oldnap == 0 {
                    self.set_itimeout(Prop::Sleepy, i64::from(newnap));
                }
            }
            _ => {}
        }
    }

    /// The property of a ring or an amulet stays with her.
    // C: part of eat.c eataccessory
    fn eaten_property(
        &mut self,
        otmp: ItemId,
        prop: Prop,
        oldprop: u32,
        events: &mut Vec<GameEvent>,
    ) {
        if self.uprop(prop).intrinsic & FROMOUTSIDE == 0 {
            self.accessory_has_effect(otmp, events);
        }
        self.set_intrinsic(prop, FROMOUTSIDE);
        let unseen = oldprop == 0 && !self.blind();
        match self.otyp(otmp) {
            Some(K::RIN_SEE_INVISIBLE) => {
                // C's set_mimic_blocking: the view asks each time (`sight/block.rs`)
                let perceives = self.youmonst_data().is_some_and(perceives);
                let worn = self.uprop(Prop::SeeInvis).extrinsic != 0;
                if unseen && self.invis() && !worn && !perceives {
                    say(
                        events,
                        Messages::suddenly_invisible(false, false, self.locale),
                    );
                    self.makeknown_obj(otmp);
                }
            }
            Some(K::RIN_INVISIBILITY) => {
                let w = self.uprop(Prop::Invis);
                if unseen && w.extrinsic == 0 && w.blocked == 0 && !self.see_invisible() {
                    let line = MealLine::BodyTransparent(self.hallucination());
                    say(events, line.text(self.locale));
                    self.makeknown_obj(otmp);
                }
            }
            Some(K::RIN_PROTECTION_FROM_SHAPE_CHAN) => self.rescham(events),
            Some(K::RIN_LEVITATION) => {
                // undo what was done above
                self.hero_props.get_mut(prop).intrinsic = oldprop;
                if !self.levitation() {
                    self.float_up(events);
                    let turns = self.d(10, 20) as i32;
                    self.incr_itimeout(Prop::Levitation, turns);
                    self.makeknown_obj(otmp);
                }
            }
            _ => {}
        }
    }
}
