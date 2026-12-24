//! What a golem hero's form does with an element, and with what would turn
//! her to stone (C polyself.c `ugolemeffects`, mondata.c `poly_when_stoned`).

use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `AD_FIRE`, `AD_COLD` and `AD_ELEC` (monattk.h).
pub(crate) const AD_FIRE: i32 = 2;
pub(crate) const AD_COLD: i32 = 3;
pub(crate) const AD_ELEC: i32 = 6;

impl SimulationWorld {
    /// C `ugolemeffects(damtype, dam)`: electricity heals a flesh golem,
    /// about 1 point per die, and fire an iron golem.
    // C: polyself.c ugolemeffects
    pub(crate) fn ugolemeffects(&mut self, damtype: i32, dam: i32, events: &mut Vec<GameEvent>) {
        let form = self.youmonst_data().and_then(|d| d.id);
        let heal = match (form, damtype) {
            (Some(M::FLESH_GOLEM), AD_ELEC) => (dam + 5) / 6,
            (Some(M::IRON_GOLEM), AD_FIRE) => dam,
            _ => 0,
        };
        let you = &mut self.arena.actors[self.player_id];
        if heal == 0 || you.hp >= you.max_hp {
            return;
        }
        you.hp = you.hp.saturating_add_signed(heal).min(you.max_hp);
        self.hero.mh = you.hp as i32;
        say(events, Messages::better_than_before(self.locale));
        self.exercise(Attr::Str, true, events);
    }

    /// `poly_when_stoned` of the hero's form and then `polymon` to a stone golem:
    /// a golem hero becomes a stone golem instead of turning to stone. The
    /// functions that ask it (`instapetrify`, `do_stone_u` and the others)
    /// have no call of `polymon` of their own.
    pub(crate) fn stone_golem_instead(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let stone_golem = self.species_index(M::STONE_GOLEM);
        self.poly_when_stoned_ptr(self.youmonst_data())
            && stone_golem.is_some_and(|m| self.polymon(m as i32, events) != 0)
    }
}
