//! C eat.c `floorfood`: what lies here is asked about before the pack, to eat,
//! to offer or to tin.

use nethacked_arena::ItemId;
use nethacked_data::mondata::{is_clinger, metallivorous, vegan};
use nethacked_data::{objclass_of, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::objnam::{ansimpleoname, doname};
use nethacked_i18n::Messages;
use nethacked_types::{ItemClass, Tile, TrapType};

use crate::events::GameEvent;
use crate::question::{
    Chosen, FloorStep, Getobj, ItemsAsk, MagicAsk, FLOOR_EAT, FLOOR_TIN, OPEN_TIN,
};
use crate::sight::UTrapType;
use crate::untrap::GetobjOk;
use crate::world::{say, SimulationWorld};

/// What `floorfood` is asked for: C's `verb` and `corpsecheck`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FloorFor {
    Eat,
    Offer,
    /// With this tinning kit.
    Tin(ItemId),
}

impl FloorFor {
    /// What a question of `ItemsAsk` is about, by its kit.
    pub(crate) fn of_kit(kit: Option<ItemId>) -> Self {
        kit.map_or(Self::Eat, Self::Tin)
    }

    fn kit(self) -> Option<ItemId> {
        match self {
            Self::Tin(kit) => Some(kit),
            _ => None,
        }
    }
}

impl SimulationWorld {
    /// C `is_edible(obj)`: whether what she is now can eat it.
    // C: eat.c is_edible
    pub fn is_edible(&self, obj: ItemId) -> bool {
        let otyp = self.otyp(obj);
        // protect invocation tools but not Rider corpses (handled elsewhere)
        if otyp.is_some_and(|k| objclass_of(k).unique) {
            return false;
        }
        let class = self.arena.items[obj].class;
        let form = self.youmonst_data();
        let id = form.and_then(|d| d.id);
        let burns = || self.damageable(class, otyp);
        if id == Some(M::FIRE_ELEMENTAL) && burns().flammable {
            return true;
        }
        if form.is_some_and(metallivorous)
            && self.is_metallic(obj)
            && (id != Some(M::RUST_MONSTER) || burns().rustprone)
        {
            return true;
        }
        match self.ruleset.monsters[self.hero.umonnum].id {
            // ghouls only eat non-veggy corpses or eggs (see dogfood())
            Some(M::GHOUL) => {
                let meat = |m: usize| !vegan(&self.ruleset.monsters[m]);
                otyp == Some(K::EGG)
                    || (otyp == Some(K::CORPSE) && self.corpsenm(obj).is_some_and(meat))
            }
            // g-cubes can eat containers and retain all contents as engulfed
            // items, but poly'd player can't do that
            Some(M::GELATINOUS_CUBE) if self.is_organic(obj) && !self.has_contents(obj) => true,
            _ => class == ItemClass::Food,
        }
    }

    /// C `eat_ok` of a thing of the pack.
    // C: eat.c eat_ok
    pub fn eat_ok(&self, obj: ItemId) -> GetobjOk {
        match self.is_edible(obj) {
            true => GetobjOk::Suggest,
            false => GetobjOk::ExcludeSelectable,
        }
    }

    /// Whether gold is food for what she is: `is_edible` of her purse.
    // C: part of eat.c eat_ok
    pub fn eats_gold(&self) -> bool {
        let form = self.youmonst_data();
        form.is_some_and(|d| metallivorous(d) && d.id != Some(M::RUST_MONSTER))
    }

    /// Whether the tool of a question is a tin opener, not a kit.
    pub fn is_tin_opener(&self, kit: Option<ItemId>) -> bool {
        kit.is_some_and(|k| self.otyp(k) == Some(K::TIN_OPENER))
    }

    /// `getobj("open", tinopen_ok)`, `getobj("eat", eat_ok)` or `getobj("tin", tin_ok)`.
    pub(crate) fn floor_getobj(&self, kit: Option<ItemId>) -> Getobj {
        match kit {
            Some(_) if self.is_tin_opener(kit) => OPEN_TIN,
            Some(_) => FLOOR_TIN,
            None if self.eats_gold() => Getobj {
                gold: GetobjOk::Suggest,
                ..FLOOR_EAT
            },
            None => FLOOR_EAT,
        }
    }

    /// C `floorfood(verb, corpsecheck)`: what is chosen goes on to `doeat`,
    /// `dosacrifice` or `use_tinning_kit`.
    // C: eat.c floorfood
    pub(crate) fn floorfood(
        &mut self,
        what: FloorFor,
        menu_requested: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let here = self.hero_coord();
        let clings = self.youmonst_data().is_some_and(is_clinger);
        let above = || self.wwalking() || clings || (self.flying() && !self.breathless());
        // if we can't touch floor objects then use invent food only; same
        // when 'm' prefix is used
        if menu_requested
            || !self.can_reach_floor(true)
            || (what == FloorFor::Eat && self.usteed().is_some())
            || (self.is_pool_or_lava(here) && above())
        {
            return self.food_of_pack(what, false, events);
        }
        self.ask_floor_step(what, None, events);
    }

