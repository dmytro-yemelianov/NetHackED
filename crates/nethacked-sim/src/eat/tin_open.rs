//! What an open tin holds (C eat.c `consume_tin`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::{metallivorous, type_is_pname};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::{Messages, Sailor, TinLine, TinMeat};
use nethacked_types::generated::grammar::TINTXTS;
use nethacked_types::{Buc, HOMEMADE_TIN};

use super::Victual;
use crate::events::GameEvent;
use crate::mkobj::species::{Mndx, SPINACH_TIN};
use crate::objnam::the_unique_pm;
use crate::question::ItemsAsk;
use crate::shk::{COST_DSTROY, COST_OPEN};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// If she ate the tin itself, chance to not eat contents gets bypassed.
    fn eats_tin(&self) -> bool {
        self.youmonst_data().is_some_and(metallivorous)
    }

    /// C `costly_tin(alter_type)`: checks and possibly charges for one tin,
    /// splitting the stack if necessary; the tin she opens.
    // C: eat.c costly_tin
    fn costly_tin(&mut self, tin: ItemId, how: i32, events: &mut Vec<GameEvent>) -> ItemId {
        let unpaid = match self.arena.items[tin].location {
            nethacked_arena::ItemLocation::Floor(at) => {
                self.costly_spot(at) && !self.arena.items[tin].obj.no_charge
            }
            _ => self.arena.items[tin].obj.unpaid,
        };
        if !unpaid {
            return tin;
        }
        let one = match self.arena.items[tin].quantity {
            0 | 1 => tin,
            _ => self.splitobj(tin, 1),
        };
        self.moveloop.tin.tin = Some(one);
        self.costly_alteration(one, how, events);
        one
    }

    /// C `use_up_tin(tin)`: finishes `consume_tin`; also potentially used by
    /// `cprefx` and `cpostfx`.
    // C: eat.c use_up_tin
    pub(crate) fn use_up_tin(&mut self, tin: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items.contains_key(tin) {
            self.use_up_one(tin, events);
        }
        self.moveloop.tin.tin = None;
    }

    /// The tin is known, unless its opening told nothing.
    fn tin_becomes_known(&mut self, tin: ItemId) {
        self.observe_object(tin);
        self.arena.items[tin].obj.known = true;
    }

    /// C `consume_tin(mesg)` up to "Eat it?".
    // C: eat.c consume_tin
    pub(super) fn consume_tin(&mut self, mesg: TinLine, events: &mut Vec<GameEvent>) {
        let Some(tin) = self.moveloop.tin.tin else {
            return;
        };
        let way = self.tin_variety(tin, false);
        let (trapped, buc) = (self.arena.items[tin].trapped, self.arena.items[tin].buc);
        if trapped || (buc == Buc::Cursed && way != HOMEMADE_TIN && self.rn2(8) == 0) {
            self.b_trapped("tin", false, events);
            if self.ending.game.is_none() {
                let tin = self.costly_tin(tin, COST_DSTROY, events);
                self.use_up_tin(tin, events);
            }
            return;
        }
        say(events, mesg.text(self.locale));
        let asks = match (way == SPINACH_TIN, self.corpsenm(tin)) {
            (true, _) => {
                self.finds_spinach(tin, events);
                true
            }
            (false, Some(mnum)) => {
                self.smells_tin(mnum, events);
                true
            }
            (false, None) => {
                self.finds_empty(tin, events);
                false
            }
        };
        if !asks {
        } else if self.eats_tin() {
            self.tin_eaten(tin, way, true, events);
        } else {
            let prompt = Messages::eat_it(self.locale).into();
            self.ask_items(ItemsAsk::TinEat { tin, way }, prompt, Vec::new());
        }
    }

    // C: part of eat.c consume_tin
    fn finds_empty(&mut self, tin: ItemId, events: &mut Vec<GameEvent>) {
        let line = if !self.hallucination() {
            TinLine::Empty
        } else if self.rn2(2) != 0 {
            TinLine::AirSouffle
        } else {
            TinLine::DehydratedWater
        };
        say(events, line.text(self.locale));
        self.tin_becomes_known(tin);
        let tin = self.costly_tin(tin, COST_OPEN, events);
        self.use_up_tin(tin, events);
        if self.eats_tin() {
            self.lesshungry(5, events); // metallivorous hero ate the tin itself
        }
    }

    // C: part of eat.c consume_tin
    fn finds_spinach(&mut self, tin: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[tin].buc == Buc::Cursed {
            // not modelled: hcolor's hallucinated colour (display RNG, M8)
            let seen = !self.blind();
            return say(events, Messages::decaying_substance(seen, self.locale));
        }
        say(events, TinLine::Spinach.text(self.locale));
        self.tin_becomes_known(tin);
    }

    /// Who eats the metal does not smell first.
    // C: part of eat.c consume_tin
    fn smells_tin(&mut self, mnum: Mndx, events: &mut Vec<GameEvent>) {
        if self.eats_tin() {
            return;
        }
        let def = &self.ruleset.monsters[mnum];
        let chicken = matches!(def.id, Some(M::COCKATRICE | M::CHICKATRICE))
            && (self.stone_resistance() || self.hallucination());
        // not modelled: rndmonnam under Hallucination (display RNG, M8)
        let what = if chicken {
            TinMeat::Chicken
        } else if the_unique_pm(def) {
            TinMeat::Unique(&def.name)
        } else if type_is_pname(def) {
            TinMeat::Name(&def.name)
        } else {
            TinMeat::Many(&def.name)
        };
        say(events, &Messages::tin_smells_like(what, self.locale));
    }

    /// C `consume_tin` after "Eat it?"; `way` is its `r`, already drawn.
    // C: part of eat.c consume_tin
    pub(crate) fn tin_eaten(
        &mut self,
        tin: ItemId,
        way: i8,
        eat: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.items.get(tin).is_none() {
            return;
        }
        let spinach = way == SPINACH_TIN;
        if !eat {
            say(events, TinLine::Discard.text(self.locale));
            if !spinach && !self.hallucination() {
                self.tin_becomes_known(tin);
            }
            let tin = self.costly_tin(tin, COST_OPEN, events);
            return self.use_up_tin(tin, events);
        }
        match self.corpsenm(tin) {
            Some(mnum) if !spinach => self.eat_tinned_meat(tin, mnum, way, events),
            _ => self.eat_spinach(tin, events),
        }
    }

    // C: part of eat.c consume_tin
    fn eat_tinned_meat(&mut self, tin: ItemId, mnum: Mndx, way: i8, events: &mut Vec<GameEvent>) {
        // in case stop_occupation() was called on previous meal
        self.moveloop.victual = Victual::default();
        let how = &TINTXTS[way as usize];
        let def = &self.ruleset.monsters[mnum];
        let cnutrit = def.corpse_nutrition as i32;
        say(
            events,
            &Messages::consume_tinned(how.txt, &def.name, self.locale),
        );
        self.eating_conducts(mnum, events);
        self.tin_becomes_known(tin);
        // charge for one at pre-eating cost
        let tin = self.costly_tin(tin, COST_OPEN, events);
        // cprefx() or cpostfx() might use up tin to keep it out of bones
        self.cprefx(mnum, events);
        if self.moveloop.tin.tin.is_some() && self.ending.game.is_none() {
            self.cpostfx(mnum, events);
        }
        if self.moveloop.tin.tin.is_none() || self.ending.game.is_some() {
            return;
        }
        if how.nut < 0 {
            // rotten
            let turns = self.rn1(15, 10);
            self.make_vomiting(i64::from(turns), false, events);
        } else {
            // nutrition from a homemade tin (made from a single corpse)
            // shouldn't be more than nutrition from the corresponding corpse
            let mut nutamt = match way == HOMEMADE_TIN {
                true => how.nut.min(cnutrit),
                false => how.nut,
            };
            if self.eats_tin() {
                nutamt += 5; // metallivorous hero ate the tin itself
            }
            // use up tin now; lesshungry() could be fatal and produce bones
            self.use_up_tin(tin, events);
            self.lesshungry(nutamt, events);
        }
        if how.greasy && self.ending.game.is_none() {
            self.greasy_fingers(how.txt, events);
        }
        if self.moveloop.tin.tin.is_some() && self.ending.game.is_none() {
            self.use_up_tin(tin, events);
        }
    }

    /// Normal hero is !Glib, because you can't open tins when Glib, but one
    /// polymorphed into metallivorous form might already be Glib.
    // C: part of eat.c consume_tin
    fn greasy_fingers(&mut self, how: &str, events: &mut Vec<GameEvent>) {
        let already = (self.uprop(Prop::Glib).intrinsic & TIMEOUT) as i32;
        let more = self.rn1(11, 5); // 5..15
        self.make_glib(already + more, events);
        let fingers = self.fingers_or_gloves();
        let line = Messages::greasy_meal(how, &fingers, already != 0, self.locale);
        say(events, &line);
    }

    /// Same order as with non-spinach: conduct update, side-effects, shop
    /// handling, and nutrition.
    // C: part of eat.c consume_tin
    fn eat_spinach(&mut self, tin: ItemId, events: &mut Vec<GameEvent>) {
        // not modelled: livelog_printf of the first of each (M8)
        self.conducts.food += 1;
        let cursed = self.arena.items[tin].buc == Buc::Cursed;
        if !cursed {
            let who = if self.hallucination() {
                Sailor::Sweepea
            } else if !self.fixed_abil() {
                Sailor::Popeye
            } else if self.hero_female() {
                Sailor::OliveOyl
            } else {
                Sailor::Bluto
            };
            say(events, Messages::feel_like_sailor(who, self.locale));
        }
        events.extend(self.gainstr(cursed, 0, false));
        let tin = self.costly_tin(tin, COST_OPEN, events);
        let mut nutamt = match self.arena.items[tin].buc {
            Buc::Blessed => 600,
            Buc::Cursed => 200 + self.rnd(400) as i32,
            _ => 400 + self.rnd(200) as i32,
        };
        if self.eats_tin() {
            nutamt += 5; // metallivorous hero also eats the tin itself
        }
        // use up tin first; lesshungry() could be fatal and produce bones
        self.use_up_tin(tin, events);
        self.lesshungry(nutamt, events);
    }
}
