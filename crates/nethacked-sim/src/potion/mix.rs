//! A potion dipped into another (C `mixtype`, `dip_potion_explosion` and
//! `potion_dip`'s mixtures).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{Messages, PotionDipLine};
use nethacked_types::{Buc, ItemClass, BOLT_LIM};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mixtype(o1, o2)`: what `o1` dipped into `o2` makes; `None` is
    /// `STRANGE_OBJECT`.
    // C: potion.c mixtype
    pub(super) fn mixtype(&mut self, o1: ItemId, o2: ItemId) -> Option<K> {
        let (mut o1typ, mut o2typ) = (self.otyp(o1)?, self.otyp(o2)?);
        // cut down on the number of cases below
        let swaps = matches!(
            o2typ,
            K::POT_GAIN_LEVEL
                | K::POT_GAIN_ENERGY
                | K::POT_HEALING
                | K::POT_EXTRA_HEALING
                | K::POT_FULL_HEALING
                | K::POT_ENLIGHTENMENT
                | K::POT_FRUIT_JUICE
        );
        if self.oclass(o1) == Some(ItemClass::Potion) && swaps {
            std::mem::swap(&mut o1typ, &mut o2typ);
        }
        Some(match (o1typ, o2typ) {
            (K::POT_HEALING, K::POT_SPEED) => K::POT_EXTRA_HEALING,
            (K::POT_HEALING, K::POT_GAIN_LEVEL | K::POT_GAIN_ENERGY) => K::POT_EXTRA_HEALING,
            (K::POT_EXTRA_HEALING, K::POT_GAIN_LEVEL | K::POT_GAIN_ENERGY) => K::POT_FULL_HEALING,
            (K::POT_FULL_HEALING, K::POT_GAIN_LEVEL | K::POT_GAIN_ENERGY) => K::POT_GAIN_ABILITY,
            (
                K::POT_HEALING | K::POT_EXTRA_HEALING | K::POT_FULL_HEALING | K::UNICORN_HORN,
                K::POT_SICKNESS,
            ) => K::POT_FRUIT_JUICE,
            (
                K::POT_HEALING | K::POT_EXTRA_HEALING | K::POT_FULL_HEALING | K::UNICORN_HORN,
                K::POT_HALLUCINATION | K::POT_BLINDNESS | K::POT_CONFUSION,
            ) => K::POT_WATER,
            // "a-methyst" == "not intoxicated"
            (K::AMETHYST, K::POT_BOOZE) => K::POT_FRUIT_JUICE,
            (K::POT_GAIN_LEVEL | K::POT_GAIN_ENERGY, _) => return self.gain_mixes(o2typ),
            (K::POT_FRUIT_JUICE, K::POT_SICKNESS) => K::POT_SICKNESS,
            (K::POT_FRUIT_JUICE, K::POT_ENLIGHTENMENT | K::POT_SPEED) => K::POT_BOOZE,
            (K::POT_FRUIT_JUICE, K::POT_GAIN_LEVEL | K::POT_GAIN_ENERGY) => K::POT_SEE_INVISIBLE,
            (K::POT_ENLIGHTENMENT, K::POT_LEVITATION) if self.rn2(3) != 0 => K::POT_GAIN_LEVEL,
            (K::POT_ENLIGHTENMENT, K::POT_FRUIT_JUICE) => K::POT_BOOZE,
            (K::POT_ENLIGHTENMENT, K::POT_BOOZE) => K::POT_CONFUSION,
            _ => return None,
        })
    }

    /// `mixtype` of gain level or gain energy with `o2typ`.
    // C: potion.c mixtype
    fn gain_mixes(&mut self, o2typ: K) -> Option<K> {
        Some(match o2typ {
            K::POT_CONFUSION if self.rn2(3) != 0 => K::POT_BOOZE,
            K::POT_CONFUSION => K::POT_ENLIGHTENMENT,
            K::POT_HEALING => K::POT_EXTRA_HEALING,
            K::POT_EXTRA_HEALING => K::POT_FULL_HEALING,
            K::POT_FULL_HEALING => K::POT_GAIN_ABILITY,
            K::POT_FRUIT_JUICE => K::POT_SEE_INVISIBLE,
            K::POT_BOOZE => K::POT_HALLUCINATION,
            _ => return None,
        })
    }

    /// C `dip_potion_explosion(obj, dmg)`: whether the dipped potions explode.
    // C: potion.c dip_potion_explosion
    fn dip_potion_explosion(&mut self, obj: ItemId, dmg: i32, events: &mut Vec<GameEvent>) -> bool {
        let otyp = self.otyp(obj);
        let item = &self.arena.items[obj];
        let sure = item.buc == Buc::Cursed
            || otyp == Some(K::POT_ACID)
            || (otyp == Some(K::POT_OIL) && item.obj.lamplit);
        let smock = self.otyp(self.worn.uarmc) == Some(K::ALCHEMY_SMOCK);
        if !sure && self.rn2(if smock { 30 } else { 10 }) != 0 {
            return false;
        }
        let line = match self.deaf() {
            true => PotionDipLine::Explode,
            false => PotionDipLine::BoomExplode,
        };
        say(events, line.text(self.locale));
        let far = (BOLT_LIM + 1) * (BOLT_LIM + 1);
        self.wake_nearto(self.hero_coord(), far, events);
        self.exercise(Attr::Str, false, events);
        if self.takes_vapors() {
            self.potionbreathe(obj, events);
        }
        if self.arena.items.contains_key(obj) {
            self.useupall(obj);
        }
        self.losehp(dmg, Killer::an("alchemic blast"), events); // not physical damage
        true
    }

    /// How many of the stack `obj` a dip changes: only a part of a big one.
    // C: potion.c potion_dip
    fn dipped_amount(&mut self, obj: ItemId, magic: bool) -> u32 {
        let item = &self.arena.items[obj];
        let (amt, diluted) = (item.quantity, item.obj.odiluted);
        match (diluted, magic) {
            // a balance fix against cheap mass alchemy
            (true, _) if amt > 2 => 2,
            (false, true) if amt > 3 => self.rnd(amt.min(8) - 2) + 2, // 1..6 + 2
            (false, false) if amt > 7 => self.rnd(amt - 6) + 6,       // 1..(N-6) + 6
            _ => amt,
        }
    }

    /// `potion_dip` of a potion into one of another type.
    // C: potion.c potion_dip
    pub(super) fn mix_potions(&mut self, obj: ItemId, potion: ItemId, events: &mut Vec<GameEvent>) {
        let mixture = self.mixtype(obj, potion);
        let is_magic = |otyp: Option<K>| otyp.is_some_and(|k| self.oc_magic(k));
        let magic = match mixture {
            Some(_) => is_magic(mixture),
            None => is_magic(self.otyp(obj)) || is_magic(self.otyp(potion)),
        };
        let amt = self.dipped_amount(obj, magic);
        let (obj, part) = match amt < self.arena.items[obj].quantity {
            true => (self.splitobj(obj, amt), Some(amt)),
            false => (obj, None),
        };
        // [N of] the {obj(s)} mix(es) with [one of] {the potion}...
        let line = Messages::potions_mix(
            part,
            &self.simpleonames(obj),
            self.is_plural(obj),
            self.arena.items[potion].quantity > 1,
            &self.thesimpleoname(potion),
            self.locale,
        );
        say(events, &line);
        self.useup(potion); // now gone
        let dmg = amt + self.rnd(9);
        if self.dip_potion_explosion(obj, dmg as i32, events) {
            return;
        }
        let forget = self.blind() || self.hallucination();
        let item = &mut self.arena.items[obj];
        item.buc = Buc::Uncursed;
        item.obj.bknown = false;
        if forget {
            item.obj.dknown = false;
        }
        match mixture {
            Some(mixture) => self.set_otyp(obj, mixture),
            None if !self.mixes_at_random(obj, events) => return,
            None => {}
        }
        self.mixture_is_made(obj, events);
    }

    /// A mixture C has no recipe for; false when it evaporates.
    // C: potion.c potion_dip
    fn mixes_at_random(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let diluted = self.arena.items[obj].obj.odiluted;
        match if diluted { 1 } else { self.rnd(8) } {
            1 => self.set_otyp(obj, K::POT_WATER),
            2 | 3 => self.set_otyp(obj, K::POT_SICKNESS),
            4 => {
                let otmp = self.mkobj(Some(ItemClass::Potion), false);
                if let Some(otyp) = self.otyp(otmp) {
                    self.set_otyp(obj, otyp);
                    // oil uses obj->age field differently from other potions
                    if otyp == K::POT_OIL {
                        self.fixup_oil(obj, Some(otmp));
                    }
                }
                self.obfree(otmp);
            }
            _ => {
                self.useupall(obj);
                let line = match self.blind() {
                    true => PotionDipLine::Evaporates,
                    false => PotionDipLine::GlowsAndEvaporates,
                };
                say(events, line.text(self.locale));
                return false;
            }
        }
        true
    }

    /// How the mixture `obj` looks, and into the pack with it.
    // not modelled: hcolor's random color of a hallucinating hero (M8)
    // C: potion.c potion_dip
    fn mixture_is_made(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let otyp = self.otyp(obj);
        let water = otyp == Some(K::POT_WATER);
        self.arena.items[obj].obj.odiluted = !water;
        if water && !self.hallucination() {
            say(events, Messages::mixture_bubbles(self.blind(), self.locale));
        } else if !self.blind() {
            let descr = otyp.and_then(|otyp| self.oc_descr(otyp)).unwrap_or("");
            say(events, &Messages::mixture_looks(descr, self.locale));
        }
        // a part split off gets a slot of its own, or any of it a stack to
        // join; mixing while Fumbling drops the mixture
        self.freeinv(obj, events);
        self.hold_potion(obj, false, events);
    }

    /// C `hold_potion(potobj, drop_fmt, drop_arg, hold_msg)`: a transformed
    /// potion goes into the pack anew. `juggle` is of the two `drop_fmt`s.
    // the load she has with the potion still in the pack is allowed, as by C's
    // change of flags.pickup_burden
    // C: potion.c hold_potion
    pub(super) fn hold_potion(
        &mut self,
        potobj: ItemId,
        juggle: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let cap = self.hero_encumbrance();
        let doname = self.doname_observe(potobj);
        let drop_line = Messages::you_drop_potion(&doname, juggle, self.locale);
        self.obj_extract_self(potobj);
        self.hold_with_burden(potobj, Some(drop_line), None, cap, events);
    }
}
