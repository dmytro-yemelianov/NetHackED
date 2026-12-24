//! A towel's wetness (C weapon.c `wet_a_towel`), card W1.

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
            let who = match self.arena.items[obj].location {
                ItemLocation::CarriedBy(m) if m == self.player_id => {
                    Some(self.yobjnam2_observe(obj, None))
                }
                ItemLocation::CarriedBy(m) if self.canseemon(&self.arena.actors[m]) => {
                    let who = s_suffix(&monnam_cap(&self.monster_view(m), self.locale));
                    Some(format!("{who} {}", self.xname_observe(obj)))
                }
                _ => None,
            };
            if let Some(who) = who {
                let line = Messages::towel_gets_wet(&who, newspe, spe == 0, self.locale);
                say(events, &line);
            }
        }
        // finish_towel_change(): between 0 (dry) and 7
        // not modelled: gu.unweapon of a towel in hand, "you begin bashing" (M7)
        self.arena.items[obj].enchantment = newspe.clamp(0, 7) as _;
    }
}
