//! C eat.c: a meal is an occupation. `doeat` sets it up, `start_eating`
//! takes the first bite, `eatfood` each further one and `done_eating` ends
//! it; `fprefx` gives the food's first line. A corpse's own effects are the
//! old Rust law (C `eatcorpse`, `cprefx` and `cpostfx` are not ported,
//! except the wraith's level).

use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation, ItemRecord};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, Prop, RaceId};
use nethacked_i18n::objnam::{self, Cxn};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass, Locale};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::invent::INVLET_BASIC;
use crate::occupation::Occupation;
use crate::world::{say, SimulationWorld};

/// C `svc.context.victual`: the meal under way or left off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Victual {
    /// C `piece`: the food.
    pub piece: Option<ItemId>,
    /// C `reqtime`: the bites the meal takes.
    pub reqtime: u32,
    /// C `usedtime`: the bites taken.
    pub usedtime: u32,
    /// C `nmod`: below 0, minus a bite's nutrition; above 0, a bite gives
    /// one point unless `usedtime % nmod` is 0.
    pub nmod: i32,
    /// C `eating`.
    pub eating: bool,
    /// C `canchoke`: she was satiated when she began.
    pub canchoke: bool,
    /// C `doreset`: the next bite stops the meal.
    pub doreset: bool,
    /// C `fullwarn`.
    pub fullwarn: bool,
    /// C `gn.nomovemsg` from `lesshungry`: "You're finally finished."
    pub finally: bool,
}

