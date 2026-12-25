//! The meal under way (C eat.c): its first bite, the occupation, how it stops
//! and how it ends.

use nethacked_arena::{ItemId, ItemLocation, ItemRecord};
use nethacked_data::mondata::{acidic, flesh_petrifies, is_dwarf, is_elf, is_orc};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RaceId};
use nethacked_i18n::objnam::{self, Cxn};
use nethacked_i18n::Messages;
use nethacked_types::Locale;

use crate::events::GameEvent;
use crate::invent::INVLET_BASIC;
use crate::object_timers::ObjectTimerTarget;
use crate::occupation::Occupation;
use crate::world::{say, SimulationWorld};

use super::Victual;

impl SimulationWorld {
    /// C `touchfood`: one of a stack is split off, and untouched food gets
    /// its whole nutrition as what is left of it. A carried piece goes back
    /// into the pack under a letter of its own, or to the floor when every
    /// letter is taken; that might destroy it: none.
    // C: eat.c touchfood
    pub(super) fn touchfood(
        &mut self,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        let carried = self.is_carried(otmp);
        let quan = self.arena.items[otmp].quantity;
        let mut piece = otmp;
        if quan > 1 {
            match carried {
                true => piece = self.splitobj(otmp, 1),
                false => _ = self.splitobj(otmp, quan - 1),
            }
        }
        if self.arena.items[piece].obj.oeaten == 0 {
            self.costly_alteration(piece, crate::shk::COST_BITE, events);
            self.arena.items[piece].obj.oeaten = self.obj_nutrition(piece);
        }
        // food that was no stack would only leave its place and take it again
        if carried && quan > 1 {
            self.freeinv(piece, events);
            if self.inv_cnt(false) >= INVLET_BASIC {
                self.sellobj_state(crate::shk::SELL_DONTSELL);
                self.dropy(piece, events);
                self.sellobj_state(crate::shk::SELL_NORMAL);
            } else {
                self.addinv_nomerge(piece, events);
            }
        }
        self.arena.items.contains_key(piece).then_some(piece)
    }

    /// C `recalc_wt`: the weight of what is left of the food. Food the
    /// catalogue does not know keeps the weight it has.
    // C: eat.c recalc_wt
    fn recalc_wt(&mut self) {
        if let Some(piece) = self.meal_piece().filter(|p| self.obj_nutrition(*p) > 0) {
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
        let flesh = v.piece.filter(|p| self.is_corpse_or_glob(*p));
        if let Some(pm) = flesh.and_then(|p| self.corpsenm(p)) {
            self.cprefx(pm, events);
            let v = &self.moveloop.victual;
            if v.piece.is_none() || !v.eating || self.ending.game.is_some() {
                return; // rider revived, or hero died and was lifesaved
            }
        }
        let had_message = self.has_nomovemsg();
        let choked = self.bite(events);
        if self.ending.game.is_some() {
            return;
        }
        let v = &mut self.moveloop.victual;
        v.usedtime += 1;
        let done = v.usedtime >= v.reqtime;
        if choked {
            // survived choking, finish off food that's nearly done; need this
            // to handle cockatrice eggs, fortune cookies, etc
            if done {
                // done_eating() must not issue the message of vomit()
                let kept = (self.moveloop.nomovemsg, self.moveloop.can_move_again);
                if !had_message {
                    self.forget_nomovemsg();
                }
                self.done_eating(false, events);
                if !had_message {
                    (self.moveloop.nomovemsg, self.moveloop.can_move_again) = kept;
                }
            }
        } else if done {
            // print "finish eating" message if they just resumed
            let message = v.reqtime > 1 || already_partly_eaten;
            self.done_eating(message, events);
        } else if let Some(piece) = self.moveloop.victual.piece {
            let food = self.food_xname(piece, true);
            self.moveloop.occupation = Some(Occupation::Eating(food));
        }
    }

    /// Whether C's `gn.nomovemsg` is set.
    fn has_nomovemsg(&self) -> bool {
        self.moveloop.nomovemsg.is_some() || self.moveloop.can_move_again
    }

    /// C `svc.context.victual.piece`, null while the food is on a level she has
    /// left: its handle then stands for C's `victual.o_id`.
    // C: part of save.c saveobjchn
    pub(super) fn meal_piece(&self) -> Option<ItemId> {
        let piece = self.moveloop.victual.piece;
        piece.filter(|p| self.arena.items.contains_key(*p))
    }

    fn victual_item(&self) -> Option<&ItemRecord> {
        self.meal_piece().map(|p| &self.arena.items[p])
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
            return !self.bite(events);
        }
        self.done_eating(true, events);
        false
    }

