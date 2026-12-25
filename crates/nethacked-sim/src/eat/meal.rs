//! The meal under way (C eat.c): its first bite, the occupation, how it stops
//! and how it ends.

use nethacked_arena::{ItemId, ItemLocation, ItemRecord};
use nethacked_data::{ItemKindId as K, RaceId};
use nethacked_i18n::objnam::{self, Cxn};
use nethacked_i18n::Messages;
use nethacked_types::Locale;

use crate::events::GameEvent;
use crate::invent::INVLET_BASIC;
use crate::occupation::Occupation;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `touchfood`: one of a stack is split off, and untouched food gets
    /// its whole nutrition, `full`, as what is left of it. The piece goes back
    /// into the pack under a letter of its own, or to the floor when every
    /// letter is taken.
    // C: eat.c touchfood
    pub(super) fn touchfood(
        &mut self,
        otmp: ItemId,
        full: u32,
        events: &mut Vec<GameEvent>,
    ) -> ItemId {
        let stack = self.arena.items[otmp].quantity > 1;
        let piece = if stack { self.splitobj(otmp, 1) } else { otmp };
        if self.arena.items[piece].obj.oeaten == 0 {
            self.costly_alteration(piece, crate::shk::COST_BITE, events);
            self.arena.items[piece].obj.oeaten = full;
        }
        // food that was no stack would only leave its place and take it again
        if stack {
            self.freeinv(piece);
            if self.inv_cnt(false) >= INVLET_BASIC {
                self.sellobj_state(crate::shk::SELL_DONTSELL);
                self.dropy(piece, events);
                self.sellobj_state(crate::shk::SELL_NORMAL);
            } else {
                self.addinv_nomerge(piece, events);
            }
        }
        piece
    }

    /// C `recalc_wt`: the weight of what is left of the food. Food the
    /// catalogue does not know keeps the weight it has.
    // C: eat.c recalc_wt
    fn recalc_wt(&mut self) {
        let piece = self.moveloop.victual.piece;
        let piece = piece.filter(|p| self.arena.items.contains_key(*p));
        if let Some(piece) = piece.filter(|p| self.obj_nutrition(*p) > 0) {
            self.set_own_weight(piece);
        }
    }

    /// C `food_xname(food, the_pfx)`: `[the(] singular(food, xname) [)]`. A
    /// corpse is named by `corpse_xname`, one of the stack; any other food by
    /// `xname`, which observes it. A Ukrainian name takes no article.
    // C: eat.c food_xname
    pub(super) fn food_xname(&mut self, id: ItemId, the_pfx: bool) -> String {
        let is_corpse = self.otyp(id) == Some(K::CORPSE);
        let result = if is_corpse {
            let cxn = Cxn {
                singular: true,
                pfx_the: the_pfx,
                ..Cxn::default()
            };
            self.corpse_xname(id, "", cxn)
        } else {
            self.observe_for_name(id);
            let view = self.obj_view(id);
            objnam::singular(&view, &objnam::xname, self.locale)
        };
        match (the_pfx, self.locale) {
            (true, Locale::En) => nethacked_i18n::grammar::the(&result),
            _ => result,
        }
    }

    /// C `start_eating`: the first bite; the meal ends at once when it takes
    /// no more, else it becomes the occupation "eating".
    // C: eat.c start_eating
    pub(super) fn start_eating(&mut self, already_partly_eaten: bool, events: &mut Vec<GameEvent>) {
        let v = &mut self.moveloop.victual;
        (v.fullwarn, v.doreset, v.eating) = (false, false, true);
        self.bite(events);
        let v = &mut self.moveloop.victual;
        v.usedtime += 1;
        if v.usedtime >= v.reqtime {
            let message = v.reqtime > 1 || already_partly_eaten;
            self.done_eating(message, events);
        } else if let Some(piece) = self.moveloop.victual.piece {
            // C `eatfood`'s occupation text, start_eating (eat.c:2072)
            let food = self.food_xname(piece, true);
            self.moveloop.occupation = Some(Occupation::Eating(food));
        }
    }

    fn victual_item(&self) -> Option<&ItemRecord> {
        self.moveloop
            .victual
            .piece
            .and_then(|p| self.arena.items.get(p))
    }

    /// C `eatfood`, the occupation: the next bite or the meal's end; false
    /// once it is over.
    // C: eat.c eatfood
    pub(crate) fn eatfood(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let hero = ItemLocation::CarriedBy(self.player_id);
        let here = ItemLocation::Floor(self.hero_coord());
        let held = |it: &ItemRecord| it.location == hero || it.location == here;
        if !self.victual_item().is_some_and(held) {
            self.do_reset_eat(events);
            return false;
        }
        if !self.moveloop.victual.eating {
            return false;
        }
        let v = &mut self.moveloop.victual;
        v.usedtime += 1;
        if v.usedtime <= v.reqtime {
            self.bite(events);
            return true;
        }
        self.done_eating(true, events);
        false
    }

    /// C `bite`: a bite's nutrition, taken from the piece. Choking is not
    /// modelled.
    // C: eat.c bite
    fn bite(&mut self, events: &mut Vec<GameEvent>) {
        if self.moveloop.victual.doreset {
            self.do_reset_eat(events);
            return;
        }
        let v = &self.moveloop.victual;
        if v.nmod < 0 {
            let used = v.nmod.unsigned_abs();
            self.lesshungry(self.adj_victual_nutrition(), events);
            self.consume_oeaten(used);
        } else if v.nmod > 0 && v.usedtime % v.nmod as u32 != 0 {
            self.lesshungry(1, events);
            self.consume_oeaten(1);
        }
        self.recalc_wt();
    }

    /// C `adj_victual_nutrition`: elves get more from lembas, orcs less,
    /// dwarves more from cram (by race; polymorph is not modelled).
    // C: eat.c adj_victual_nutrition
    fn adj_victual_nutrition(&self) -> i32 {
        let mut nut = -self.moveloop.victual.nmod;
        let kind = self.victual_item().and_then(|it| self.otyp_of(it));
        match (kind, self.hero_race) {
            (Some(K::LEMBAS_WAFER), RaceId::Elf) => nut += (nut + 2) / 4,
            (Some(K::LEMBAS_WAFER), RaceId::Orc) => nut -= (nut + 2) / 4,
            (Some(K::CRAM_RATION), RaceId::Dwarf) => nut += (nut + 3) / 6,
            _ => {}
        }
        nut.max(1)
    }

    /// C `consume_oeaten` by `n`: a piece eaten to nothing keeps one point
    /// and the meal ends after this bite.
    // C: eat.c consume_oeaten
    fn consume_oeaten(&mut self, n: u32) {
        let v = &mut self.moveloop.victual;
        let Some(piece) = v.piece.and_then(|p| self.arena.items.get_mut(p)) else {
            return;
        };
        piece.obj.oeaten = piece.obj.oeaten.saturating_sub(n);
        if piece.obj.oeaten == 0 {
            (v.reqtime, piece.obj.oeaten) = (v.usedtime, 1);
        }
    }

    /// C `lesshungry` for a bite: past 1500 nutrition the hero is warned
    /// once and the meal ends "finally"; `newuhs` keeps the state the meal
    /// began in. Choking at 2000 and its "Continue eating?" question are
    /// not modelled.
    // C: eat.c lesshungry
    fn lesshungry(&mut self, num: i32, events: &mut Vec<GameEvent>) {
        self.player_nutrition += num;
        let v = &mut self.moveloop.victual;
        if (1500..2000).contains(&self.player_nutrition) && v.eating && !v.fullwarn {
            say(events, Messages::hard_time_getting_it_down(self.locale));
            (v.finally, v.fullwarn) = (true, true);
        }
        self.newuhs_of_meal();
    }

    /// C `reset_eat`: the next bite stops the meal.
    // C: eat.c reset_eat
    pub(crate) fn reset_eat(&mut self) {
        let v = &mut self.moveloop.victual;
        if v.eating && !v.doreset {
            v.doreset = true;
        }
    }

    /// C `do_reset_eat`: the meal stops where it is and can be resumed.
    // C: eat.c do_reset_eat
    fn do_reset_eat(&mut self, events: &mut Vec<GameEvent>) {
        let v = &mut self.moveloop.victual;
        if v.piece.is_some_and(|p| !self.arena.items.contains_key(p)) {
            v.piece = None;
        }
        (v.doreset, v.eating, v.fullwarn) = (false, false, false);
        self.recalc_wt();
        self.stop_occupation(events);
    }

    /// C `maybe_finished_meal(TRUE)` for `stop_occupation`: a meal past its
    /// last bite is finished rather than stopped.
    // C: eat.c maybe_finished_meal
    pub(crate) fn maybe_finished_meal(
        &mut self,
        occ: &Occupation,
        ev: &mut Vec<GameEvent>,
    ) -> bool {
        let v = &self.moveloop.victual;
        if !matches!(occ, Occupation::Eating(_)) || v.usedtime < v.reqtime {
            return false;
        }
        self.eatfood(ev);
        true
    }

    /// C `done_eating`: the meal's hunger line (`newuhs(FALSE)` against the
    /// state it began in), the last line, the food's effects, and the food
    /// is used up.
    // C: eat.c done_eating
    fn done_eating(&mut self, message: bool, events: &mut Vec<GameEvent>) {
        let piece = self.moveloop.victual.piece;
        if let Some(piece) = piece.and_then(|p| self.arena.items.get_mut(p)) {
            piece.obj.in_use = true;
        }
        self.moveloop.occupation = None;
        self.newuhs(false, events);
        let v = std::mem::take(&mut self.moveloop.victual);
        let Some((id, item)) = v
            .piece
            .and_then(|p| Some((p, self.arena.items.get(p)?.clone())))
        else {
            return;
        };
        if message && v.finally {
            say(events, Messages::finally_finished(self.locale));
        } else if message {
            // C food_xname(piece, TRUE) (eat.c:559)
            let food = self.food_xname(id, true);
            say(events, &Messages::finish_eating(&food, self.locale));
        }
        self.corpse_postfx(&item, events);
        self.fpostfx(&item, events);
        self.useup(id);
    }
}
