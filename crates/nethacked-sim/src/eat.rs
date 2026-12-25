//! C eat.c: a meal is an occupation. `doeat` sets it up, `start_eating`
//! takes the first bite, `eatfood` each further one and `done_eating` ends
//! it. What each kind of food does is in the modules below.

use nethacked_arena::{CorpseSpecies, ItemId, ItemRecord};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::HungerState;
use nethacked_data::items::Material;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId};
use nethacked_i18n::{MealLine, Messages};
use nethacked_types::{Buc, ItemClass};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::mkobj::kinds::is_pudding;
use crate::world::{say, SimulationWorld};

mod corpse;
mod floor;
mod food;
mod hungry;
mod meal;
mod nonfood;
mod postfx;
mod refuse;
mod taboo;
mod tin;
mod tin_kit;
mod tin_open;
mod warn;

pub(crate) use floor::FloorFor;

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
}

impl SimulationWorld {
    /// C `doeat` for the carried item at `idx`, which `floorfood` would have
    /// given.
    // C: eat.c doeat
    pub(crate) fn doeat(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.too_strangled_to_eat(&mut events) {
            return events;
        }
        match self.invent().get(idx) {
            Some(&otmp) => self.eat_this(otmp, &mut events),
            None => say(&mut events, Messages::never_mind(self.locale)),
        }
        events
    }

    /// The first test of `doeat`, before `floorfood`.
    // C: part of eat.c doeat
    pub(crate) fn too_strangled_to_eat(&self, events: &mut Vec<GameEvent>) -> bool {
        let strangled = self.strangled();
        if strangled {
            say(events, MealLine::CantBreathe.text(self.locale));
        }
        strangled
    }

    /// The rest of `doeat` once `floorfood` gave `otmp`: what detected food
    /// warns of is asked first ([`Self::eat_warned`]).
    // C: part of eat.c doeat
    pub(crate) fn eat_this(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        if self.check_capacity(events) {
            return;
        }
        if self.hero.uedibility && self.edibility_prompts(otmp) {
            return;
        }
        self.eat_unwarned(otmp, events);
    }