    /// C `bite`: a bite's nutrition, taken from the piece; true: she choked
    /// and survived.
    // C: eat.c bite
    fn bite(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let v = &self.moveloop.victual;
        if v.canchoke && self.player_nutrition >= 2000 {
            self.choke(v.piece, events);
            return true;
        }
        if v.doreset {
            self.do_reset_eat(events);
            return false;
        }
        let amt = match v.nmod {
            n if n < 0 => Some((self.adj_victual_nutrition(), n)),
            n if n > 0 && v.usedtime % n as u32 != 0 => Some((1, -1)),
            _ => None,
        };
        if let Some((nutrition, eaten)) = amt {
            self.moveloop.force_save_hs = true;
            self.lesshungry(nutrition, events);
            if let Some(piece) = self.moveloop.victual.piece {
                self.consume_oeaten(piece, eaten);
            }
            self.moveloop.force_save_hs = false;
        }
        self.recalc_wt();
        false
    }

    /// C `adj_victual_nutrition`: elves get more from lembas, orcs less,
    /// dwarves more from cram.
    // C: eat.c adj_victual_nutrition
    fn adj_victual_nutrition(&self) -> i32 {
        let mut nut = -self.moveloop.victual.nmod;
        let kind = self.victual_item().and_then(|it| self.otyp_of(it));
        match kind {
            Some(K::LEMBAS_WAFER) if self.eats_as(RaceId::Elf, is_elf) => nut += (nut + 2) / 4,
            Some(K::LEMBAS_WAFER) if self.eats_as(RaceId::Orc, is_orc) => nut -= (nut + 2) / 4,
            Some(K::CRAM_RATION) if self.eats_as(RaceId::Dwarf, is_dwarf) => nut += (nut + 3) / 6,
            _ => {}
        }
        nut.max(1)
    }

    /// C `maybe_polyd(is_race(youmonst.data), Race_if(race))`.
    // C: you.h maybe_polyd
    pub(super) fn eats_as(&self, race: RaceId, is_race: fn(&MonsterDef) -> bool) -> bool {
        match self.hero.upolyd() {
            true => self.youmonst_data().is_some_and(is_race),
            false => self.hero_race == race,
        }
    }