    /// Asks the question of `floorfood` that comes after `after`; without
    /// one the pack is next.
    // C: part of eat.c floorfood
    fn ask_floor_step(
        &mut self,
        what: FloorFor,
        after: Option<FloorStep>,
        events: &mut Vec<GameEvent>,
    ) {
        let mut declined = after.is_some();
        let mut last = after;
        while let Some(step) = self.next_floor_step(what, last) {
            last = Some(step);
            let prompt = match step {
                FloorStep::BearTrap => {
                    Messages::eat_bear_trap(self.in_bear_trap(), self.locale).to_string()
                }
                FloorStep::IronBars => match self.iron_bars_question(events) {
                    Some(prompt) => prompt,
                    None => {
                        declined = true;
                        continue;
                    }
                },
                FloorStep::Gold => {
                    let gold = self.g_at(self.hero_coord());
                    let pieces = gold.map_or(0, |g| self.arena.items[g].quantity);
                    Messages::eat_gold(pieces, self.locale)
                }
                // blind and without gloves, she feels a cockatrice before she
                // is asked; if life-saved, that ends the attempt
                FloorStep::Thing(obj)
                    if self.otyp(obj) == Some(K::CORPSE)
                        && self.will_feel_cockatrice(obj, false) =>
                {
                    return self.feel_cockatrice(obj, false, events);
                }
                FloorStep::Thing(obj) => self.floor_thing_question(what, obj),
            };
            return match (what, step) {
                (FloorFor::Offer, FloorStep::Thing(corpse)) => {
                    self.ask_magic(MagicAsk::Offer { corpse }, prompt, Vec::new());
                }
                _ => {
                    let kit = what.kit();
                    self.ask_items(ItemsAsk::Floor { kit, step }, prompt, Vec::new());
                }
            };
        }
        self.food_of_pack(what, declined, events);
    }

    /// Whether `floorfood` has something at her feet to ask `e` about: food, and for a form
    /// that eats metal a bear trap, iron bars or gold.
    // C: part of eat.c floorfood
    pub fn something_to_eat_here(&self) -> bool {
        self.next_floor_step(FloorFor::Eat, None).is_some()
    }

    /// The step after `after` that has something to ask about.
    // C: part of eat.c floorfood
    fn next_floor_step(&self, what: FloorFor, after: Option<FloorStep>) -> Option<FloorStep> {
        let here = self.hero_coord();
        let form = self.youmonst_data();
        let metal = what == FloorFor::Eat && form.is_some_and(metallivorous);
        let mut steps = Vec::new();
        if metal {
            let trap = self.level.traps.get(&here);
            if trap.is_some_and(|t| t.tseen && t.trap_type == TrapType::BearTrap) {
                steps.push(FloorStep::BearTrap);
            }
            if *self.level.get_tile(here) == Tile::IronBars {
                steps.push(FloorStep::IronBars);
            }
            if self.eats_gold() && self.g_at(here).is_some() {
                steps.push(FloorStep::Gold);
            }
        }
        let fits = |o: &ItemId| match what {
            FloorFor::Eat => self.arena.items[*o].class != ItemClass::Coin && self.is_edible(*o),
            FloorFor::Offer => self.otyp(*o) == Some(K::CORPSE),
            FloorFor::Tin(_) => self.otyp(*o) == Some(K::CORPSE) && self.tinnable(*o),
        };
        let pile = self.arena.items_at_floor(here).into_iter();
        steps.extend(pile.filter(fits).map(FloorStep::Thing));
        let from = match after {
            None => 0,
            Some(a) => steps.iter().position(|s| *s == a)? + 1,
        };
        steps.get(from).copied()
    }

    /// C `u.utrap && u.utraptype == TT_BEARTRAP`.
    fn in_bear_trap(&self) -> bool {
        self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BearTrap
    }

    /// The question about the bars; `None`: she is told why she cannot.
    // C: part of eat.c floorfood
    fn iron_bars_question(&mut self, events: &mut Vec<GameEvent>) -> Option<String> {
        let here = self.hero_coord();
        let nodig = self.level.sq(here).nondiggable;
        if nodig || self.player_nutrition > 1500 {
            say(events, Messages::bars_uneaten(nodig, self.locale));
            return None;
        }
        let dig = &self.carry.digging;
        let resume = dig.chew && dig.pos == Some(here) && dig.level == self.dig_level();
        Some(Messages::eat_iron_bars(resume, self.locale).into())
    }

    /// "There is <an object> here; <verb> it?"
    // C: part of eat.c floorfood
    fn floor_thing_question(&mut self, what: FloorFor, obj: ItemId) -> String {
        let one = self.arena.items[obj].quantity == 1;
        let [before, after] = match what {
            FloorFor::Offer => Messages::sacrifice_it(one, self.locale),
            _ => Messages::eat_or_tin_it(what.kit().is_some(), one, self.locale),
        };
        let last = if one { "something" } else { "things" };
        let alt = Some(&ansimpleoname as _);
        self.safe_qbuf_observe(before, after, obj, &doname, alt, last)
    }