    /// `doeat` past its warning.
    // C: part of eat.c doeat
    pub(crate) fn eat_unwarned(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        if self.cannot_be_eaten(otmp, events) {
            return;
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        if self.blasted_by_meal(otmp, events) || self.spat_out(otmp, events) {
            return;
        }
        if self.arena.items[otmp].class != ItemClass::Food {
            self.doeat_nonfood(otmp, events);
        } else if self.moveloop.victual.piece == Some(otmp) {
            self.back_to_meal(otmp, events);
        } else if self.otyp(otmp) == Some(K::TIN) {
            // tins must also check conduct separately in case they're discarded
            self.start_tin(otmp, events);
        } else {
            self.begin_meal(otmp, events);
        }
    }

    /// `doeat` of the food she left. Who was not able to choke doesn't
    /// suddenly become able to by being interrupted; who was may have lost
    /// the food that did it.
    // C: part of eat.c doeat
    fn back_to_meal(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let one_bite_left = {
            let v = &mut self.moveloop.victual;
            v.canchoke &= self.uhs == HungerState::Satiated;
            v.usedtime + 1 >= v.reqtime
        };
        let otmp = self.touchfood(otmp, events);
        self.moveloop.victual.piece = otmp;
        if otmp.is_none() {
            self.do_reset_eat(events);
        }
        say(events, Messages::resume_meal(one_bite_left, self.locale));
        if otmp.is_some() {
            self.start_eating(false, events);
        }
    }

    /// `doeat` of food she has not started: how long it takes (`reqtime`)
    /// and what a bite gives (`nmod`) go by what is left of it.
    // C: part of eat.c doeat
    fn begin_meal(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        // not modelled: livelog_printf of the first meal (M8)
        self.conducts.food += 1;
        let already_partly_eaten = self.arena.items[otmp].obj.oeaten != 0;
        let Some(otmp) = self.touchfood(otmp, events) else {
            return self.do_reset_eat(events);
        };
        let v = &mut self.moveloop.victual;
        (v.piece, v.usedtime) = (Some(otmp), 0);
        let begun = if self.is_corpse_or_glob(otmp) {
            self.eatcorpse(otmp, events)
        } else {
            self.first_taste(otmp, already_partly_eaten, events)
        };
        if self.ending.game.is_some() {
            return;
        }
        let dont_start = match begun {
            Begun::Start => false,
            Begun::PassedOut => true,
            Begun::Gone => return self.moveloop.victual = Victual::default(),
            Begun::Reset => return self.do_reset_eat(events),
        };
        self.measure_meal(otmp);
        if dont_start {
            self.set_own_weight(otmp);
        } else {
            self.start_eating(already_partly_eaten, events);
        }
    }

    /// `doeat`'s `reqtime`, `nmod` and `canchoke`.
    // C: part of eat.c doeat
    fn measure_meal(&mut self, otmp: ItemId) {
        let basenutrit = self.obj_nutrition(otmp);
        let oeaten = self.arena.items[otmp].obj.oeaten;
        let v = &mut self.moveloop.victual;
        v.reqtime = match basenutrit {
            0 => 0,
            base => rounddiv(v.reqtime * oeaten, base),
        };
        v.nmod = match (v.reqtime, oeaten) {
            (0, _) | (_, 0) => 0,
            (r, o) if o >= r => -((o / r) as i32),
            (r, o) => (r % o) as i32,
        };
        v.canchoke = self.uhs == HungerState::Satiated;
    }

    /// `doeat` of food that is no corpse: the conducts it breaks, then whether
    /// it is rotten; good food has its first line.
    // C: part of eat.c doeat
    fn first_taste(
        &mut self,
        otmp: ItemId,
        already_partly_eaten: bool,
        events: &mut Vec<GameEvent>,
    ) -> Begun {
        let otyp = self.otyp(otmp);
        // not modelled: livelog_printf of the first of each (M8)
        if self.material_of(otmp) == Some(Material::Flesh) {
            self.conducts.unvegan += 1;
            if otyp != Some(K::EGG) {
                self.violated_vegetarian(events);
            }
        } else if matches!(
            otyp,
            // eggs, milk, bees
            Some(K::PANCAKE | K::FORTUNE_COOKIE | K::CREAM_PIE)
                | Some(K::CANDY_BAR | K::LUMP_OF_ROYAL_JELLY)
        ) {
            self.conducts.unvegan += 1;
        }
        let delay = self.meal_delay(otmp);
        self.moveloop.victual.reqtime = delay;
        if self.is_rotten_food(otmp) {
            let out = self.rottenfood(otmp, events);
            if out {
                self.arena.items[otmp].erosion = 1; // C orotten
            }
            self.consume_oeaten(otmp, 1); // oeaten >>= 1
            return match out {
                true => Begun::PassedOut,
                false => Begun::Start,
            };
        }
        if already_partly_eaten {
            let food = self.doname_drawn(otmp);
            say(
                events,
                &Messages::begin_eating(delay == 1, &food, self.locale),
            );
        } else if !self.fprefx(otmp, events) {
            return Begun::Reset;
        }
        Begun::Start
    }

    /// `doeat`'s test of rot: cursed food, or old food one time in seven.
    // C: part of eat.c doeat
    fn is_rotten_food(&mut self, otmp: ItemId) -> bool {
        let otyp = self.otyp(otmp);
        if otyp == Some(K::FORTUNE_COOKIE) {
            return false;
        }
        let item = &self.arena.items[otmp];
        // C nonrotting_food
        let keeps = matches!(otyp, Some(K::LEMBAS_WAFER | K::CRAM_RATION));
        let fresh = if item.buc == Buc::Blessed { 50 } else { 30 };
        let old = self.scheduler.turn as i64 - item.obj.age > fresh;
        // C orotten, the other name of oeroded
        let rotten = item.erosion != 0;
        item.buc == Buc::Cursed || (!keeps && old && (rotten || self.rn2(7) == 0))
    }

    /// C `objects[otyp].oc_delay`.
    fn meal_delay(&self, otmp: ItemId) -> u32 {
        let def =
            crate::actions::equipment::resolve_item_def(&self.arena.items[otmp], &self.ruleset);
        def.map_or(1, |d| d.oc_delay)
    }

    /// C `otmp->otyp == CORPSE || otmp->globby`.
    pub(crate) fn is_corpse_or_glob(&self, otmp: ItemId) -> bool {
        let otyp = self.otyp(otmp);
        otyp == Some(K::CORPSE) || is_pudding(otyp)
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
}

/// What became of food she set about eating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Begun {
    /// She takes the first bite.
    Start,
    /// She passed out over it.
    PassedOut,
    /// It is used up.
    Gone,
    /// It is not eaten.
    Reset,
}

/// C `rounddiv` for positive values: `x / y`, rounded half up.
// C: hack.c rounddiv
fn rounddiv(x: u32, y: u32) -> u32 {
    x / y + u32::from(2 * (x % y) >= y)
}
