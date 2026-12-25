//! A towel's wetness (C weapon.c `wet_a_towel`, `dry_a_towel`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `wet_a_towel(obj, amt, verbose)`: a towel's wetness becomes `amt`,
    /// or grows by `-amt`.
    // C: weapon.c wet_a_towel
    pub(crate) fn wet_a_towel(
        &mut self,
        obj: ItemId,
        amt: i32,
        verbose: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let spe = i32::from(self.arena.items[obj].enchantment);
        let newspe = if amt <= 0 { spe - amt } else { amt };
        // new state is only reported if it's an increase
        if newspe > spe && verbose {
            if let Some(who) = self.whose_towel(obj) {
                let line = Messages::towel_gets_wet(&who, newspe, spe == 0, self.locale);
                say(events, &line);
            }
        }
        self.finish_towel_change(obj, newspe);
    }

    /// C `dry_a_towel(obj, amt, verbose)`: a towel's wetness becomes `amt`,
    /// or shrinks by `-amt`.
    // C: weapon.c dry_a_towel
    pub(crate) fn dry_a_towel(
        &mut self,
        obj: ItemId,
        amt: i32,
        verbose: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let spe = i32::from(self.arena.items[obj].enchantment);
        let newspe = if amt < 0 { spe + amt } else { amt };
        // new state is only reported if it's a decrease
        if newspe < spe && verbose {
            if let Some(who) = self.whose_towel(obj) {
                say(
                    events,
                    &Messages::towel_dries(&who, newspe == 0, self.locale),
                );
            }
        }
        self.finish_towel_change(obj, newspe);
    }

    /// "Your towel", or that of a monster she sees.
    // C: part of `wet_a_towel` and `dry_a_towel` (weapon.c)
    fn whose_towel(&mut self, obj: ItemId) -> Option<String> {
        match self.arena.items[obj].location {
            ItemLocation::CarriedBy(m) if m == self.player_id => {
                Some(self.yobjnam2_observe(obj, None))
            }
            ItemLocation::CarriedBy(m) if self.canseemon(&self.arena.actors[m]) => {
                let who = s_suffix(&monnam_cap(&self.monster_view(m), self.locale));
                Some(format!("{who} {}", self.xname_observe(obj)))
            }
            _ => None,
        }
    }

    /// C `finish_towel_change(obj, newspe)`: between 0 (dry) and 7.
    // C: weapon.c finish_towel_change
    fn finish_towel_change(&mut self, obj: ItemId, newspe: i32) {
        self.arena.items[obj].enchantment = newspe.clamp(0, 7) as _;
        if self.uwep() == Some(obj) {
            self.marks.unweapon = !self.is_wet_towel(obj);
        }
    }
}
