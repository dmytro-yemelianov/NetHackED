//! Potions (C potion.c but `peffects`): those that hit, are breathed and are
//! dipped into, and the timeouts they set.

mod breathe;
mod dip;
mod drink;
mod effects;
mod hit;
mod hit_mon;
mod mix;
mod oil;
mod water;

use nethacked_arena::ActorId;
use nethacked_data::{mondata, MonsterDef, Prop};
use nethacked_i18n::PotionLine;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `enum potion_throw` (hack.h): who throws the potion that hits. The
/// hero's fault up to [`POTHIT_HERO_THROW`].
pub(crate) const POTHIT_HERO_BASH: i32 = 0;
pub(crate) const POTHIT_HERO_THROW: i32 = 1;
pub(crate) const POTHIT_MONST_THROW: i32 = 2;
pub(crate) const POTHIT_OTHER_THROW: i32 = 3;

/// C `bottlenames[]`.
const BOTTLENAMES: [&str; 7] = [
    "bottle", "phial", "flagon", "carafe", "flask", "jar", "vial",
];
/// C `hbottlenames[]`, of a hallucinating hero.
const HBOTTLENAMES: [&str; 24] = [
    "jug",
    "pitcher",
    "barrel",
    "tin",
    "bag",
    "box",
    "glass",
    "beaker",
    "tumbler",
    "vase",
    "flowerpot",
    "pan",
    "thingy",
    "mug",
    "teacup",
    "teapot",
    "keg",
    "bucket",
    "thermos",
    "amphora",
    "wineskin",
    "parcel",
    "bowl",
    "ampoule",
];

/// C `hates_blessings(ptr)`: undead or a demon.
// C: mondata.c hates_blessings
pub(crate) fn hates_blessings(ptr: &MonsterDef) -> bool {
    mondata::is_undead(ptr) || mondata::is_demon(ptr)
}

impl SimulationWorld {
    /// C `bottlename()`: the word for a potion's bottle, drawn each time.
    // C: potion.c bottlename
    pub(crate) fn bottlename(&mut self) -> &'static str {
        let names: &[&'static str] = if self.hallucination() {
            &HBOTTLENAMES
        } else {
            &BOTTLENAMES
        };
        names[self.rn2(names.len() as u32) as usize]
    }

    /// C `mon_hates_blessings(mon)`: `mon` is of such a kind, or a vampire in
    /// another shape.
    // C: mondata.c mon_hates_blessings
    pub(crate) fn mon_hates_blessings(&self, mon: ActorId) -> bool {
        self.is_vampshifter(mon) || self.mdat(mon).is_some_and(hates_blessings)
    }

    /// C `make_deaf(xtime, talk)`: the timeout of deafness.
    // C: potion.c make_deaf
    pub(crate) fn make_deaf(&mut self, xtime: i64, talk: bool, events: &mut Vec<GameEvent>) {
        let old = self.uprop(Prop::Deaf).intrinsic != 0;
        let talk = talk && !self.unaware();
        self.set_itimeout(Prop::Deaf, xtime);
        if (xtime != 0) != old && talk {
            let line = if old && !self.deaf() {
                PotionLine::HearAgain
            } else {
                PotionLine::HearNothing
            };
            say(events, line.text(self.locale));
        }
    }

    /// C `make_vomiting(xtime, talk)`: the timeout of nausea.
    // C: potion.c make_vomiting
    pub(crate) fn make_vomiting(&mut self, xtime: i64, talk: bool, events: &mut Vec<GameEvent>) {
        let old = self.uprop(Prop::Vomiting).intrinsic != 0;
        let talk = talk && !self.unaware();
        self.set_itimeout(Prop::Vomiting, xtime);
        if xtime == 0 && old && talk {
            say(events, PotionLine::LessNauseated.text(self.locale));
        }
    }
}
