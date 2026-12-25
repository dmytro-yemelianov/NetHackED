//! Water, darkness and an engulfer put lights out, and fire lights them (C
//! `apply.c`, `light.c`, `trap.c` `ignite_items`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::mondata::{humanoid, is_floater, is_flyer};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Whether the hero sees the light go out: a monster's where it is seen,
    /// any other, which may be in transit, unless she is blind.
    // C: part of `snuff_candle` and `snuff_lit` (apply.c)
    fn sees_snuffed(&self, obj: ItemId) -> bool {
        match self.arena.items[obj].location {
            ItemLocation::CarriedBy(mon) if mon != self.player_id => {
                self.cansee(self.arena.actors[mon].coord)
            }
            _ => !self.blind(),
        }
    }

    /// C `snuff_candle(otmp)`: burning candles, or those of the candelabrum,
    /// go out as they are dropped, thrown or put into a box. Whether they
    /// burned.
    // C: apply.c snuff_candle
    pub(crate) fn snuff_candle(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let candle = self.is_candle(otmp);
        let menorah = self.otyp(otmp) == Some(K::CANDELABRUM_OF_INVOCATION);
        let item = &self.arena.items[otmp];
        if !(candle || menorah) || !item.obj.lamplit {
            return false;
        }
        let many = match candle {
            true => item.quantity > 1,
            false => item.enchantment > 1,
        };
        if self.sees_snuffed(otmp) {
            let whose = self.shk_your_cap(otmp);
            let line = Messages::candles_extinguished(&whose, menorah, many, self.locale);
            say(events, &line);
        }
        self.end_burn(otmp, true);
        true
    }

    /// C `snuff_lit(obj)`: a lit lamp is hit by water or put into a container,
    /// or a monster swallowed the hero. Whether it was lit.
    // C: apply.c snuff_lit
    pub(crate) fn snuff_lit(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if !self.arena.items[obj].obj.lamplit {
            return false;
        }
        let lamp = matches!(
            self.otyp(obj),
            Some(K::OIL_LAMP | K::MAGIC_LAMP | K::BRASS_LANTERN | K::POT_OIL)
        );
        if !lamp {
            return self.snuff_candle(obj, events);
        }
        if self.sees_snuffed(obj) {
            let who = self.yname2_observe(obj);
            let line = Messages::light_goes_out(&who, self.is_plural(obj), self.locale);
            say(events, &line);
        }
        self.end_burn(obj, true);
        true
    }

    /// C `splash_lit(obj)`: water hits a lit object. A lantern that someone
    /// holds goes out only under water, where it loses some of its battery.
    // C: apply.c splash_lit
    pub(crate) fn splash_lit(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let lantern = self.otyp(obj) == Some(K::BRASS_LANTERN);
        let mut dunk = false;
        if self.arena.items[obj].obj.lamplit && lantern {
            if let Some((sees, hears, dunked)) = self.lantern_splashed(obj) {
                dunk = dunked;
                if sees || hears {
                    let who = self.yname2_observe(obj);
                    say(
                        events,
                        &Messages::lantern_crackles(&who, hears, sees, self.locale),
                    );
                }
                if !dunk {
                    return false;
                }
            }
        }
        let result = self.snuff_lit(obj, events);
        // simpler after the lantern has been snuffed
        if dunk {
            // drain some of the battery but don't short it out entirely
            let age = &mut self.arena.items[obj].obj.age;
            *age -= if *age > 200 { 100 } else { *age / 2 };
        }
        result
    }

    /// `splash_lit`'s lit lantern that the hero or a humanoid holds: whether
    /// she sees it, whether she hears it, and whether it is under water.
    /// `None` for one on the floor, in transit or swallowed.
    // C: part of `splash_lit` (apply.c)
    fn lantern_splashed(&self, obj: ItemId) -> Option<(bool, bool, bool)> {
        let ItemLocation::CarriedBy(who) = self.arena.items[obj].location else {
            return None;
        };
        if who == self.player_id {
            // Underwater is not set yet for a hero who is just entering water
            let afloat = self.levitation() || self.flying() || self.wwalking();
            let pool = self.level.get_tile(self.hero_coord()).is_pool();
            let dunk = pool && (!afloat || self.is_waterlevel());
            return Some((!self.blind(), !self.deaf(), dunk));
        }
        let ptr = self.mdat(who).filter(|d| humanoid(d))?;
        let at = self.arena.actors[who].coord;
        let near = crate::props::effects::dist2(at, self.hero_coord()) < 5 * 5;
        let afloat = is_flyer(ptr) || is_floater(ptr);
        let dunk = self.level.get_tile(at).is_pool() && (!afloat || self.is_waterlevel());
        Some((self.cansee(at), self.couldsee(at) && near, dunk))
    }

    /// C `catch_lit(obj)`: fire lights a lamp, a candle or a potion of oil.
    /// Whether it did.
    // C: apply.c catch_lit
    pub(crate) fn catch_lit(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let item = &self.arena.items[obj];
        if item.obj.lamplit || !self.ignitable(obj) {
            return false;
        }
        let Some(at) = self.get_obj_location(obj) else {
            return false;
        };
        let otyp = self.otyp(obj);
        let (magic, menorah) = (
            otyp == Some(K::MAGIC_LAMP),
            otyp == Some(K::CANDELABRUM_OF_INVOCATION),
        );
        let cursed = item.buc == Buc::Cursed;
        // no djinni inside, no candles attached, or out of fuel; a lantern
        // is ignitable but not by fire
        if ((magic || menorah) && item.enchantment == 0)
            || (!magic && item.obj.age == 0)
            || otyp == Some(K::BRASS_LANTERN)
            || (menorah && cursed)
        {
            return false;
        }
        // once lit, a cursed lamp is as good as another
        if (magic || otyp == Some(K::OIL_LAMP)) && cursed && self.rn2(2) == 0 {
            return false;
        }
        let carried = self.is_carried(obj);
        if carried || self.cansee(at) {
            let who = self.yname2_observe(obj);
            let line =
                Messages::catches_light(&who, self.is_plural(obj), self.blind(), self.locale);
            say(events, &line);
        }
        if otyp == Some(K::POT_OIL) {
            self.makeknown(K::POT_OIL);
        }
        if carried {
            self.burns_unpaid(obj, false, events);
        }
        self.begin_burn(obj, false, events);
        true
    }

    /// An unpaid light that begins to burn in the hero's hands in a shop: she
    /// pays for its use, and for the light itself. `cocktail`: she lit the
    /// potion herself.
    // C: part of `catch_lit` and `light_cocktail` (apply.c)
    pub(super) fn burns_unpaid(
        &mut self,
        obj: ItemId,
        cocktail: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.arena.items[obj].obj.unpaid || !self.costly_spot(self.hero_coord()) {
            return;
        }
        // if it catches while you have it, then it's your tough luck
        self.check_unpaid(obj, events);
        let line = match cocktail {
            true => Messages::potion_cost_too(self.locale).to_string(),
            false => {
                let one = self.arena.items[obj].quantity == 1;
                Messages::in_addition_to_cost(&self.yname_observe(obj), one, self.locale)
            }
        };
        say(events, &line); // the shopkeeper says it
        self.bill_dummy_object(obj, events);
    }

    /// C `ignite_items(objchn)`: fire lights the lamps, candles and potions
    /// of oil in someone's open inventory or on the floor.
    // C: trap.c ignite_items
    pub(crate) fn ignite_items(&mut self, chain: &[ItemId], events: &mut Vec<GameEvent>) {
        for &obj in chain {
            // not modelled: in_use, an object that is being used up (M7c)
            let lit = self.arena.items.get(obj).map(|item| item.obj.lamplit);
            if lit == Some(false) {
                self.catch_lit(obj, events);
            }
        }
    }

    /// C `snuff_light_source(x, y)`: darkness puts out one burning object on
    /// a square or carried by someone there. No artifact: the only way to
    /// snuff Sunsword is to unwield it.
    // C: light.c snuff_light_source
    #[allow(clippy::ptr_arg)] // the events of its callers' table
    pub(crate) fn snuff_light_source(&mut self, at: Coord, _events: &mut Vec<GameEvent>) {
        let burning = |(id, _): &(ItemId, _)| self.obj_is_burning(*id) && !self.artifact_light(*id);
        let here = |(id, _): &(ItemId, _)| self.get_obj_location(*id) == Some(at);
        // C's list has the newest light first; the engine keeps no list, and
        // the newest object stands for it
        let items = self.arena.items.iter().filter(burning).filter(here);
        let newest = items
            .max_by_key(|(_, item)| item.obj.o_id)
            .map(|(id, _)| id);
        if let Some(obj) = newest {
            self.end_burn(obj, self.otyp(obj) != Some(K::MAGIC_LAMP));
        }
    }
}
