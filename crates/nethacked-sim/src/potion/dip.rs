//! `#dip` (C `dodip`, `dip_into`, `potion_dip`): a thing goes into what lies
//! underfoot or into a carried potion.

use nethacked_arena::ItemId;
use nethacked_core::conducts::record_polypile;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId};
use nethacked_i18n::{grammar::cap_the, Messages, PotionDipLine};
use nethacked_types::{ItemClass, Locale};

use crate::elements::{ErodeResult, ErodeType, EF_GREASE};
use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::untrap::GetobjOk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `#dip` of the object of index `item_index`, or of her hands (`None`),
    /// into the potion of index `potion` or, with none, into what lies here;
    /// `menu` is C's `m` prefix. [`ActionAst::Dip`] names both at once, so
    /// `#altdip`, which asks them in the other order, is the same action.
    ///
    /// [`ActionAst::Dip`]: nethacked_core::ActionAst::Dip
    // C: potion.c dodip, dip_into
    pub(crate) fn dodip(
        &mut self,
        item_index: Option<usize>,
        potion: Option<usize>,
        menu: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let pack = self.invent();
        let obj = match item_index.map(|i| pack.get(i).copied()) {
            Some(None) => return,
            Some(obj) => obj,
            None => None,
        };
        if self.dip_ok(obj) == GetobjOk::Exclude {
            return;
        }
        if self.inaccessible_equipment(obj, "dip", events) {
            return;
        }
        let Some(potion) = potion else {
            return self.dodip_here(obj, menu, events);
        };
        self.dip_name(obj); // C names it in the prompt, so she looks at it
        let potion = pack.get(potion).copied();
        if self.drink_ok(potion) != GetobjOk::Suggest {
            return;
        }
        if potion.is_some_and(|potion| self.potion_dip(obj, potion, events)) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// C `dip_ok(obj)`: `getobj`'s callback for the object to be dipped.
    // C: potion.c dip_ok
    pub fn dip_ok(&self, obj: Option<ItemId>) -> GetobjOk {
        let Some(obj) = obj else {
            return GetobjOk::Downplay;
        };
        if self.oclass(obj) == Some(ItemClass::Coin) {
            return GetobjOk::Exclude;
        }
        // C's GETOBJ_EXCLUDE_INACCESS: not offered, and refused with a line
        // of its own when chosen
        match self.is_inaccessible(obj, false) {
            true => GetobjOk::ExcludeSelectable,
            false => GetobjOk::Suggest,
        }
    }

    /// C `dip_hands_ok(obj)`: [`Self::dip_ok`] where there is water at hand;
    /// slippery hands are offered.
    // C: potion.c dip_hands_ok
    pub fn dip_hands_ok(&self, obj: Option<ItemId>) -> GetobjOk {
        if obj.is_none() && self.glib() && self.can_reach_floor(false) {
            return GetobjOk::Suggest;
        }
        self.dip_ok(obj)
    }

    /// C `drink_ok(obj)`: `getobj`'s callback for a potion to drink or to dip
    /// into. C tells by `NULL` that she passed up a fountain; here the line
    /// of a hero without potions is told that (`no_potion`).
    // C: potion.c drink_ok
    pub(crate) fn drink_ok(&self, obj: Option<ItemId>) -> GetobjOk {
        match obj.and_then(|obj| self.oclass(obj)) {
            Some(ItemClass::Potion) => GetobjOk::Suggest,
            _ => GetobjOk::Exclude,
        }
    }

    /// C `poof(potion)`: one of the potion is gone.
    // C: potion.c poof
    pub(super) fn poof(&mut self, potion: ItemId) {
        if self.arena.items[potion].obj.dknown {
            self.trycall(potion);
        }
        self.useup(potion);
    }

    /// C `potion_dip(obj, potion)`, with `None` for `&hands_obj`: whether it
    /// takes a move (`ECMD_TIME`).
    // not modelled: potion->in_use, which keeps the potion out of a bones file (M8)
    // C: potion.c potion_dip
    fn potion_dip(
        &mut self,
        obj: Option<ItemId>,
        potion: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if obj == Some(potion) && self.arena.items[potion].quantity == 1 {
            say(events, PotionDipLine::KleinBottle.text(self.locale));
            return false;
        }
        let Some(obj) = obj else {
            let hand = self.body_part(self.player_id, Part::Hand);
            say(events, &Messages::cant_fit_hand(hand, self.locale));
            return false;
        };
        self.arena.items[obj].obj.pickup_prev = false; // no longer 'recently picked up'
        let (otyp, into) = (self.otyp(obj), self.otyp(potion));
        if into == Some(K::POT_WATER) {
            if self.dip_into_water(obj, potion, events) {
                self.poof(potion);
                return true;
            }
        } else if [otyp, into].contains(&Some(K::POT_POLYMORPH)) {
            self.dip_into_polymorph(obj, potion, events);
            return true;
        } else if self.oclass(obj) == Some(ItemClass::Potion) && otyp != into {
            self.mix_potions(obj, potion, events);
            return true;
        }
        let done = self.acid_on_lichen(obj, potion, events)
            || self.towel_soaks(obj, potion, events)
            || self.dip_poisonable(obj, potion, events)
            || self.acid_corrodes(obj, potion, events)
            || self.oil_on_weapon(obj, potion, events)
            || self.oil_into_lamp(obj, potion, events)
            || self.horn_changes_potion(obj, potion, events);
        if !done {
            say(events, Messages::interesting(self.locale));
        }
        true
    }

    /// `potion_dip` into water: whether anything happened.
    // C: potion.c potion_dip
    fn dip_into_water(&mut self, obj: ItemId, potion: ItemId, events: &mut Vec<GameEvent>) -> bool {
        // Blindfolded_only: she takes the blindfold itself off to dip it
        let blindfold = self.worn.ublindf == Some(obj) && self.blindfolded() && !self.blinded();
        let useeit = !self.blind() || blindfold;
        let who = self.yobjnam2_observe(obj, None);
        let obj_glows = Messages::yobjnam2_glows(&who, self.is_plural(obj), self.locale);
        self.H2Opotion_dip(potion, obj, useeit, &obj_glows, events)
    }

    /// `potion_dip` where either is a potion of polymorph.
    // C: potion.c potion_dip
    fn dip_into_polymorph(&mut self, obj: ItemId, potion: ItemId, events: &mut Vec<GameEvent>) {
        let save_otyp = self.otyp(obj);
        let changed = match save_otyp {
            Some(K::POT_POLYMORPH) => potion,
            _ => obj,
        };
        // some objects can't be polymorphed
        if self.obj_unpolyable(changed) {
            say(events, Messages::nothing_happens(self.locale));
            return;
        }
        // not modelled: livelog of the first one (M8)
        record_polypile(&mut self.conducts);
        let obj = self.poly_obj(obj, None, events);
        // a worn amulet that became one of change is used up as she wears it
        if !self.arena.items.contains_key(obj) {
            self.makeknown(K::POT_POLYMORPH);
        } else if self.otyp(obj) != save_otyp {
            self.makeknown(K::POT_POLYMORPH);
            self.useup(potion);
            let line = self.prinv(None, obj, None, 0);
            say(events, &line);
        } else {
            say(events, Messages::nothing_seems_to_happen(self.locale));
            self.poof(potion);
        }
    }

    /// A lichen corpse, as a litmus paper.
    // not modelled: hcolor's random color of a hallucinating hero (M8)
    // C: potion.c potion_dip
    fn acid_on_lichen(&mut self, obj: ItemId, potion: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let species = self.species_of(obj).and_then(|d| d.id);
        let lichen = species == Some(MonsterSpeciesId::LICHEN);
        let corpse = self.otyp(obj) == Some(K::CORPSE);
        if self.otyp(potion) != Some(K::POT_ACID) || !corpse || !lichen {
            return false;
        }
        let name = self.cxname_observe(obj);
        let who = match self.locale {
            Locale::En => cap_the(&name),
            Locale::Uk => name,
        };
        let diluted = self.arena.items[potion].obj.odiluted;
        let line = Messages::lichen_turns(
            &who,
            self.is_plural(obj),
            self.blind(),
            diluted,
            self.locale,
        );
        say(events, &line);
        if self.arena.items[potion].obj.dknown {
            self.trycall(potion);
        }
        true
    }

    /// Water that `H2Opotion_dip` made a towel wet with.
    // C: potion.c potion_dip
    fn towel_soaks(&mut self, obj: ItemId, potion: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let water = self.otyp(potion) == Some(K::POT_WATER);
        if !water || self.otyp(obj) != Some(K::TOWEL) {
            return false;
        }
        say(events, PotionDipLine::TowelSoaks.text(self.locale));
        self.poof(potion);
        true
    }

    /// A missile takes poison, or healing takes it off.
    // C: potion.c potion_dip
    fn dip_poisonable(&mut self, obj: ItemId, potion: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let skill = self.otyp(obj).and_then(nethacked_data::item_skill_id);
        if !self.is_poisonable(&self.arena.items[obj], skill) {
            return false;
        }
        let poisoned = self.arena.items[obj].poisoned;
        match self.otyp(potion) {
            Some(K::POT_SICKNESS) if !poisoned => {
                let one_of = self.arena.items[potion].quantity > 1;
                let (what, of) = (self.the_xname_observe(potion), self.the_xname_observe(obj));
                let line = Messages::forms_a_coating(&what, one_of, &of, self.locale);
                say(events, &line);
                self.arena.items[obj].poisoned = true;
            }
            Some(K::POT_HEALING | K::POT_EXTRA_HEALING | K::POT_FULL_HEALING)
                if poisoned && !self.permapoisoned(obj) =>
            {
                let of = self.the_xname_observe(obj);
                say(events, &Messages::coating_wears_off(&of, self.locale));
                self.arena.items[obj].poisoned = false;
            }
            _ => return false,
        }
        self.poof(potion);
        true
    }

    // C: potion.c potion_dip
    fn acid_corrodes(&mut self, obj: ItemId, potion: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.otyp(potion) != Some(K::POT_ACID) {
            return false;
        }
        let er = self.erode_obj(obj, None, ErodeType::Corrode, EF_GREASE, events);
        if er == ErodeResult::Nothing {
            return false;
        }
        self.poof(potion);
        true
    }
}