    /// C `consume_oeaten(obj, amt)`: `amt` halvings of what is left, or a
    /// negative `amt` less of it. Food eaten to nothing keeps one point, and
    /// the meal of it ends after this bite.
    // C: eat.c consume_oeaten
    pub(super) fn consume_oeaten(&mut self, obj: ItemId, amt: i32) {
        if self.obj_nutrition(obj) == 0 {
            return;
        }
        let v = &mut self.moveloop.victual;
        let left = &mut self.arena.items[obj].obj.oeaten;
        *left = match amt {
            1.. => *left >> amt,
            _ => left.saturating_sub(amt.unsigned_abs()),
        };
        if *left == 0 {
            *left = 1;
            if v.piece == Some(obj) {
                v.reqtime = v.usedtime;
            }
        }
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
    /// `canchoke` stays: who continues must know whether she could choke.
    // C: eat.c do_reset_eat
    pub(super) fn do_reset_eat(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(piece) = self.meal_piece() {
            self.moveloop.victual.piece = self.touchfood(piece, events);
            self.recalc_wt();
        }
        let v = &mut self.moveloop.victual;
        (v.doreset, v.eating, v.fullwarn) = (false, false, false);
        self.stop_occupation(events);
        self.newuhs(false, events);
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

    /// C `gn.nomovemsg = 0`: who still cannot move then comes round with
    /// `unmul`'s own "You can move again.".
    // C: part of hack.c unmul
    fn forget_nomovemsg(&mut self) {
        self.moveloop.nomovemsg = None;
        self.moveloop.can_move_again = self.hero.afflictions.transient.helpless > 0;
    }

    /// C `done_eating`: the meal's hunger line (`newuhs(FALSE)` against the
    /// state it began in), the last line, the food's effects, and the food
    /// is used up.
    // C: eat.c done_eating
    fn done_eating(&mut self, message: bool, events: &mut Vec<GameEvent>) {
        self.moveloop.occupation = None;
        self.newuhs(false, events);
        let Some(piece) = self.meal_piece() else {
            self.moveloop.victual = Victual::default();
            return;
        };
        self.arena.items[piece].obj.in_use = true;
        if self.has_nomovemsg() {
            let line = self.wake_text();
            if message && !line.is_empty() {
                say(events, &line);
            }
            self.forget_nomovemsg();
        } else if message {
            let food = self.food_xname(piece, true);
            let fire = self.youmonst_data().and_then(|d| d.id) == Some(M::FIRE_ELEMENTAL);
            let line = match fire {
                true => Messages::finish_consuming(&food, self.locale),
                false => Messages::finish_eating(&food, self.locale),
            };
            say(events, &line);
        }
        match self
            .corpsenm(piece)
            .filter(|_| self.is_corpse_or_glob(piece))
        {
            Some(pm) => self.cpostfx(pm, events),
            None => self.fpostfx(piece, events),
        }
        if self.ending.game.is_some() {
            return;
        }
        if self.arena.items.contains_key(piece) {
            self.use_up_one(piece, events);
        }
        self.moveloop.victual = Victual::default();
    }

    /// The words of C's `gn.nomovemsg`.
    fn wake_text(&self) -> String {
        match (self.mimic_line(), self.moveloop.nomovemsg) {
            (Some(line), _) => line,
            (_, Some(msg)) => msg.text(self.locale).to_string(),
            _ => Messages::can_move_again(self.locale).to_string(),
        }
    }

    /// C `food_disappears(obj)`: food that decays in the middle of a meal is
    /// no longer the meal's.
    // C: eat.c food_disappears
    pub(crate) fn food_disappears(&mut self, obj: ItemId) {
        if self.moveloop.victual.piece == Some(obj) {
            self.moveloop.victual = Victual::default();
        }
        self.cancel_object_timers(ObjectTimerTarget::Active(obj));
    }

    /// C `eating_glob(glob)`: she is at a meal of `glob`.
    // C: eat.c eating_glob
    pub(crate) fn eating_glob(&self, glob: ItemId) -> bool {
        let eating = matches!(self.moveloop.occupation, Some(Occupation::Eating(_)));
        eating && self.moveloop.victual.piece == Some(glob)
    }

    /// C `eating_dangerous_corpse(res)`: the meal under way is what `res`
    /// protects her from.
    // C: eat.c eating_dangerous_corpse
    pub(crate) fn eating_dangerous_corpse(&self, res: Prop) -> bool {
        let Some(food) = self.meal_piece().filter(|p| self.eating_glob(*p)) else {
            return false;
        };
        let here = ItemLocation::Floor(self.hero_coord());
        let near = self.is_carried(food) || self.arena.items[food].location == here;
        let corpse = self.otyp(food) == Some(K::CORPSE) && near;
        let Some(mnum) = self.corpsenm(food).filter(|_| corpse) else {
            return false;
        };
        let def = &self.ruleset.monsters[mnum];
        (res == Prop::AcidRes && acidic(def)) || (res == Prop::StoneRes && flesh_petrifies(def))
    }
}
