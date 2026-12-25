//! The hero's melee (C `uhitm.c`).

use nethacked_arena::ActorId;
use nethacked_core::combat::{
    ordinary_hero_attribute_hit_bonus, ordinary_hero_strength_damage_bonus,
};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

mod bare_hands;
mod blow_msg;
mod checks;
mod cleave;
mod damageum;
mod form_body;
mod forms;
mod gulp_effects;
mod gulpum;
mod hitmon;
mod hitum;
mod hmon;
mod joust;
mod lance;
mod mimic;
mod misc_obj;
mod potion;
mod roll;
mod shade;
mod silver;
mod splash;
mod steal;
mod survived;
mod weapon_hit;

pub(crate) use checks::Shown;
pub(crate) use hitmon::Hmon;
pub(crate) use hmon::Blow;

/// C `struct _hitmon_data`: the fields of a hit the engine has.
#[derive(Debug, Clone)]
pub(crate) struct HitData {
    pub(crate) dmg: i32,
    pub(crate) thrown: Hmon,
    /// C `gt.twohits` of a melee hit: 1 and 2 of two hits, 0 of a single one.
    pub(crate) twohits: u8,
    /// C `dieroll`: the d20 that has already scored a hit.
    pub(crate) dieroll: i32,
    pub(crate) use_weapon_skill: bool,
    pub(crate) train_weapon_skill: bool,
    pub(crate) get_dmg_bonus: bool,
    /// C `hittxt`: the blow said its own line.
    pub(crate) hittxt: bool,
    /// C `barehand_silver_rings`: 0 or 1, both hands are the same as one.
    pub(crate) barehand_silver_rings: bool,
    pub(crate) silvermsg: bool,
    pub(crate) silverobj: bool,
    /// C `dryit`: the wet towel loses some of its wetness.
    pub(crate) dryit: bool,
    pub(crate) lightobj: bool,
    pub(crate) ispoisoned: bool,
    pub(crate) unpoisonmsg: bool,
    pub(crate) needpoismsg: bool,
    pub(crate) poiskilled: bool,
    pub(crate) destroyed: bool,
    /// C `jousting`: 1 a joust, -1 the lance breaks.
    pub(crate) jousting: i32,
    /// C `already_killed`: the blow has seen to the death itself.
    pub(crate) already_killed: bool,
    /// C `offmap`: the blow has knocked its target off the level.
    pub(crate) offmap: bool,
    /// C `doreturn` and `retval`: the hit ends here, whether `mon` lives.
    pub(crate) doreturn: Option<bool>,
    pub(crate) saved_oname: String,
}

impl HitData {
    pub(crate) fn new(blow: Blow<'_>) -> Self {
        let thrown = blow.thrown;
        HitData {
            dmg: 0,
            thrown,
            twohits: if thrown == Hmon::Melee {
                blow.twohits
            } else {
                0
            },
            dieroll: blow.dieroll,
            use_weapon_skill: false,
            train_weapon_skill: false,
            get_dmg_bonus: true,
            hittxt: false,
            barehand_silver_rings: false,
            silvermsg: false,
            silverobj: false,
            dryit: false,
            lightobj: false,
            ispoisoned: false,
            unpoisonmsg: false,
            needpoismsg: false,
            poiskilled: false,
            destroyed: false,
            jousting: 0,
            already_killed: false,
            offmap: false,
            doreturn: None,
            saved_oname: String::new(),
        }
    }
}

impl SimulationWorld {
    /// The end of `do_attack`: her blows at `mon`, or those of her form.
    /// `bloodthirsty`: Stormbringer overrode confirmation.
    // C: uhitm.c do_attack
    pub(crate) fn hero_attacks(
        &mut self,
        mon: ActorId,
        bloodthirsty: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.hero.upolyd() {
            self.hmonas(mon, bloodthirsty, events);
        } else {
            let uattk = self.hero_first_attack();
            self.hitum(mon, &uattk, bloodthirsty, events);
        }
    }

    /// C `abon()`: the to-hit bonus of her Str and Dex, or of her form's
    /// level.
    // C: weapon.c abon
    pub(crate) fn hero_attribute_hit_bonus(&self, level: u32) -> i32 {
        if self.hero.upolyd() {
            return self
                .youmonst_data()
                .map_or(0, |d| self.adj_lev(d) as i32 - 3);
        }
        ordinary_hero_attribute_hit_bonus(self.acurr(Attr::Str), self.acurr(Attr::Dex), level)
    }

    /// C `dbon()`, which returns zero while polymorphed.
    pub(crate) fn hero_strength_damage_bonus(&self) -> i32 {
        if self.hero.upolyd() {
            return 0;
        }
        ordinary_hero_strength_damage_bonus(self.acurr(Attr::Str))
    }
}
