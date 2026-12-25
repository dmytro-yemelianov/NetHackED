//! C eat.c: a meal is an occupation. `doeat` sets it up, `start_eating`
//! takes the first bite, `eatfood` each further one and `done_eating` ends
//! it; `fprefx` gives the food's first line. A corpse's own effects are the
//! old Rust law (C `eatcorpse`, `cprefx` and `cpostfx` are not ported,
//! except the wraith's level).

use nethacked_arena::{CorpseSpecies, ItemId, ItemRecord};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, Prop};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod meal;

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
    pub(super) fn corpse_postfx(&mut self, item: &ItemRecord, events: &mut Vec<GameEvent>) {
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