    /// Her answer about `step`: yes, no (on to the next), or `None`, quit.
    // C: part of eat.c floorfood
    pub(crate) fn floorfood_answered(
        &mut self,
        what: FloorFor,
        step: FloorStep,
        yes: Option<bool>,
        events: &mut Vec<GameEvent>,
    ) {
        match (yes, step) {
            (None, _) => {}
            (Some(false), _) => self.ask_floor_step(what, Some(step), events),
            (_, FloorStep::BearTrap) => self.eat_bear_trap(events),
            (_, FloorStep::IronBars) => {
                if !self.check_capacity(events) {
                    // as if digging rather than via the eat occupation
                    let here = self.hero_coord();
                    let more = self.still_chewing(here, events);
                    if more && *self.level.get_tile(here) == Tile::IronBars {
                        say(events, Messages::pause_to_swallow(self.locale));
                    }
                    self.scheduler
                        .hero_act(nethacked_core::energy::NORMAL_SPEED);
                }
            }
            (_, FloorStep::Gold) => {
                if let Some(gold) = self.g_at(self.hero_coord()) {
                    self.eat_this(gold, events);
                }
            }
            (_, FloorStep::Thing(obj)) => self.floorfood_gives(what, obj, events),
        }
    }

    /// The trap comes off the floor; who carries too much puts it back.
    // C: part of eat.c floorfood
    fn eat_bear_trap(&mut self, events: &mut Vec<GameEvent>) {
        let held = self.in_bear_trap();
        self.deltrap(self.hero_coord(), events);
        if held {
            self.reset_utrap(true, events);
        }
        let beartrap = self.mksobj(K::BEARTRAP, true, false);
        let line = Messages::only_disarm_bear_trap(held, self.locale);
        match self.check_capacity_saying(line, events) {
            true => self.dropy(beartrap, events), // put it on the floor
            false => self.eat_this(beartrap, events),
        }
    }

    /// `floorfood` returns `obj` to its caller.
    // C: part of eat.c floorfood
    fn floorfood_gives(&mut self, what: FloorFor, obj: ItemId, events: &mut Vec<GameEvent>) {
        match what {
            FloorFor::Eat => self.eat_this(obj, events),
            FloorFor::Offer => self.offering_chosen(obj, events),
            FloorFor::Tin(kit) => self.tin_chosen(kit, obj, events),
        }
    }

    /// `getobj` of `floorfood`, which does not prompt where nothing edible is
    /// carried; `other` is C's `getobj_else`. An offering of the pack is
    /// named by the client (`ActionAst::Sacrifice`).
    // C: part of eat.c floorfood
    fn food_of_pack(&mut self, what: FloorFor, other: bool, events: &mut Vec<GameEvent>) {
        let q = self.floor_getobj(what.kit());
        let gold = q.gold == GetobjOk::Suggest && self.player_gold > 0;
        let fits = |o: &ItemId| match what {
            FloorFor::Offer => matches!(
                self.otyp(*o),
                Some(K::CORPSE | K::AMULET_OF_YENDOR | K::FAKE_AMULET_OF_YENDOR)
            ),
            _ => (q.ok)(self, *o) == GetobjOk::Suggest,
        };
        if !gold && !self.invent().iter().any(fits) {
            let verb = match what {
                FloorFor::Offer => "sacrifice",
                _ => q.word,
            };
            let line = match other {
                true => Messages::nothing_else_to(verb, self.locale),
                false => Messages::nothing_to(verb, self.locale),
            };
            say(events, &line);
        } else if what != FloorFor::Offer {
            let prompt = self.getobj_question(&q);
            let kit = what.kit();
            self.ask_items(ItemsAsk::FloorPick { kit }, prompt, Vec::new());
        }
    }

    /// What `getobj` came to.
    // C: part of eat.c floorfood
    pub(crate) fn floorfood_picked(
        &mut self,
        what: FloorFor,
        chosen: Chosen,
        events: &mut Vec<GameEvent>,
    ) {
        match chosen {
            Chosen::Object(obj) if what != FloorFor::Eat => {
                match self.otyp(obj) == Some(K::CORPSE) && self.tinnable(obj) {
                    true => self.floorfood_gives(what, obj, events),
                    false => say(events, Messages::cant_tin_that(self.locale)),
                }
            }
            Chosen::Object(obj) => self.eat_this(obj, events),
            Chosen::Gold if what == FloorFor::Eat => self.eat_gold(events),
            _ => {}
        }
    }

    /// `doeat` of her purse, which is no object until it is taken out.
    // C: part of eat.c doeat
    pub(crate) fn eat_gold(&mut self, events: &mut Vec<GameEvent>) {
        if self.check_capacity(events) {
            return;
        }
        if !self.eats_gold() {
            return say(events, &Messages::cannot_verb_gold("eat", self.locale));
        }
        let coins = self.purse_coins(self.player_gold);
        self.eat_unwarned(coins, events);
    }
}