impl SimulationWorld {
    /// C `doeat` for the carried item at `idx`: refused, resumed, or a new
    /// meal set up and its first bite taken.
    // C: eat.c doeat
    pub(crate) fn doeat(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        let found = carried
            .get(idx)
            .and_then(|&id| Some((id, self.arena.items.get(id)?)));
        let Some((id, item)) = found.map(|(id, it)| (id, it.clone())) else {
            say(&mut events, "You have nothing to eat in that slot.");
            return events;
        };
        if item.class != ItemClass::Food {
            say(&mut events, Messages::cannot_eat_that(self.locale));
            return events;
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        if self.moveloop.victual.piece == Some(id) {
            let v = &self.moveloop.victual;
            let last_bite = v.usedtime + 1 >= v.reqtime;
            say(&mut events, Messages::resume_meal(last_bite, self.locale));
            self.start_eating(false, &mut events);
        } else {
            self.begin_meal(id, &item, &mut events);
        }
        events
    }

    /// C `doeat` for food it has not started: the food's first lines, then
    /// C's bite count `reqtime` (`rounddiv`) and bite size `nmod`.
    // C: eat.c doeat
    fn begin_meal(&mut self, id: ItemId, item: &ItemRecord, events: &mut Vec<GameEvent>) {
        let (delay, base) = self.food_delay_and_nutrition(item);
        let already_partly_eaten = item.obj.oeaten != 0;
        let id = self.touchfood(id, base, events);
        self.corpse_prefix(id, item, events);
        // not modelled: rottenfood (M7)
        if self.is_corpse(item) {
            // C eatcorpse has its own lines
        } else if already_partly_eaten {
            let food = self.doname_drawn(id);
            say(
                events,
                &Messages::begin_eating(delay == 1, &food, self.locale),
            );
        } else {
            self.fprefx(item, events);
        }
        let oeaten = self.arena.items[id].obj.oeaten;
        let reqtime = if base == 0 {
            0
        } else {
            rounddiv(delay * oeaten, base)
        };
        let nmod = match (reqtime, oeaten) {
            (0, _) | (_, 0) => 0,
            (r, o) if o >= r => -((o / r) as i32),
            (r, o) => (r % o) as i32,
        };
        self.moveloop.victual = Victual {
            piece: Some(id),
            reqtime,
            nmod,
            ..Victual::default()
        };
        self.start_eating(already_partly_eaten, events);
    }

    /// C `touchfood`: one of a stack is split off, and untouched food gets
    /// its whole nutrition, `full`, as what is left of it. The piece goes back
    /// into the pack under a letter of its own, or to the floor when every
    /// letter is taken.
    // C: eat.c touchfood
    fn touchfood(&mut self, otmp: ItemId, full: u32, events: &mut Vec<GameEvent>) -> ItemId {
        let stack = self.arena.items[otmp].quantity > 1;
        let piece = if stack { self.splitobj(otmp, 1) } else { otmp };
        if self.arena.items[piece].obj.oeaten == 0 {
            self.costly_alteration(piece, crate::shk::COST_BITE, events);
            self.arena.items[piece].obj.oeaten = full;
        }
        // food that was no stack would only leave its place and take it again
        if stack {
            self.freeinv(piece, events);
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

    /// C `oc_delay` and `obj_nutrition`; for a corpse `3 + (cwt >> 6)` and
    /// the species' `cnutrit`. Food Rust has no catalogue entry for keeps
    /// the old nutrition and eats in one bite.
    fn food_delay_and_nutrition(&self, item: &ItemRecord) -> (u32, u32) {
        if let Some(m) = self.corpse_def(item) {
            return (3 + (m.body_weight >> 6), m.corpse_nutrition);
        }
        match self.ruleset.item(&item.name) {
            Some(def) if def.nutrition > 0 => (def.oc_delay, def.nutrition),
            _ => (1, 400),
        }
    }

    /// The species of a corpse: its C name, else its display name.
    pub(crate) fn corpse_def(&self, item: &ItemRecord) -> Option<&MonsterDef> {
        match &item.corpse_species {
            Some(CorpseSpecies::Vanilla(c)) => self
                .ruleset
                .monster_by_id(MonsterSpeciesId::from_c_name(c)?),
            Some(CorpseSpecies::Custom(name)) => self.ruleset.monster(name),
            _ => self.ruleset.monster(item.name.strip_suffix(" corpse")?),
        }
    }

    /// C `food_xname(food, the_pfx)`: `[the(] singular(food, xname) [)]`. A
    /// corpse is named by `corpse_xname`, one of the stack; any other food by
    /// `xname`, which observes it. A Ukrainian name takes no article.
    // C: eat.c food_xname
    fn food_xname(&mut self, id: ItemId, the_pfx: bool) -> String {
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
    fn start_eating(&mut self, already_partly_eaten: bool, events: &mut Vec<GameEvent>) {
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

    /// C `fprefx`: the food's first line. Not modelled: eggs, tripe and garlic, which
    /// make_vomiting (M7b), the fruit and the race lines of lembas (M7b).
    // C: eat.c fprefx
    fn fprefx(&mut self, item: &ItemRecord, events: &mut Vec<GameEvent>) {
        let hallu = self.hero.afflictions.transient.hallucinating > 0;
        let cursed = item.buc == Buc::Cursed;
        let sleep_res = self.sleep_resistance();
        let line = match self.otyp_of(item) {
            Some(K::FOOD_RATION) => {
                let line = Messages::food_ration_line(self.player_nutrition, hallu, self.locale);
                line.map(str::to_string)
            }
            Some(K::EGG | K::TRIPE_RATION | K::SLIME_MOLD) => None,
            Some(K::APPLE) if cursed && !sleep_res => None,
            Some(K::APPLE | K::PEAR) => {
                let roll = if hallu { Some(self.rnd(100)) } else { None };
                Some(Messages::core_dumped(roll, self.locale))
            }
            kind => {
                let bland = matches!(kind, Some(K::CRAM_RATION | K::K_RATION | K::C_RATION));
                Some(Messages::food_is(
                    &item.name,
                    cursed,
                    bland,
                    hallu,
                    self.locale,
                ))
            }
        };
        if let Some(line) = line {
            say(events, &line);
        }
    }

    /// C `otmp->otyp == CORPSE`; a record that carries a species or race is one too.
    fn is_corpse(&self, item: &ItemRecord) -> bool {
        item.is_corpse() || self.otyp_of(item) == Some(K::CORPSE)
    }

    /// C `corpsenm == PM_WRAITH` of a corpse (eat.c cpostfx).
    fn is_wraith_corpse(&self, item: &ItemRecord) -> bool {
        self.is_corpse(item)
            && self.corpse_def(item).and_then(|m| m.id) == Some(MonsterSpeciesId::WRAITH)
    }

    /// The old Rust test for meat: the catalogue's material, else a corpse.
    fn is_meat(&self, item: &ItemRecord) -> bool {
        let def = self.ruleset.item(&item.name);
        def.map_or(self.is_corpse(item), |i| i.is_meat())
    }

    /// The meat conducts and a corpse's first lines (the old Rust law).
    fn corpse_prefix(&mut self, id: ItemId, item: &ItemRecord, events: &mut Vec<GameEvent>) {
        if !self.is_meat(item) {
            return;
        }
        nethacked_core::conducts::record_eat_meat(&mut self.conducts);
        let lay = self.iced_corpse_turns(id);
        let race = item.corpse_race.as_deref().unwrap_or("unknown");
        if nethacked_core::nutrition::is_cannibalism(race, "human") {
            say(events, "You cannibal! You feel deeply ashamed.");
        }
        if nethacked_core::nutrition::is_corpse_tainted(lay, item.rot_threshold) {
            say(events, "Ugh, this corpse is tainted!");
        }
        if self.corpse_def(item).and_then(|m| m.id) == Some(MonsterSpeciesId::LIZARD) {
            self.make_stoned(0, None, 0, None, events);
            say(events, "You eat the lizard corpse. You feel limber!");
        }
    }

    /// A corpse's effects at the end of the meal (the old Rust law), and C
    /// `cpostfx`'s level for a wraith.
    // not modelled: the rest of cpostfx: `polyself` of a mimic or a chameleon,
    // `self_invis_message` of a stalker, `uasmon_maxStr` of a giant's
    // strength (M7b)
    // C: eat.c cpostfx (PM_WRAITH)
    fn corpse_postfx(&mut self, item: &ItemRecord, events: &mut Vec<GameEvent>) {
        if !self.is_meat(item) {
            return;
        }
        let monster = item.name.replace(" corpse", "");
        if let Some(intrinsic) = nethacked_core::nutrition::intrinsic_from_corpse(&monster) {
            // C eat.c givit sets H<prop> |= FROMOUTSIDE.
            if let Some(prop) = crate::props::prop_named(&intrinsic) {
                self.set_intrinsic(prop, FROMOUTSIDE);
            }
            say(events, &format!("You gained {intrinsic}!"));
        }
        let name = &item.name;
        let warm = ["ant", "kobold", "orc"].iter().any(|k| name.contains(k));
        if !name.contains("lizard") && warm {
            self.set_intrinsic(Prop::PoisonRes, FROMOUTSIDE);
            say(
                events,
                "You feel a healthy warmth suffuse your body! You gained Poison Resistance!",
            );
        }
        if self.is_wraith_corpse(item) {
            self.pluslvl(false, events);
        }
    }
}

/// C `rounddiv` for positive values: `x / y`, rounded half up.
// C: hack.c rounddiv
fn rounddiv(x: u32, y: u32) -> u32 {
    x / y + u32::from(2 * (x % y) >= y)
}
