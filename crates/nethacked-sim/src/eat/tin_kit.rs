//! Making tins (C apply.c `use_tinning_kit`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::{is_rider, touch_petrifies};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{Messages, TinLine};
use nethacked_types::{ItemClass, HOMEMADE_TIN};

use super::floor::FloorFor;
use crate::events::GameEvent;
use crate::mkobj::species::TinForce;
use crate::untrap::GetobjOk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `tinnable(corpse)`: whole, and with something to eat.
    // C: apply.c tinnable
    pub(crate) fn tinnable(&self, corpse: ItemId) -> bool {
        self.arena.items[corpse].obj.oeaten == 0
            && (self.corpsenm(corpse))
                .is_some_and(|m| self.ruleset.monsters[m].corpse_nutrition != 0)
    }

    /// C `tin_ok(obj)`: what a tinning kit suggests.
    // C: eat.c tin_ok
    pub fn tin_ok(&self, obj: ItemId) -> GetobjOk {
        if self.arena.items[obj].class != ItemClass::Food {
            GetobjOk::Exclude
        } else if self.otyp(obj) != Some(K::CORPSE) || !self.tinnable(obj) {
            GetobjOk::ExcludeSelectable
        } else {
            GetobjOk::Suggest
        }
    }

    /// C `use_tinning_kit(obj)` up to its questions. It takes the move,
    /// whatever comes of it.
    // C: apply.c use_tinning_kit
    pub(crate) fn use_tinning_kit(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[obj].enchantment <= 0 {
            return say(events, TinLine::OutOfTins.text(self.locale));
        }
        self.floorfood(FloorFor::Tin(obj), false, events);
    }

    /// `use_tinning_kit` with the corpse chosen.
    // C: part of apply.c use_tinning_kit
    pub(crate) fn tin_chosen(&mut self, kit: ItemId, corpse: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[corpse].obj.oeaten != 0 {
            return say(events, TinLine::PartlyEaten.text(self.locale));
        }
        let Some(mnum) = self.corpsenm(corpse) else {
            return;
        };
        let def = self.ruleset.monsters[mnum].clone();
        if touch_petrifies(&def) && !self.stone_resistance() && self.worn.uarmg.is_none() {
            self.tins_barehanded(corpse, events);
            if self.ending.game.is_some() {
                return;
            }
        }
        if is_rider(&def) {
            let line = match self.revive_corpse(corpse, events) {
                true => {
                    let words = TinLine::WarPreservesNot.text(self.locale);
                    Messages::verbalize(words, self.locale)
                }
                false => TinLine::CorpseEvades.text(self.locale).into(),
            };
            return say(events, &line);
        }
        if def.corpse_nutrition == 0 {
            return say(events, TinLine::Insubstantial.text(self.locale));
        }
        self.consume_obj_charge(kit, true, events);
        let can = self.mksobj(K::TIN, false, false);
        self.put_corpsenm(can, Some(mnum));
        self.arena.items[can].buc = self.arena.items[kit].buc;
        self.set_own_weight(can);
        self.arena.items[can].obj.known = true;
        // mark tinned tins; no spinach allowed...
        self.set_tin_variety(can, TinForce::Variety(HOMEMADE_TIN));
        self.uses_tinned_corpse(corpse, events);
        let tin = self.doname_observe(can);
        let drop = Messages::cannot_pick_up_tin(&tin, self.locale);
        self.hold_another_object(can, Some(drop), None, events);
    }

    // C: part of apply.c use_tinning_kit
    fn tins_barehanded(&mut self, corpse: ItemId, events: &mut Vec<GameEvent>) {
        let name = self.cxname_observe(corpse);
        let survives = self.poly_when_stoned_ptr(self.youmonst_data());
        say(
            events,
            &Messages::tin_barehanded(&name, survives, self.locale),
        );
        let killer = match survives {
            true => String::new(),
            false => format!("trying to tin {} without gloves", nethacked_i18n::an(&name)),
        };
        self.instapetrify(&killer, events);
    }

    /// The shop's corpse is hers now.
    // C: part of apply.c use_tinning_kit
    fn uses_tinned_corpse(&mut self, corpse: ItemId, events: &mut Vec<GameEvent>) {
        let item = &self.arena.items[corpse];
        let (unpaid, no_charge) = (item.obj.unpaid, item.obj.no_charge);
        let bought = match self.get_obj_location(corpse) {
            _ if self.is_carried(corpse) => unpaid,
            Some(at) => self.costly_spot(at) && !no_charge,
            None => false,
        };
        if bought {
            let words = TinLine::YouBoughtIt.text(self.locale);
            say(events, &Messages::verbalize(words, self.locale));
        }
        self.use_up_one(corpse, events);
    }
}
